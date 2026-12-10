// Shows the mirrored picture: ffmpeg decodes the stream to raw pixels, a plain Win32 window
// shows them (screen.rs draws), borderless inside, always in the right shape. A small bar shows while the mouse moves:
// fullscreen (also F11 / double-click), always on top, disconnect.
use super::mirror::{Codec, Sink};
use super::screen::{Bar, Frame, Screen};
use crate::NO_WINDOW;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F11};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_FRAME: u32 = WM_APP + 1;
const WM_SHAPE: u32 = WM_APP + 2;
const WM_QUIET_CLOSE: u32 = WM_APP + 3; // the session ended by itself: just close
const BAR_TIMER: usize = 1;

/// everything the window needs; only one mirror window exists at a time
struct Win {
    frame: Arc<Mutex<Frame>>,
    stop: Arc<AtomicBool>,
    on_top: bool,
    full: Option<(isize, RECT)>, // style and place before fullscreen
    bar_until: Instant,
    hover: i32,
    title: String,
    shape: (u32, u32), // picture size, applied when the window is ready
}
static WIN: Mutex<Option<Win>> = Mutex::new(None);
static HWND_NOW: AtomicIsize = AtomicIsize::new(0);

fn hwnd() -> Option<HWND> { match HWND_NOW.load(SeqCst) { 0 => None, h => Some(HWND(h as _)) } }
fn de() -> bool { crate::clips::german() }

