// Desktop widgets: small windows that sit on the wallpaper, below every other window (like Rainmeter),
// and your own background picture for the dashboard.
use crate::clips::data;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

const IDS: [&str; 2] = ["clock", "pc"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget { on: bool, x: i32, y: i32 }
impl Default for Widget { fn default() -> Self { Widget { on: false, x: i32::MIN, y: i32::MIN } } }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Cfg { clock: Widget, pc: Widget, size: u32, card: bool, seconds: bool, region: String }
impl Default for Cfg { fn default() -> Self { Cfg { clock: Widget::default(), pc: Widget::default(), size: 1, card: false, seconds: false, region: String::new() } } }

#[derive(Serialize, Clone)]
pub struct State { #[serde(flatten)] cfg: Cfg, edit: bool }

static CFG: Mutex<Option<Cfg>> = Mutex::new(None);
static EDIT: AtomicBool = AtomicBool::new(false);
static DIRTY: AtomicBool = AtomicBool::new(false);

fn path() -> PathBuf { data().join("widgets.json") }
fn cfg<R>(f: impl FnOnce(&mut Cfg) -> R) -> R {
    let mut g = CFG.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()))
}
fn save() -> Result<(), String> {
    DIRTY.store(false, SeqCst);
    let text = cfg(|c| serde_json::to_string_pretty(c).unwrap_or_default());
    let _ = fs::create_dir_all(data());
    let tmp = path().with_extension("json.tmp");
    fs::write(&tmp, &text).map_err(|e| format!("Could not save: {e}"))?;
    fs::rename(&tmp, path()).map_err(|e| format!("Could not save: {e}"))
}
fn state() -> State { State { cfg: cfg(|c| c.clone()), edit: EDIT.load(SeqCst) } }
fn widget<'a>(c: &'a mut Cfg, id: &str) -> &'a mut Widget { if id == "clock" { &mut c.clock } else { &mut c.pc } }
fn label(id: &str) -> String { format!("widget-{id}") }
fn hwnd(w: &WebviewWindow) -> Option<HWND> { w.hwnd().ok().map(|h| HWND(h.0 as _)) }

/// The window library draws no frame, but for Windows these windows still have a title bar with a close button.
/// When something has the frame painted anyway (tools that animate windows do), an ancient one with a red X
/// appears around them. So the title bar goes, and stays away when the library sets its flags again.
pub fn no_frame(w: &WebviewWindow) {
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || if let Some(h) = hwnd(&w2) { unsafe { strip_frame(h) } });
}
const FRAME: u32 = WS_CAPTION.0 | WS_SYSMENU.0;
unsafe fn strip_frame(h: HWND) {
    let _ = SetWindowSubclass(h, Some(frame_guard), 1, 0);
    let style = GetWindowLongPtrW(h, GWL_STYLE);
    SetWindowLongPtrW(h, GWL_STYLE, style & !(FRAME as isize));
    let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
}
unsafe extern "system" fn frame_guard(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let r = DefSubclassProc(h, msg, wp, lp);
    if msg == WM_STYLECHANGING && wp.0 as i32 == GWL_STYLE.0 && lp.0 != 0 { (*(lp.0 as *mut STYLESTRUCT)).styleNew &= !FRAME; }
    r
}

/// never takes the keyboard, never in Alt+Tab.
/// Has to be set again after click-through changes: the window library resets these flags then.
fn tool_style(w: &WebviewWindow) {
    let Some(h) = hwnd(w) else { return };
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let want = (ex | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
        if want != ex { SetWindowLongPtrW(h, GWL_EXSTYLE, want as isize); }
    }
}

