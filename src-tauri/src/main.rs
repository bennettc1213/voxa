// Voxa for macOS: Tauri shell around index.html. Native work (keys, mic, paste, Groq) lives here.
mod audio;
mod hold;
mod mac;

use hold::{Act, Machine};
use std::io::ErrorKind;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WebviewWindowBuilder, WindowEvent};

type Res<T> = Result<T, String>;

enum Msg {
    Key(bool),
    Cfg { mic: String, lock: bool, out: String },
    /// Click-to-talk from the UI (the hold key goes through Key).
    Start(Sender<Res<()>>),
    Stop(String, Sender<Res<f64>>),
}

fn hold_line(app: &AppHandle, l: &str) {
    let _ = app.emit_to("main", "hold", l);
}

fn overlay(app: &AppHandle, show: bool) {
    let Some(w) = app.get_webview_window("overlay") else { return };
    if show {
        if let Ok(Some(m)) = w.primary_monitor() {
            let (s, a) = (m.scale_factor(), m.work_area());
            let (pw, ph, gap) = ((152.0 * s) as i32, (42.0 * s) as i32, (28.0 * s) as i32);
            let _ = w.set_position(PhysicalPosition::new(
                a.position.x + (a.size.width as i32 - pw) / 2,
                a.position.y + a.size.height as i32 - ph - gap,
            ));
        }
    }
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || {
        if let Ok(p) = w2.ns_window() {
            mac::overlay_show(p, show)
        }
    });
}