struct Decoder { child: Child, stdin: ChildStdin }
impl Drop for Decoder { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

pub struct Player { size: (u32, u32), codec: Codec, params: Vec<u8>, dec: Option<Decoder>, frame: Arc<Mutex<Frame>>, on_frame: fn() }

/// what ffmpeg says about the stream: "Stream #0:0: Video: h264 (High), yuv420p(tv, bt709, progressive), 2880x2160, 25 fps"
/// -> real size and how its colours are meant (without a word about it: BT.709, like every Apple device)
fn stream_info(line: &str) -> Option<(u32, u32, DXGI_COLOR_SPACE_TYPE)> {
    let v = line.split_once("Video: ")?.1;
    let (w, h) = v.split([' ', ',']).find_map(|x| {
        let (w, h) = x.split_once('x')?;
        Some((w.parse::<u32>().ok().filter(|n| *n >= 16)?, h.parse::<u32>().ok()?))
    })?;
    let colour = v.split_once("yuv").and_then(|x| x.1.split_once('(')).and_then(|x| x.1.split_once(')')).map_or("", |x| x.0);
    let full = v.contains("yuvj") || colour.split(", ").any(|x| x == "pc");
    let sd = colour.split(", ").any(|x| x.starts_with("smpte170m") || x.starts_with("bt470bg"));
    Some((w, h, match (full, sd) {
        (true, true) => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601,
        (true, false) => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709,
        (false, true) => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601,
        (false, false) => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
    }))
}
fn tell_window() { if let Some(h) = hwnd() { unsafe { let _ = PostMessageW(Some(h), WM_FRAME, WPARAM(0), LPARAM(0)); } } }

impl Player {
    pub fn new(device: String, stop: Arc<AtomicBool>, on_top: bool) -> Player {
        // an old window (previous session) goes first
        if let Some(old) = hwnd() {
            unsafe { let _ = PostMessageW(Some(old), WM_QUIET_CLOSE, WPARAM(0), LPARAM(0)); }
            let t = Instant::now();
            while hwnd().is_some() && t.elapsed() < Duration::from_secs(2) { thread::sleep(Duration::from_millis(20)); }
        }
        let frame = Arc::new(Mutex::new(Frame::default()));
        let title = format!("AirPlay · {device}");
        *WIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Win {
            frame: frame.clone(), stop, on_top, full: None, bar_until: Instant::now(), hover: -1, title, shape: (0, 0),
        });
        thread::spawn(window_thread);
        Player::silent(frame, tell_window)
    }
    /// only the decoder, no window
    fn silent(frame: Arc<Mutex<Frame>>, on_frame: fn()) -> Player { Player { size: (0, 0), codec: Codec::H264, params: vec![], dec: None, frame, on_frame } }
    fn start_decoder(&mut self) {
        self.dec = None;
        // the pixels come out as they were sent (no scaling, no colour conversion): the graphics card does that better.
        // low_delay + slice threads: every picture comes out as soon as it is decoded, not a few frames later,
        // and several cores can still work on one picture.
        // Don't add -fflags nobuffer or -fps_mode passthrough: with a raw stream they swallow the pictures entirely.
        let Ok(mut child) = Command::new(crate::clips::ffmpeg()).creation_flags(NO_WINDOW)
            .args(["-hide_banner", "-nostats", "-loglevel", "info", "-flags", "low_delay", "-probesize", "32", "-analyzeduration", "0", "-thread_type", "slice",
                   "-f", if self.codec == Codec::H265 { "hevc" } else { "h264" }, "-i", "pipe:0",
                   "-f", "rawvideo", "-pix_fmt", "nv12", "pipe:1"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { return };
        let (Some(stdin), Some(mut out), Some(err)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else { return };
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for l in BufReader::new(err).lines().map_while(Result::ok) { if let Some(i) = stream_info(&l) { let _ = tx.send(i); } }
        });
        let (frame, on_frame) = (self.frame.clone(), self.on_frame);
        thread::spawn(move || {
            let Ok((w, h, space)) = rx.recv() else { return };
            let (w, h) = (w & !1, h & !1);
            let mut buf = vec![0u8; (w * h * 3 / 2) as usize];
            while out.read_exact(&mut buf).is_ok() {
                {
                    let mut f = frame.lock().unwrap_or_else(|e| e.into_inner());
                    if f.px.len() != buf.len() { f.px = vec![0; buf.len()]; }
                    (f.w, f.h, f.space) = (w, h, space);
                    f.no += 1;
                    std::mem::swap(&mut f.px, &mut buf);
                }
                on_frame();
            }
        });
        self.dec = Some(Decoder { child, stdin });
    }
}
impl Sink for Player {
    fn format(&mut self, w: u32, h: u32, codec: Codec, params: &[u8]) {
        // another stream (the iPad was turned, or something else changed): a new decoder
        if codec != self.codec || params != self.params {
            self.codec = codec;
            self.params = params.to_vec();
            self.dec = None; // starts again with the next key frame
        }
        let (w, h) = (w.clamp(16, 4096), h.clamp(16, 4096));
        if (w, h) == self.size { return; }
        self.size = (w, h);
        with(|x| x.shape = (w, h));
        if let Some(hw) = hwnd() { unsafe { let _ = PostMessageW(Some(hw), WM_SHAPE, WPARAM(w as usize), LPARAM(h as isize)); } }
    }
    fn frame(&mut self, b: &[u8], key: bool) {
        if self.dec.is_none() && key { self.start_decoder(); }
        let Some(d) = self.dec.as_mut() else { return };
        // the end mark lets the decoder show this frame now instead of when the next one arrives
        let end: &[u8] = if self.codec == Codec::H265 { &[0, 0, 0, 1, 0x46, 1, 0x50] } else { &[0, 0, 0, 1, 9, 0xF0] };
        if d.stdin.write_all(b).and_then(|_| d.stdin.write_all(end)).is_err() { self.dec = None; }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.dec = None;
        // only our own window: a newer session may already have its own
        let mine = with(|w| Arc::ptr_eq(&w.frame, &self.frame)).unwrap_or(false);
        if let (true, Some(h)) = (mine, hwnd()) { unsafe { let _ = PostMessageW(Some(h), WM_QUIET_CLOSE, WPARAM(0), LPARAM(0)); } }
    }
}

/* ---------- window ---------- */
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> { WIN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f) }