fn open(app: &AppHandle, id: &str) -> Result<(), String> {
    let l = label(id);
    if app.get_webview_window(&l).is_some() { return Ok(()); }
    let w = WebviewWindowBuilder::new(app, &l, WebviewUrl::App(format!("widget.html?id={id}").into()))
        .title("Widget").transparent(true).decorations(false).skip_taskbar(true).resizable(false)
        .focused(false).shadow(false).inner_size(320.0, 160.0).visible(false)
        .build().map_err(|e| e.to_string())?;
    no_frame(&w);
    tool_style(&w);
    let (mut x, mut y) = cfg(|c| { let w = widget(c, id); (w.x, w.y) });
    // first time: top right of the main screen, the clock above the PC values
    if x == i32::MIN || y == i32::MIN {
        if let Ok(Some(m)) = app.primary_monitor() {
            let s = m.scale_factor();
            x = m.position().x + m.size().width as i32 - (380.0 * s) as i32;
            y = m.position().y + ((if id == "clock" { 70.0 } else { 250.0 }) * s) as i32;
        }
    }
    let _ = w.set_position(PhysicalPosition::new(x, y));
    let _ = w.set_ignore_cursor_events(!EDIT.load(SeqCst));
    tool_style(&w);
    Ok(())
}

fn apply(app: &AppHandle) {
    let c = cfg(|c| c.clone());
    for id in IDS {
        let on = if id == "clock" { c.clock.on } else { c.pc.on };
        if on { let _ = open(app, id); } else if let Some(w) = app.get_webview_window(&label(id)) { let _ = w.destroy(); }
    }
    let edit = EDIT.load(SeqCst);
    for (l, w) in app.webview_windows() { if l.starts_with("widget-") { let _ = w.set_ignore_cursor_events(!edit); tool_style(&w); } }
    let _ = app.emit("widgets", state());
    order(app, true);
}

/// keeps the widgets on the wallpaper. While you move them, or while Windows shows the desktop
/// (Win + D), they come to the front instead, or they would be hidden behind it.
fn order(app: &AppHandle, force: bool) {
    static LAST: Mutex<(isize, bool)> = Mutex::new((0, false));
    let fg = unsafe { GetForegroundWindow() };
    let top = EDIT.load(SeqCst) || show_desktop(fg);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if !force && last.0 == fg.0 as isize && last.1 == top { return; }
        *last = (fg.0 as isize, top);
    }
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    for (l, w) in app.webview_windows() {
        if !l.starts_with("widget-") { continue; }
        tool_style(&w);
        let Some(h) = hwnd(&w) else { continue };
        unsafe {
            if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
            if top { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, flags); }
            else {
                let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            }
        }
    }
}
/// Win + D: the desktop itself is in front and on top
fn show_desktop(fg: HWND) -> bool {
    if fg.0.is_null() { return false; }
    let mut buf = [0u16; 32];
    let n = unsafe { GetClassNameW(fg, &mut buf) } as usize;
    let class = String::from_utf16_lossy(&buf[..n.min(32)]);
    let ex = unsafe { GetWindowLongPtrW(fg, GWL_EXSTYLE) } as u32;
    (class == "WorkerW" || class == "Progman") && ex & WS_EX_TOPMOST.0 != 0
}

/// called for every move of a widget window
pub fn moved(w: &tauri::Window) {
    let Some(id) = w.label().strip_prefix("widget-").map(String::from) else { return };
    if !IDS.contains(&id.as_str()) { return; }
    let Ok(p) = w.outer_position() else { return };
    if p.x <= -30000 { return; } // minimized
    cfg(|c| { let w = widget(c, &id); w.x = p.x; w.y = p.y; });
    DIRTY.store(true, SeqCst);
}

#[tauri::command]
pub fn widgets_get() -> State { state() }

#[tauri::command]
pub async fn widgets_set(app: AppHandle, patch: serde_json::Map<String, serde_json::Value>) -> Result<State, String> {
    cfg(|c| {
        for (k, v) in &patch {
            match (k.as_str(), v) {
                ("clock", serde_json::Value::Bool(b)) => c.clock.on = *b,
                ("pc", serde_json::Value::Bool(b)) => c.pc.on = *b,
                ("card", serde_json::Value::Bool(b)) => c.card = *b,
                ("seconds", serde_json::Value::Bool(b)) => c.seconds = *b,
                // how time and date are written; empty = the clock decides by the time zone
                ("region", serde_json::Value::String(r)) if ["de", "uk", "us"].contains(&r.as_str()) => c.region = r.clone(),
                ("size", v) => if let Some(n) = v.as_u64() { c.size = n.min(2) as u32 },
                _ => {}
            }
        }
        // nothing left to move: leave the moving mode
        if !c.clock.on && !c.pc.on { EDIT.store(false, SeqCst); }
    });
    save()?;
    let a = app.clone();
    let _ = app.run_on_main_thread(move || apply(&a));
    Ok(state())
}

