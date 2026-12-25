// The main window: how big it is, where it was last time, and the scale of everything in it.
use crate::clips::data;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// below this the pages have no room any more (at 100 %)
const LEAST: (f64, f64) = (560.0, 480.0);

/// w = 0: never saved
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Cfg { x: i32, y: i32, w: u32, h: u32, max: bool, zoom: f64 }
impl Default for Cfg { fn default() -> Self { Cfg { x: 0, y: 0, w: 0, h: 0, max: false, zoom: 1.0 } } }

static CFG: Mutex<Option<Cfg>> = Mutex::new(None);
static WAITING: AtomicBool = AtomicBool::new(false);
/// was maximized last time: done once it is on screen, a hidden window ends up beside the screen
static MAX_LATER: AtomicBool = AtomicBool::new(false);

fn path() -> std::path::PathBuf { data().join("window.json") }
fn cfg<R>(f: impl FnOnce(&mut Cfg) -> R) -> R {
    let mut g = CFG.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()))
}
fn save() {
    let text = cfg(|c| serde_json::to_string_pretty(c).unwrap_or_default());
    let _ = fs::create_dir_all(data());
    let tmp = path().with_extension("json.tmp");
    if fs::write(&tmp, text).is_ok() { let _ = fs::rename(&tmp, path()); }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Area { x: i32, y: i32, w: u32, h: u32 }

/// Completely on one screen: the one it covers most, or the middle of the first when its screen is gone.
fn fit(a: Area, screens: &[Area]) -> Area {
    let shared = |s: &Area| {
        let side = |p: i32, len: u32, q: i32, room: u32| ((p as i64 + len as i64).min(q as i64 + room as i64) - p.max(q) as i64).max(0);
        side(a.x, a.w, s.x, s.w) * side(a.y, a.h, s.y, s.h)
    };
    let Some(first) = screens.first() else { return a };
    let best = screens.iter().max_by_key(|s| shared(s)).filter(|s| shared(s) > 0);
    let s = best.unwrap_or(first);
    let (w, h) = (a.w.min(s.w), a.h.min(s.h));
    let put = |p: i32, len: u32, from: i32, room: u32| if best.is_some() { p.clamp(from, from + (room - len) as i32) } else { from + (room - len) as i32 / 2 };
    Area { x: put(a.x, w, s.x, s.w), y: put(a.y, h, s.y, s.h), w, h }
}

/// what can be used of every screen (without the taskbar), the main one first
fn screens(w: &WebviewWindow) -> Vec<Area> {
    let main = w.primary_monitor().ok().flatten().map(|m| *m.position());
    let mut all = w.available_monitors().unwrap_or_default();
    all.sort_by_key(|m| Some(*m.position()) != main);
    all.iter().map(|m| { let r = m.work_area(); Area { x: r.position.x, y: r.position.y, w: r.size.width, h: r.size.height } }).collect()
}
/// what one can see of the window, without the invisible edge Windows puts around it
fn area(w: &WebviewWindow) -> Option<Area> {
    let (p, s) = (w.inner_position().ok()?, w.inner_size().ok()?);
    Some(Area { x: p.x, y: p.y, w: s.width, h: s.height })
}

fn zoom(w: &WebviewWindow, z: f64) {
    let _ = w.set_zoom(z);
    let room = w.current_monitor().ok().flatten().map(|m| m.work_area().size.to_logical::<f64>(m.scale_factor()));
    let (rw, rh) = room.map_or((f64::MAX, f64::MAX), |r| (r.width, r.height));
    let _ = w.set_min_size(Some(LogicalSize::new((LEAST.0 * z).min(rw), (LEAST.1 * z).min(rh))));
}

pub fn start(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let c = cfg(|c| *c);
    zoom(&w, c.zoom);
    let last = if c.w > 0 { Some(Area { x: c.x, y: c.y, w: c.w, h: c.h }) } else { area(&w) };
    if let Some(a) = last.map(|a| fit(a, &screens(&w))) {
        // twice: on a screen with another scaling Windows changes the size after the move
        for _ in 0..2 {
            let edge = w.inner_position().ok().zip(w.outer_position().ok()).map_or((0, 0), |(i, o)| (i.x - o.x, i.y - o.y));
            let _ = w.set_position(PhysicalPosition::new(a.x - edge.0, a.y - edge.1));
            let _ = w.set_size(PhysicalSize::new(a.w, a.h));
        }
    }
    MAX_LATER.store(c.max, SeqCst);
}

/// call it after every show()
pub fn shown(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if w.is_visible().unwrap_or(false) && MAX_LATER.swap(false, SeqCst) { let _ = w.maximize(); }
}
#[tauri::command]
pub fn window_shown(app: AppHandle) { shown(&app); }

/// remember size and place as they are now
pub fn keep(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if MAX_LATER.load(SeqCst) || w.is_minimized().unwrap_or(true) || !w.is_visible().unwrap_or(false) { return; }
    let Some(a) = area(&w) else { return };
    let max = w.is_maximized().unwrap_or(false);
    let new = cfg(|c| {
        let before = *c;
        c.max = max;
        if !max { (c.x, c.y, c.w, c.h) = (a.x, a.y, a.w, a.h); }     // the size to go back to stays
        *c != before
    });
    if new { save(); }
}
/// moved or resized: look once it has settled, not for every pixel
pub fn changed(app: &AppHandle) {
    if WAITING.swap(true, SeqCst) { return; }
    let app = app.clone();
    thread::spawn(move || { thread::sleep(Duration::from_millis(700)); WAITING.store(false, SeqCst); keep(&app); });
}

/// the scale of the dashboard, 1 = 100 %; without a value it is only read
#[tauri::command]
pub async fn window_scale(app: AppHandle, scale: Option<f64>) -> f64 {
    if let Some(z) = scale.filter(|z| z.is_finite()) {
        let z = (z.clamp(0.6, 1.6) * 100.0).round() / 100.0;
        if let Some(w) = app.get_webview_window("main") { zoom(&w, z); }
        cfg(|c| c.zoom = z);
        save();
    }
    cfg(|c| c.zoom)
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIDE: Area = Area { x: 0, y: 0, w: 1920, h: 1032 };
    const TALL: Area = Area { x: 1920, y: -638, w: 1080, h: 1872 };
    fn at(x: i32, y: i32, w: u32, h: u32) -> Area { Area { x, y, w, h } }

    #[test]
    fn window_ends_up_on_one_screen() {
        let two = [WIDE, TALL];
        assert_eq!(fit(at(100, 100, 1180, 760), &two), at(100, 100, 1180, 760), "fine as it is");
        assert_eq!(fit(at(1880, 300, 1180, 760), &two), at(1920, 300, 1080, 760), "too wide for the upright screen");
        assert_eq!(fit(at(1920, -638, 1080, 1872), &two), TALL, "fills it");
        assert_eq!(fit(at(1300, 500, 800, 900), &two), at(1120, 132, 800, 900), "mostly on the left one");
        assert_eq!(fit(at(2000, -500, 900, 700), &[WIDE]), at(510, 166, 900, 700), "the second screen is unplugged");
        assert_eq!(fit(at(0, 0, 1180, 760), &[at(0, 0, 1024, 560)]), at(0, 0, 1024, 560), "small laptop");
        assert_eq!(fit(at(5, 5, 9, 9), &[]), at(5, 5, 9, 9));
    }
    #[test]
    fn old_or_broken_file() {
        let c: Cfg = serde_json::from_str("{}").unwrap();
        assert_eq!(c, Cfg::default());
        assert_eq!((c.w, c.zoom), (0, 1.0));
    }
}