fn window_thread() {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return };
        let class = w!("PCDashboardAirPlay");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_), hInstance: inst.into(), lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(inst.into()), PCWSTR(32512 as _)).or_else(|_| LoadIconW(Some(inst.into()), PCWSTR(1 as _))).unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default()
        };
        RegisterClassExW(&wc); // fails harmlessly the second time
        let title = wide(&with(|w| w.title.clone()).unwrap_or_default());
        // start in the middle of the screen, 16:9, two thirds of its width
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let (ww, wh) = (sw * 2 / 3, sw * 2 / 3 * 9 / 16);
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), class, PCWSTR(title.as_ptr()), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            (sw - ww) / 2, (sh - wh) / 2, ww, wh, None, None, Some(inst.into()), None) else { return };
        HWND_NOW.store(h.0 as isize, SeqCst);
        let (pw, ph) = with(|w| w.shape).unwrap_or((0, 0));
        if pw > 0 { reshape(h, pw as i32, ph as i32); }
        if with(|w| w.on_top).unwrap_or(false) { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); }
        let _ = SetForegroundWindow(h);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SCREEN.with_borrow_mut(|s| *s = None);
        HWND_NOW.store(0, SeqCst);
    }
}

/// where the picture goes inside the window: as big as possible, never stretched
fn fit(cw: i32, ch: i32, w: u32, h: u32) -> RECT {
    if w == 0 || h == 0 { return RECT { left: 0, top: 0, right: cw, bottom: ch }; }
    let s = (cw as f64 / w as f64).min(ch as f64 / h as f64);
    let (dw, dh) = ((w as f64 * s) as i32, (h as f64 * s) as i32);
    RECT { left: (cw - dw) / 2, top: (ch - dh) / 2, right: (cw - dw) / 2 + dw, bottom: (ch - dh) / 2 + dh }
}
/// the three buttons of the bar, bottom middle
fn buttons(cw: i32, ch: i32) -> [RECT; 3] {
    let (bw, bh) = (132, 40);
    let x0 = (cw - bw * 3 - 16) / 2;
    let y = ch - bh - 22;
    [0, 1, 2].map(|i| RECT { left: x0 + 8 + i * bw, top: y, right: x0 + 8 + (i + 1) * bw, bottom: y + bh })
}
fn labels(full: bool, top: bool) -> [String; 3] {
    let g = de();
    [
        (if full { if g { "Vollbild aus" } else { "Exit fullscreen" } } else if g { "Vollbild" } else { "Fullscreen" }).to_string(),
        format!("{}{}", if top { "✓ " } else { "" }, if g { "Im Vordergrund" } else { "On top" }),
        (if g { "Trennen" } else { "Disconnect" }).to_string(),
    ]
}

thread_local!(static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) }); // belongs to the window's thread

unsafe fn paint(h: HWND) {
    let _ = ValidateRect(Some(h), None);
    let mut rc = RECT::default();
    let _ = GetClientRect(h, &mut rc);
    if rc.right < 1 || rc.bottom < 1 { return; }
    let Some((frame, show_bar, full, top, hover)) = with(|w| (w.frame.clone(), Instant::now() < w.bar_until, w.full.is_some(), w.on_top, w.hover)) else { return };
    let mut bar: Bar = vec![];
    if show_bar { for (i, (r, l)) in buttons(rc.right, rc.bottom).into_iter().zip(labels(full, top)).enumerate() { bar.push((r, l, hover == i as i32, i == 2)); } }
    SCREEN.with_borrow_mut(|s| {
        // a second try with a new device: the graphics driver can restart at any time
        for _ in 0..2 {
            if s.is_none() { *s = Screen::new().ok(); }
            let Some(x) = s.as_mut() else { return };
            let (loaded, place, space) = {
                let f = frame.lock().unwrap_or_else(|e| e.into_inner());
                (x.load(&f), fit(rc.right, rc.bottom, f.w, f.h), f.space)
            };
            let text = if de() { "Verbindet …" } else { "Connecting …" };
            if loaded.and_then(|_| x.show(h, (rc.right as u32, rc.bottom as u32), space, place, text, &bar)).is_ok() { return; }
            *s = None;
        }
    });
}