/// Owns the recorder (cpal streams stay on one thread) and runs the hold/lock state machine.
fn worker(app: AppHandle, rx: Receiver<Msg>) {
    let t = Instant::now();
    let mut m = Machine::default();
    let (mut mic, mut out) = (String::new(), String::new());
    let mut rec: Option<audio::Rec> = None;
    let (mut key, mut held) = (false, false);
    loop {
        match rx.recv_timeout(Duration::from_millis(if rec.is_some() { 33 } else { 500 })) {
            Ok(Msg::Key(a)) => key = a,
            Ok(Msg::Cfg { mic: mi, lock, out: o }) => (mic, m.lock, out) = (mi, lock, o),
            Ok(Msg::Start(tx)) => {
                let r = match rec {
                    Some(_) => Err("already recording".into()),
                    None => audio::start(&mic).map(|r| {
                        rec = Some(r);
                        overlay(&app, true)
                    }),
                };
                let _ = tx.send(r);
            }
            Ok(Msg::Stop(path, tx)) => {
                let r = match rec.take_if(|_| !held) {
                    Some(r) => {
                        overlay(&app, false);
                        r.finish(&path)
                    }
                    None => Err("not recording".into()),
                };
                let _ = tx.send(r);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if let Some(r) = &rec {
            let _ = app.emit_to("overlay", "level", r.level());
        }
        match m.update(key, t.elapsed().as_millis() as u64) {
            // A click recording already running: the hold is ignored, like the Windows watcher's holdSkip.
            Some(Act::Start) if rec.is_none() => match audio::start(&mic) {
                Ok(r) => {
                    rec = Some(r);
                    held = true;
                    overlay(&app, true);
                    hold_line(&app, "DOWN");
                }
                Err(e) => hold_line(&app, &format!("micerr {e}")),
            },
            Some(Act::Stop) if held => {
                held = false;
                overlay(&app, false);
                if let Some(Err(e)) = rec.take().map(|r| r.finish(&out)) {
                    hold_line(&app, &format!("warn recording failed: {e}"));
                }
                hold_line(&app, "SAVED");
            }
            _ => {}
        }
    }
}

static TAP_STARTED: AtomicBool = AtomicBool::new(false);

/// Same contract as the Windows hold.ps1 watcher: mic list, then "ready" once the key tap runs.
#[tauri::command]
fn hold_start(app: AppHandle, tx: State<Sender<Msg>>, keys: Vec<u16>, mic: String, lock: bool, out: String) {
    let mut k = mac::keys();
    k.keys = keys;
    k.reset();
    drop(k);
    let mics = audio::mics();
    let _ = tx.send(Msg::Cfg { mic: mic.clone(), lock, out });
    let _ = tx.send(Msg::Key(false));
    for (i, n) in mics.iter().enumerate() {
        hold_line(&app, &format!("mic|{i}|{n}"));
    }
    if !mic.is_empty() && !mics.contains(&mic) {
        hold_line(&app, "warn selected microphone not found, using default");
    }
    if mac::TAP_OK.load(SeqCst) {
        hold_line(&app, "ready");
    }
    if !TAP_STARTED.swap(true, SeqCst) {
        mac::start_tap(move |l| hold_line(&app, l));
    }
}

#[tauri::command]
fn hold_stop(tx: State<Sender<Msg>>) {
    mac::keys().keys.clear();
    let _ = tx.send(Msg::Key(false));
}

fn ask<T>(tx: &Sender<Msg>, f: impl FnOnce(Sender<Res<T>>) -> Msg) -> Res<T> {
    let (s, r) = channel();
    tx.send(f(s)).map_err(|e| e.to_string())?;
    r.recv().map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn rec_start(tx: State<Sender<Msg>>) -> Res<()> {
    ask(&tx, Msg::Start)
}

#[tauri::command(async)]
fn rec_stop(tx: State<Sender<Msg>>, path: String) -> Res<f64> {
    ask(&tx, |s| Msg::Stop(path, s))
}

#[tauri::command(async)]
fn paste(text: String) -> Res<()> {
    mac::paste(&text)
}

#[tauri::command(async)]
fn press_enter() {
    mac::press_enter()
}

#[tauri::command(async)]
fn grab_selection() -> String {
    mac::grab_selection()
}

/// POSTs to Groq and returns the body whatever the status, like `curl -s` did; the UI parses errors.
fn groq(path: &str, key: &str, ctype: &str, body: &[u8], secs: u64) -> Res<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(secs)))
        .build()
        .into();
    let mut r = agent
        .post(format!("https://api.groq.com/openai/v1/{path}"))
        .header("Authorization", format!("Bearer {key}"))
        .header("Content-Type", ctype)
        .send(body)
        .map_err(|e| e.to_string())?;
    r.body_mut().read_to_string().map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn transcribe(path: String, key: String, lang: String, prompt: String) -> Res<String> {
    const B: &str = "voxa-7f3c1e9a";
    let mut body = Vec::new();
    let mut field = |n: &str, v: &str| body.extend(format!("--{B}\r\nContent-Disposition: form-data; name=\"{n}\"\r\n\r\n{v}\r\n").bytes());
    field("model", "whisper-large-v3-turbo");
    field("response_format", "text");
    if !lang.is_empty() {
        field("language", &lang);
    }
    field("prompt", &prompt);
    body.extend(format!("--{B}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"hold.wav\"\r\nContent-Type: audio/wav\r\n\r\n").bytes());
    body.extend(std::fs::read(&path).map_err(|e| e.to_string())?);
    body.extend(format!("\r\n--{B}--\r\n").bytes());
    groq("audio/transcriptions", &key, &format!("multipart/form-data; boundary={B}"), &body, 60)
}

#[tauri::command(async)]
fn groq_chat(key: String, body: String) -> Res<String> {
    groq("chat/completions", &key, "application/json", body.as_bytes(), 25)
}

/// `sh -c` with Homebrew on PATH (GUI apps get a bare PATH). Returns (stdout, stderr, code).
#[tauri::command(async)]
fn exec(cmd: String, timeout_ms: u64) -> Res<(String, String, i32)> {
    let path = std::env::var("PATH").unwrap_or_default() + ":/opt/homebrew/bin:/usr/local/bin";
    let child = Command::new("/bin/sh")
        .args(["-c", &cmd])
        .env("PATH", path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let pid = child.id().to_string();
    let (s, r) = channel();
    std::thread::spawn(move || s.send(child.wait_with_output()));
    let o = match r.recv_timeout(Duration::from_millis(timeout_ms)) {
        Ok(o) => o,
        Err(_) => {
            let _ = Command::new("/bin/kill").args(["-9", &pid]).status();
            r.recv().map_err(|e| e.to_string())?
        }
    }
    .map_err(|e| e.to_string())?;
    let s = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Ok((s(o.stdout), s(o.stderr), o.status.code().unwrap_or(1)))
}

#[tauri::command(async)]
fn read_text(path: String) -> Res<String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn write_text(path: String, data: String) -> Res<()> {
    std::fs::write(path, data).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn stat_size(path: String) -> Res<u64> {
    std::fs::metadata(path).map(|m| m.len()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn mkdir(path: String) -> Res<()> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn rm(path: String) -> Res<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[tauri::command(async)]
fn open_path(path: String) -> Res<()> {
    Command::new("/usr/bin/open").arg(path).status().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn show_main(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn main() {
    let (tx, rx) = channel::<Msg>();
    let on_key = tx.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app.clone())))
        .manage(tx)
        .invoke_handler(tauri::generate_handler![
            hold_start, hold_stop, rec_start, rec_stop, paste, press_enter, grab_selection, transcribe, groq_chat, exec,
            read_text, write_text, stat_size, mkdir, rm, open_path, show_main
        ])
        .setup(move |app| {
            let cfg = app.config().app.windows.iter().find(|w| w.label == "main").ok_or("no main window config")?.clone();
            WebviewWindowBuilder::from_config(app, &cfg)?.initialization_script(include_str!("../shim.js")).build()?;
            if let Some(o) = app.get_webview_window("overlay") {
                mac::overlay_setup(o.ns_window()?);
            }
            let _ = mac::ON_KEY.set(Box::new(move |a| {
                let _ = on_key.send(Msg::Key(a));
            }));
            let h = app.handle().clone();
            std::thread::spawn(move || worker(h, rx));
            let open = MenuItem::with_id(app, "open", "Open Voxa", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(Image::from_bytes(include_bytes!("../../tray.png"))?)
                .tooltip("Voxa — hold your talk key to dictate")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show_main(app.clone()),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, e| {
            if let RunEvent::Reopen { .. } = e {
                show_main(app.clone())
            }
        });
}
