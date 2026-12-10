// macOS natives: CGEventTap hold key, synthetic keys, pasteboard, overlay window flags.
#![allow(non_upper_case_globals)]

use crate::hold::{Ev, Keys};
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString, NSWindow, NSWindowCollectionBehavior};
use objc2_foundation::NSString;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::SeqCst};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

type Ref = *mut c_void;
type TapCb = extern "C" fn(Ref, u32, Ref, Ref) -> Ref;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, cb: TapCb, info: Ref) -> Ref;
    fn CGEventTapEnable(tap: Ref, enable: bool);
    fn CGEventGetIntegerValueField(ev: Ref, field: u32) -> i64;
    fn CGEventSetIntegerValueField(ev: Ref, field: u32, v: i64);
    fn CGEventGetFlags(ev: Ref) -> u64;
    fn CGEventSetFlags(ev: Ref, flags: u64);
    fn CGEventCreateKeyboardEvent(src: Ref, kc: u16, down: bool) -> Ref;
    fn CGEventPost(tap: u32, ev: Ref);
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(opts: Ref) -> bool;
    static kAXTrustedCheckOptionPrompt: Ref;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFMachPortCreateRunLoopSource(alloc: Ref, port: Ref, order: isize) -> Ref;
    fn CFRunLoopGetCurrent() -> Ref;
    fn CFRunLoopAddSource(rl: Ref, src: Ref, mode: Ref);
    fn CFRunLoopRun();
    fn CFDictionaryCreate(alloc: Ref, k: *const Ref, v: *const Ref, n: isize, kcb: *const u8, vcb: *const u8) -> Ref;
    fn CFRelease(r: Ref);
    static kCFRunLoopCommonModes: Ref;
    static kCFBooleanTrue: Ref;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
}

/// "VOXA": marks our own synthetic events so the tap ignores them.
const MARK: i64 = 0x564F_5841;
const USER_DATA: u32 = 42;
const KEYCODE: u32 = 9;
const CMD: u64 = 0x10_0000;

pub static KEYS: LazyLock<Mutex<Keys>> = LazyLock::new(Mutex::default);
pub static ON_KEY: OnceLock<Box<dyn Fn(bool) + Send + Sync>> = OnceLock::new();
pub static TAP_OK: AtomicBool = AtomicBool::new(false);
static TAP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

pub fn keys() -> MutexGuard<'static, Keys> {
    KEYS.lock().unwrap_or_else(|e| e.into_inner())
}

fn notify(active: bool) {
    if let Some(f) = ON_KEY.get() {
        f(active)
    }
}

extern "C" fn tap_cb(_proxy: Ref, ty: u32, ev: Ref, _info: Ref) -> Ref {
    // kCGEventTapDisabledByTimeout / ByUserInput
    if ty >= 0xFFFF_FFFE {
        let t = TAP.load(SeqCst);
        if !t.is_null() {
            unsafe { CGEventTapEnable(t, true) }
        }
        let mut k = keys();
        let was = k.active();
        k.reset();
        drop(k);
        if was {
            notify(false)
        }
        return ev;
    }
    let e = match ty {
        10 => Ev::Down,
        11 => Ev::Up,
        12 => Ev::Flags,
        _ => return ev,
    };
    let (kc, flags) = unsafe {
        if CGEventGetIntegerValueField(ev, USER_DATA) == MARK {
            return ev;
        }
        (CGEventGetIntegerValueField(ev, KEYCODE) as u16, CGEventGetFlags(ev))
    };
    let mut k = keys();
    let was = k.active();
    let swallow = k.event(e, kc, flags);
    let now = k.active();
    drop(k);
    if was != now {
        notify(now)
    }
    if swallow {
        null_mut()
    } else {
        ev
    }
}

/// Starts the tap thread. Prompts for Accessibility and retries until granted.
pub fn start_tap(status: impl Fn(&str) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let (k, v) = ([kAXTrustedCheckOptionPrompt], [kCFBooleanTrue]);
        let opts = CFDictionaryCreate(null_mut(), k.as_ptr(), v.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        AXIsProcessTrustedWithOptions(opts);
        CFRelease(opts);
        let mut warned = false;
        let tap = loop {
            if AXIsProcessTrusted() {
                let t = CGEventTapCreate(1, 0, 0, (1 << 10) | (1 << 11) | (1 << 12), tap_cb, null_mut());
                if !t.is_null() {
                    break t;
                }
            }
            if !warned {
                status("needperm");
                warned = true;
            }
            std::thread::sleep(Duration::from_secs(2));
        };
        TAP.store(tap, SeqCst);
        TAP_OK.store(true, SeqCst);
        status("ready");
        let src = CFMachPortCreateRunLoopSource(null_mut(), tap, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), src, kCFRunLoopCommonModes);
        CGEventTapEnable(tap, true);
        CFRunLoopRun();
    });
}

fn post(kc: u16, flags: u64) {
    for down in [true, false] {
        unsafe {
            let e = CGEventCreateKeyboardEvent(null_mut(), kc, down);
            if e.is_null() {
                return;
            }
            CGEventSetFlags(e, flags);
            CGEventSetIntegerValueField(e, USER_DATA, MARK);
            CGEventPost(0, e);
            CFRelease(e);
        }
    }
}

pub fn paste(text: &str) -> Result<(), String> {
    // Without Accessibility the Cmd+V below is silently dropped.
    if !unsafe { AXIsProcessTrusted() } {
        return Err("allow Voxa in System Settings > Privacy & Security > Accessibility".into());
    }
    unsafe {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        pb.setString_forType(&NSString::from_str(text), NSPasteboardTypeString);
    }
    std::thread::sleep(Duration::from_millis(30));
    post(9, CMD);
    Ok(())
}

pub fn press_enter() {
    post(36, 0);
}

/// Copies the current selection with Cmd+C and returns it ("" when nothing is selected).
pub fn grab_selection() -> String {
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    post(8, CMD);
    std::thread::sleep(Duration::from_millis(200));
    unsafe { pb.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string()).unwrap_or_default()
}

/// Overlay: every space and over fullscreen apps, status-bar level, click-through. Main thread only.
pub fn overlay_setup(ns_window: *mut c_void) {
    let w = unsafe { &*(ns_window as *const NSWindow) };
    w.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    w.setLevel(25);
    w.setIgnoresMouseEvents(true);
}

/// Shows without activating Voxa, so the paste still lands in the app the user is in. Main thread only.
pub fn overlay_show(ns_window: *mut c_void, show: bool) {
    let w = unsafe { &*(ns_window as *const NSWindow) };
    if show {
        w.orderFrontRegardless()
    } else {
        w.orderOut(None)
    }
}