unsafe fn toggle_full(h: HWND) {
    let saved = with(|w| w.full.take()).flatten();
    match saved {
        Some((style, r)) => {
            SetWindowLongPtrW(h, GWL_STYLE, style);
            let top = if with(|w| w.on_top).unwrap_or(false) { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(h, Some(top), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
        }
        None => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let style = GetWindowLongPtrW(h, GWL_STYLE);
            with(|w| w.full = Some((style, r)));
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            let m = mi.rcMonitor;
            SetWindowLongPtrW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
            let _ = SetWindowPos(h, Some(HWND_TOP), m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
        }
    }
    let _ = InvalidateRect(Some(h), None, false);
}
unsafe fn toggle_top(h: HWND) {
    let on = with(|w| { w.on_top = !w.on_top; w.on_top }).unwrap_or(false);
    let _ = SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    super::remember_on_top(on);
    let _ = InvalidateRect(Some(h), None, false);
}
fn disconnect() { with(|w| w.stop.store(true, SeqCst)); super::kick(); }

/// new picture shape (iPad turned): keep the window's area, change its shape
unsafe fn reshape(h: HWND, w: i32, hh: i32) {
    if with(|x| x.full.is_some()).unwrap_or(true) || IsZoomed(h).as_bool() { return; }
    let mut r = RECT::default();
    let _ = GetWindowRect(h, &mut r);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
    let work = mi.rcWork;
    let (mw, mh) = ((work.right - work.left) as f64 * 0.9, (work.bottom - work.top) as f64 * 0.9);
    let area = ((r.right - r.left) * (r.bottom - r.top)) as f64;
    let ratio = w as f64 / hh as f64;
    let mut ch = (area / ratio).sqrt();
    let mut cw = ch * ratio;
    let s = (mw / cw).min(mh / ch).min(1.0);
    cw *= s; ch *= s;
    let mut want = RECT { left: 0, top: 0, right: cw as i32, bottom: ch as i32 };
    let _ = AdjustWindowRectEx(&mut want, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
    let (nw, nh) = (want.right - want.left, want.bottom - want.top);
    let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let x = (cx - nw / 2).clamp(work.left, (work.right - nw).max(work.left));
    let y = (cy - nh / 2).clamp(work.top, (work.bottom - nh).max(work.top));
    let _ = SetWindowPos(h, None, x, y, nw, nh, SWP_NOZORDER | SWP_NOACTIVATE);
}

fn hit(h: HWND, lp: LPARAM) -> i32 {
    let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(h, &mut rc); }
    if !with(|w| Instant::now() < w.bar_until).unwrap_or(false) { return -1; }
    buttons(rc.right, rc.bottom).iter().position(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom).map_or(-1, |i| i as i32)
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_FRAME => { let _ = InvalidateRect(Some(h), None, false); LRESULT(0) }
        WM_SHAPE => { reshape(h, wp.0 as i32, lp.0 as i32); LRESULT(0) }
        WM_PAINT => { paint(h); LRESULT(0) }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let was = with(|w| Instant::now() < w.bar_until).unwrap_or(false);
            with(|w| w.bar_until = Instant::now() + Duration::from_millis(2500));
            let hv = hit(h, lp);
            let changed = with(|w| { let c = w.hover != hv; w.hover = hv; c }).unwrap_or(false);
            if !was || changed { let _ = InvalidateRect(Some(h), None, false); }
            SetTimer(Some(h), BAR_TIMER, 2600, None);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == BAR_TIMER => {
            let _ = KillTimer(Some(h), BAR_TIMER);
            with(|w| w.hover = -1);
            let _ = InvalidateRect(Some(h), None, false);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // in fullscreen the mouse pointer hides together with the bar
            let hide = with(|w| w.full.is_some() && Instant::now() >= w.bar_until).unwrap_or(false);
            if hide && (lp.0 & 0xFFFF) as u32 == HTCLIENT { SetCursor(None); return LRESULT(1); }
            DefWindowProcW(h, msg, wp, lp)
        }
        WM_LBUTTONUP => {
            match hit(h, lp) { 0 => toggle_full(h), 1 => toggle_top(h), 2 => disconnect(), _ => {} }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => { if hit(h, lp) < 0 { toggle_full(h); } LRESULT(0) }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_F11.0 { toggle_full(h); }
            if wp.0 as u16 == VK_ESCAPE.0 && with(|w| w.full.is_some()).unwrap_or(false) { toggle_full(h); }
            LRESULT(0)
        }
        WM_CLOSE => {
            // closing the window by hand ends the mirroring too
            disconnect();
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_QUIET_CLOSE => { let _ = DestroyWindow(h); LRESULT(0) }
        WM_DESTROY => { HWND_NOW.store(0, SeqCst); PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    #[test]
    fn reads_the_stream_line() {
        assert_eq!(stream_info("  Stream #0:0: Video: h264 (High), yuv420p(tv, bt709, progressive), 2880x2160, 25 fps"), Some((2880, 2160, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709)));
        assert_eq!(stream_info("  Stream #0:0: Video: hevc (Main), yuvj420p(pc, bt709/smpte432/iec61966-2-1), 1640x2360 [SAR 1:1 DAR 41:59], 60 fps"), Some((1640, 2360, DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709)));
        assert_eq!(stream_info("  Stream #0:0: Video: h264 (High), yuv420p(progressive), 1920x1080, 25 fps"), Some((1920, 1080, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709)));
        assert_eq!(stream_info("Press [q] to stop"), None);
    }
    /// PCD_TEST_STREAMS=<file>|<file>: every frame must come out before the next one goes in
    #[test]
    fn every_frame_at_once() {
        static GOT: AtomicU32 = AtomicU32::new(0);
        let Ok(list) = std::env::var("PCD_TEST_STREAMS") else { return };
        for file in list.split('|') {
            GOT.store(0, SeqCst);
            let codec = if file.ends_with("hevc") { Codec::H265 } else { Codec::H264 };
            let data = std::fs::read(file).unwrap();
            // the files are made with end marks (aud=1), so they can be cut into frames
            let mark: &[u8] = if codec == Codec::H265 { &[0, 0, 0, 1, 0x46, 1] } else { &[0, 0, 0, 1, 9] };
            let mut cuts: Vec<usize> = data.windows(mark.len()).enumerate().filter(|(_, w)| *w == mark).map(|(i, _)| i).collect();
            cuts.push(data.len());
            let frame = Arc::new(Mutex::new(Frame::default()));
            let mut p = Player::silent(frame.clone(), || { GOT.fetch_add(1, SeqCst); });
            p.format(1920, 1080, codec, &[1]);
            // ffmpeg reads the first pictures while it looks at the stream; they never come out.
            // After that every frame must come out before the next one goes in
            let warm = if codec == Codec::H265 { 4 } else { 2 };
            let (mut worst, mut sum, mut n) = (Duration::ZERO, Duration::ZERO, 0u32);
            for (i, w) in cuts.windows(2).enumerate() {
                let t = Instant::now();
                p.frame(&data[w[0] + mark.len() + 1..w[1]], i == 0);
                if i < warm { continue; }
                let want = i as u32 - warm as u32 + 1;
                while GOT.load(SeqCst) < want { assert!(t.elapsed() < Duration::from_secs(5), "{file}: frame {i} never came"); thread::yield_now(); }
                if i > warm { worst = worst.max(t.elapsed()); sum += t.elapsed(); n += 1; }
            }
            let f = frame.lock().unwrap();
            eprintln!("{file}: {} frames {}x{} {:?}, average {:?}, slowest {worst:?}", cuts.len() - 1, f.w, f.h, f.space, sum / n.max(1));
        }
    }
}