#[tauri::command]
pub async fn widgets_edit(app: AppHandle, on: bool) -> State {
    EDIT.store(on && cfg(|c| c.clock.on || c.pc.on), SeqCst);
    if !on { let _ = save(); }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || apply(&a));
    state()
}

/// the widget page tells how big its content is; the window follows
#[tauri::command]
pub fn widget_fit(window: WebviewWindow, w: f64, h: f64) {
    let _ = window.set_size(LogicalSize::new(w.clamp(60.0, 900.0), h.clamp(40.0, 700.0)));
    if !window.is_visible().unwrap_or(true) {
        tool_style(&window);
        let _ = window.show();
        if let Some(a) = crate::keys::app() { order(a, true); }
    }
}

pub fn start(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || apply(&a));
    if let Some(p) = pic_path() { let _ = app.asset_protocol_scope().allow_file(&p); }
    thread::spawn(|| loop {
        thread::sleep(Duration::from_millis(250));
        let Some(a) = crate::keys::app() else { continue };
        if a.webview_windows().keys().any(|l| l.starts_with("widget-")) { order(a, false); }
        if DIRTY.load(SeqCst) && !EDIT.load(SeqCst) { let _ = save(); }
    });
}

/* ---------- your own background picture ---------- */
fn pic_path() -> Option<PathBuf> {
    fs::read_dir(data()).ok()?.flatten().map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("background-")))
}

/// the picture you chose for the "Your picture" look, if there is one
#[tauri::command]
pub fn look_pic(app: AppHandle) -> Option<String> {
    let p = pic_path()?;
    let _ = app.asset_protocol_scope().allow_file(&p);
    Some(p.to_string_lossy().to_string())
}

/// pick a picture; a copy goes into the app folder, so moving or deleting the original changes nothing
#[tauri::command]
pub async fn look_pic_pick(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(src) = (unsafe { pick_picture(owner) }) else { return Ok(None) };
        let src = PathBuf::from(src);
        let size = fs::metadata(&src).map_err(|_| "That picture can't be read".to_string())?.len();
        if size > 40 << 20 { return Err("That picture is too big (over 40 MB)".into()); }
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_ascii_lowercase();
        if !["jpg", "jpeg", "png", "webp", "bmp", "gif"].contains(&ext.as_str()) { return Err("Pick a JPG, PNG, WebP, BMP or GIF picture".into()); }
        let _ = fs::create_dir_all(data());
        let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let dest = data().join(format!("background-{stamp}.{ext}"));
        let old = pic_path();
        fs::copy(&src, &dest).map_err(|e| format!("Could not copy the picture: {e}"))?;
        // only the app's own earlier copy goes, never your original
        if let Some(o) = old { if o != dest { let _ = fs::remove_file(o); } }
        let _ = app.asset_protocol_scope().allow_file(&dest);
        Ok(Some(dest.to_string_lossy().to_string()))
    }).await.map_err(|e| e.to_string())?
}

unsafe fn pick_picture(owner: isize) -> Option<String> {
    use windows::core::w;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
    let types = [COMDLG_FILTERSPEC { pszName: w!("Pictures"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.gif") }];
    d.SetFileTypes(&types).ok()?;
    d.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).ok()?;
    if let Ok(pics) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) { let _ = d.SetDefaultFolder(&pics); }
    d.Show(Some(HWND(owner as _))).ok()?;
    let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    // a window of its own, never shown
    #[test]
    fn frame_stays_away() {
        unsafe {
            let all = WS_OVERLAPPEDWINDOW | WS_CLIPSIBLINGS;
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("test"), all, -6000, -6000, 178, 121, None, None, None, None).unwrap();
            let style = || GetWindowLongPtrW(h, GWL_STYLE) as u32;
            assert_eq!(style() & FRAME, FRAME);
            strip_frame(h);
            assert_eq!(style() & FRAME, 0);
            SetWindowLongPtrW(h, GWL_STYLE, all.0 as isize); // what the window library does on every change
            assert_eq!(style() & FRAME, 0);
            assert_ne!(style() & WS_THICKFRAME.0, 0); // notes can still be resized
            let _ = DestroyWindow(h);
        }
    }
}
