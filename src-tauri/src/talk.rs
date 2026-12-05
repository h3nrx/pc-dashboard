// The Jarvis talk button: a global mouse or keyboard hook, so it works in every program.
// It used to live inside Jarvis (Python). There, every mouse move on the whole PC had to wait
// until Python was free, and while Jarvis was busy the mouse stuttered. Here the hook only
// flips a few numbers and answers at once.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::SeqCst};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::*;

static EVENTS: AtomicI64 = AtomicI64::new(0); // every press and every release
static DOWN: AtomicBool = AtomicBool::new(false);
static HOOKED: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
static WAKE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());
// what the hook looks for, read once per (re)install so the hook itself never takes a lock
static MOUSE: AtomicU32 = AtomicU32::new(2);   // 1 / 2 = thumb buttons, 3 = wheel button, 0 = a key
static VK: AtomicU32 = AtomicU32::new(0);
static MODS: AtomicU32 = AtomicU32::new(0);    // bit 0 ctrl, 1 alt, 2 shift
static SWALLOW: AtomicBool = AtomicBool::new(true);
static BUTTON: Mutex<String> = Mutex::new(String::new());

/// "x2", "middle", "F8", "ctrl+alt+j" -> (mouse, vk, mods), same rules as before in Python
fn parse(want: &str) -> Option<(u32, u32, u32)> {
    match want { "x1" => return Some((1, 0, 0)), "x2" => return Some((2, 0, 0)), "middle" => return Some((3, 0, 0)), _ => {} }
    let mut mods = 0;
    let mut rest = vec![];
    for p in want.split('+') {
        match p { "ctrl" => mods |= 1, "alt" => mods |= 2, "shift" => mods |= 4, _ => rest.push(p) }
    }
    let [k] = rest[..] else { return None };
    let named = [("insert", 0x2D), ("delete", 0x2E), ("home", 0x24), ("end", 0x23), ("pageup", 0x21), ("pagedown", 0x22), ("pause", 0x13)];
    if let Some((_, vk)) = named.iter().find(|(n, _)| *n == k) { return Some((0, *vk, mods)); }
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)) { return Some((0, 0x6F + n, mods)); }
    // a bare letter would be swallowed everywhere you type
    let c = k.chars().next()?;
    if k.len() == 1 && c.is_ascii_alphanumeric() && mods & 3 != 0 { return Some((0, c.to_ascii_uppercase() as u32, mods)); }
    None
}

fn settings() -> (String, bool) {
    let s = crate::jarvis_settings();
    let b = s.get("talk_button").and_then(|v| v.as_str()).unwrap_or("x2").to_lowercase();
    (b, s.get("talk_swallow").and_then(|v| v.as_bool()).unwrap_or(true))
}

fn edge(down: bool) {
    if DOWN.swap(down, SeqCst) != down {
        EVENTS.fetch_add(1, SeqCst);
        WAKE.1.notify_all();
    }
}

unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 {
        let msg = w.0 as u32;
        let want = MOUSE.load(SeqCst);
        let hit = if want == 3 {
            match msg { WM_MBUTTONDOWN => Some(true), WM_MBUTTONUP => Some(false), _ => None }
        } else if msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP {
            let info = &*(l.0 as *const MSLLHOOKSTRUCT);
            ((info.mouseData >> 16) & 0xFFFF == want).then_some(msg == WM_XBUTTONDOWN)
        } else { None };
        if let Some(d) = hit {
            edge(d);
            if SWALLOW.load(SeqCst) { return LRESULT(1); }
        }
    }
    CallNextHookEx(None, code, w, l)
}

unsafe extern "system" fn key_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 {
        let info = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if info.vkCode == VK.load(SeqCst) {
            let msg = w.0 as u32;
            let mut mine = DOWN.load(SeqCst); // held: the repeats and the release are ours too
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                if !mine {
                    let held = |vk: i32| GetAsyncKeyState(vk) < 0;
                    let now = (held(0x11) as u32) | (held(0x12) as u32) << 1 | (held(0x10) as u32) << 2;
                    mine = now == MODS.load(SeqCst);
                    if mine { edge(true); }
                }
            } else if mine { edge(false); }
            if mine && SWALLOW.load(SeqCst) { return LRESULT(1); }
        }
    }
    CallNextHookEx(None, code, w, l)
}

/// starts the hook once; `reload` makes it read the talk button again
pub fn ensure() {
    if THREAD.load(SeqCst) != 0 { return; }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { thread::spawn(|| unsafe {
        THREAD.store(GetCurrentThreadId(), SeqCst);
        let mut hook: Option<HHOOK> = None;
        let install = |hook: &mut Option<HHOOK>| {
            if let Some(h) = hook.take() { let _ = UnhookWindowsHookEx(h); }
            let (b, swallow) = settings();
            *BUTTON.lock().unwrap_or_else(|e| e.into_inner()) = b.clone();
            SWALLOW.store(swallow, SeqCst);
            DOWN.store(false, SeqCst);
            let Some((mouse, vk, mods)) = parse(&b) else { HOOKED.store(false, SeqCst); return };
            MOUSE.store(mouse, SeqCst); VK.store(vk, SeqCst); MODS.store(mods, SeqCst);
            let r = if mouse > 0 { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) } else { SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), None, 0) };
            *hook = r.ok();
            HOOKED.store(hook.is_some(), SeqCst);
        };
        install(&mut hook);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_APP { install(&mut hook); }
        }
    }); });
    thread::sleep(Duration::from_millis(100));
}

pub fn reload() {
    let t = THREAD.load(SeqCst);
    if t != 0 { unsafe { let _ = PostThreadMessageW(t, WM_APP, WPARAM(0), LPARAM(0)); } }
}

#[derive(Serialize)]
pub struct Trigger { events: i64, down: bool, hooked: bool, button: String }

/// long poll: comes back the moment the talk button goes down or up (or after 25 seconds)
#[tauri::command]
pub async fn jarvis_trigger(since: i64) -> Trigger {
    crate::blocking(move || {
        ensure();
        if since >= 0 {
            let end = Instant::now() + Duration::from_secs(25);
            let mut g = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            while EVENTS.load(SeqCst) == since {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() { break; }
                g = WAKE.1.wait_timeout(g, left.min(Duration::from_millis(500))).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
        Trigger { events: EVENTS.load(SeqCst), down: DOWN.load(SeqCst), hooked: HOOKED.load(SeqCst), button: BUTTON.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    }).await
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys() {
        assert_eq!(super::parse("x2"), Some((2, 0, 0)));
        assert_eq!(super::parse("middle"), Some((3, 0, 0)));
        assert_eq!(super::parse("f8"), Some((0, 0x77, 0)));
        assert_eq!(super::parse("ctrl+alt+j"), Some((0, 'J' as u32, 3)));
        assert_eq!(super::parse("j"), None);
    }
}
