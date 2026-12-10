// Voxa for macOS: Tauri shell around index.html. Native work (keys, mic, paste, Groq) lives here.
mod audio;
mod hold;
mod mac;

use hold::{Act, Machine};
use std::fs::{OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WebviewWindowBuilder, Window, WindowEvent};

type Res<T> = Result<T, String>;

enum Msg {
    Key(bool),
    Cfg { mic: String, lock: bool, out: String },
    /// Click-to-talk from the UI (the hold key goes through Key).
    Start(Sender<Res<()>>),
    Stop(String, Sender<Res<f64>>),
    /// Watcher stopped: drop the hold recording (incl. a locked hands-free one) and the hold state.
    Reset,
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
            Ok(Msg::Reset) => {
                key = false;
                m.reset();
                // Like killing the Windows watcher: only its hold recording dies, a click recording keeps going.
                if std::mem::take(&mut held) && rec.take().is_some() {
                    overlay(&app, false);
                    hold_line(&app, "cancel");
                }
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
                Err(e) => {
                    m.reset();
                    hold_line(&app, &format!("micerr {e}"))
                }
            },
            // Ignored hold during a click recording: don't let it leave the machine on/locked.
            Some(Act::Start) => m.reset(),
            Some(Act::Stop) if held => {
                held = false;
                overlay(&app, false);
                match rec.take().map(|r| r.finish(&out)) {
                    Some(Ok(_)) => hold_line(&app, "SAVED"),
                    Some(Err(e)) => hold_line(&app, &format!("recfail {e}")),
                    None => {}
                }
            }
            _ => {}
        }
    }
}

/// Privileged commands are for the main window only (the overlay just draws levels).
fn main_only(w: &Window) -> Res<()> {
    if w.label() == "main" {
        Ok(())
    } else {
        Err("not allowed from this window".into())
    }
}

fn voxa_dir() -> Res<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| PathBuf::from(h).join(".voxa")).ok_or_else(|| "HOME is not set".into())
}

/// The data dir itself or a non-symlink entry directly inside it; anything else is refused.
fn confine_in(base: &Path, p: &str) -> Res<PathBuf> {
    let p = Path::new(p);
    let ok = p.strip_prefix(base).is_ok_and(|rel| {
        let mut c = rel.components();
        matches!((c.next(), c.next()), (None, _) | (Some(Component::Normal(_)), None))
    });
    if !ok || p.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("path not allowed: {}", p.display()));
    }
    Ok(p.to_path_buf())
}

fn confine(p: &str) -> Res<PathBuf> {
    confine_in(&voxa_dir()?, p)
}

fn ensure_dir(d: &Path) -> Res<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d).map_err(|e| e.to_string())?;
    std::fs::set_permissions(d, Permissions::from_mode(0o700)).map_err(|e| e.to_string())
}

/// Writes owner-only (0600), also tightening a file that already existed.
pub fn write_private(p: &Path, data: &[u8]) -> Res<()> {
    let mut f = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(p).map_err(|e| e.to_string())?;
    f.set_permissions(Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())
}

static TAP_STARTED: AtomicBool = AtomicBool::new(false);

/// Same contract as the Windows hold.ps1 watcher: mic list, then "ready" once the key tap runs.
#[tauri::command]
fn hold_start(w: Window, app: AppHandle, tx: State<Sender<Msg>>, keys: Vec<u16>, mic: String, lock: bool, out: String) -> Res<()> {
    main_only(&w)?;
    let out = confine(&out)?.to_string_lossy().into_owned();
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
    Ok(())
}

#[tauri::command]
fn hold_stop(w: Window, tx: State<Sender<Msg>>) -> Res<()> {
    main_only(&w)?;
    mac::keys().keys.clear();
    tx.send(Msg::Reset).map_err(|e| e.to_string())
}

fn ask<T>(tx: &Sender<Msg>, f: impl FnOnce(Sender<Res<T>>) -> Msg) -> Res<T> {
    let (s, r) = channel();
    tx.send(f(s)).map_err(|e| e.to_string())?;
    r.recv().map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn rec_start(w: Window, tx: State<Sender<Msg>>) -> Res<()> {
    main_only(&w)?;
    ask(&tx, Msg::Start)
}

#[tauri::command(async)]
fn rec_stop(w: Window, tx: State<Sender<Msg>>, path: String) -> Res<f64> {
    main_only(&w)?;
    let path = confine(&path)?.to_string_lossy().into_owned();
    ask(&tx, |s| Msg::Stop(path, s))
}

#[tauri::command(async)]
fn paste(w: Window, text: String) -> Res<()> {
    main_only(&w)?;
    mac::paste(&text)
}

#[tauri::command(async)]
fn press_enter(w: Window) -> Res<()> {
    main_only(&w)?;
    mac::press_enter();
    Ok(())
}

#[tauri::command(async)]
fn grab_selection(w: Window) -> Res<String> {
    main_only(&w)?;
    Ok(mac::grab_selection())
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
fn transcribe(w: Window, path: String, key: String, lang: String, prompt: String) -> Res<String> {
    main_only(&w)?;
    let path = confine(&path)?;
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
    let _ = std::fs::remove_file(&path); // the recording is not kept once read
    body.extend(format!("\r\n--{B}--\r\n").bytes());
    groq("audio/transcriptions", &key, &format!("multipart/form-data; boundary={B}"), &body, 60)
}

#[tauri::command(async)]
fn groq_chat(w: Window, key: String, body: String) -> Res<String> {
    main_only(&w)?;
    groq("chat/completions", &key, "application/json", body.as_bytes(), 25)
}

/// `sh -c` with Homebrew on PATH (GUI apps get a bare PATH). Returns (stdout, stderr, code).
/// `file` (a recording in the data dir) reaches the command as $VOXA_FILE, never as shell code,
/// and is deleted afterwards.
#[tauri::command(async)]
fn exec(w: Window, cmd: String, timeout_ms: u64, file: Option<String>) -> Res<(String, String, i32)> {
    main_only(&w)?;
    let file = file.map(|f| confine(&f)).transpose()?;
    let r = run_shell(&cmd, timeout_ms, file.as_deref());
    if let Some(f) = file {
        let _ = std::fs::remove_file(f);
    }
    r
}

fn run_shell(cmd: &str, timeout_ms: u64, file: Option<&Path>) -> Res<(String, String, i32)> {
    let path = std::env::var("PATH").unwrap_or_default() + ":/opt/homebrew/bin:/usr/local/bin";
    let mut c = Command::new("/bin/sh");
    c.args(["-c", cmd]).env("PATH", path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    if let Some(f) = file {
        c.env("VOXA_FILE", f);
    }
    let child = c.spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    let (s, r) = channel();
    std::thread::spawn(move || s.send(child.wait_with_output()));
    let o = match r.recv_timeout(Duration::from_millis(timeout_ms)) {
        Ok(o) => o.map_err(|e| e.to_string())?,
        Err(_) => {
            // Kill the whole group so background children can't hold the pipes open; the thread reaps it.
            let _ = Command::new("/bin/kill").args(["-9", "--", &format!("-{pid}")]).status();
            return Err(format!("command timed out after {timeout_ms} ms"));
        }
    };
    let s = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Ok((s(o.stdout), s(o.stderr), o.status.code().unwrap_or(1)))
}

#[tauri::command(async)]
fn read_text(w: Window, path: String) -> Res<String> {
    main_only(&w)?;
    std::fs::read_to_string(confine(&path)?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn write_text(w: Window, path: String, data: String) -> Res<()> {
    main_only(&w)?;
    write_private(&confine(&path)?, data.as_bytes())
}

#[tauri::command(async)]
fn stat_size(w: Window, path: String) -> Res<u64> {
    main_only(&w)?;
    std::fs::metadata(confine(&path)?).map(|m| m.len()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn mkdir(w: Window, path: String) -> Res<()> {
    main_only(&w)?;
    ensure_dir(&confine(&path)?)
}

/// Opens the data folder in Finder; files are refused so nothing in it can be launched.
#[tauri::command(async)]
fn open_path(w: Window, path: String) -> Res<()> {
    main_only(&w)?;
    let p = confine(&path)?;
    if p != voxa_dir()? {
        return Err("only the data folder can be opened".into());
    }
    let st = Command::new("/usr/bin/open").arg("--").arg(&p).status().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("open failed: {st}"))
    }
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
            read_text, write_text, stat_size, mkdir, open_path, show_main
        ])
        .setup(move |app| {
            ensure_dir(&voxa_dir()?)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("voxa-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn confine_accepts_dir_and_direct_files() {
        let b = Path::new("/Users/x/.voxa");
        assert_eq!(confine_in(b, "/Users/x/.voxa").unwrap(), b);
        assert_eq!(confine_in(b, "/Users/x/.voxa/hold.wav").unwrap(), b.join("hold.wav"));
        assert_eq!(confine_in(b, "/Users/x/.voxa/./rec.wav").unwrap(), b.join("rec.wav"));
    }

    #[test]
    fn confine_rejects_escapes() {
        let b = Path::new("/Users/x/.voxa");
        for p in ["/Users/x/.voxa/../.ssh/id_rsa", "/Users/x/.voxa/a/../../x", "/Users/x/.voxaevil/f", "/etc/passwd", ".voxa/f", "", "/Users/x/.voxa/sub/f"] {
            assert!(confine_in(b, p).is_err(), "{p}");
        }
    }

    #[test]
    fn confine_rejects_symlinks() {
        let b = tmp("link");
        std::os::unix::fs::symlink("/etc/passwd", b.join("evil")).unwrap();
        assert!(confine_in(&b, b.join("evil").to_str().unwrap()).is_err());
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn private_files_and_dir() {
        let b = tmp("perm").join(".voxa");
        ensure_dir(&b).unwrap();
        assert_eq!(std::fs::metadata(&b).unwrap().permissions().mode() & 0o777, 0o700);
        let f = b.join("voxa-data.json");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, Permissions::from_mode(0o644)).unwrap();
        write_private(&f, b"new").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&b, Permissions::from_mode(0o755)).unwrap();
        ensure_dir(&b).unwrap();
        assert_eq!(std::fs::metadata(&b).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(b.parent().unwrap()).unwrap();
    }

    #[test]
    fn shell_gets_file_as_env_not_as_code() {
        let p = Path::new("/tmp/a b`touch /tmp/voxa-pwned`.wav");
        let (out, _, code) = run_shell("printf %s \"$VOXA_FILE\"", 5000, Some(p)).unwrap();
        assert_eq!((out.as_str(), code), (p.to_str().unwrap(), 0));
    }

    #[test]
    fn shell_timeout_kills_whole_group() {
        let t = Instant::now();
        assert!(run_shell("sleep 30 & wait", 300, None).is_err());
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    }
}
