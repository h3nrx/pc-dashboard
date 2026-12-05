// Deck: a remote control page for an old phone or tablet in the same Wi-Fi.
// A tiny web server (only while switched on), a password to log in, after that the
// device is remembered. The page polls /api/state and sends taps to /api/do.
use crate::audio::com;
use crate::clips::data;
use crate::{blocking, NO_WINDOW};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const PAGE: &str = include_str!("../deck/deck.html");
const ICON: &[u8] = include_bytes!("../icons/icon.png");
const PORT: u16 = 8778;
const MAX_SOUNDS: usize = 24;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Device { token: String, name: String, added: u64, seen: u64 }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound { id: String, name: String, ext: String }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Cfg { on: bool, salt: String, hash: String, devices: Vec<Device>, sounds: Vec<Sound> }

struct State { cfg: Cfg, error: String, port: u16, fails: u32, locked: Option<Instant> }

static ST: Mutex<Option<State>> = Mutex::new(None);
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
static RUN: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU64 = AtomicU64::new(0); // bumps on every start, so an old server loop knows it has to end
static LAST_ASK: Mutex<Option<Instant>> = Mutex::new(None);
static PING: Mutex<Option<Value>> = Mutex::new(None);
static PLAYERS: Mutex<Vec<windows::Media::Playback::MediaPlayer>> = Mutex::new(Vec::new());

fn now_s() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn dir() -> PathBuf { data().join("deck") }
fn sounds_dir() -> PathBuf { dir().join("sounds") }
fn cfg_path() -> PathBuf { data().join("deck.json") }

fn st<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut g = ST.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(|| State {
        cfg: fs::read(cfg_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(),
        error: String::new(), port: PORT, fails: 0, locked: None,
    });
    f(s)
}
fn save(cfg: &Cfg) -> Result<(), String> {
    let _ = fs::create_dir_all(data());
    let tmp = cfg_path().with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, cfg_path()).map_err(|_| "The Deck settings could not be saved".to_string())
}
fn emit() { if let Some(a) = APP.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = a.emit("deck", ()); } }

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn random(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::getrandom(&mut b); hex(&b) }
fn sha(s: &str) -> String { hex(&Sha256::digest(s.as_bytes())) }
/// a slow hash, so a copied deck.json doesn't give the password away quickly
fn pw_hash(salt: &str, pw: &str) -> String {
    let mut h = Sha256::digest(format!("{salt}:{pw}").as_bytes()).to_vec();
    for _ in 0..60_000 { let mut d = Sha256::new(); d.update(&h); d.update(salt.as_bytes()); h = d.finalize().to_vec(); }
    hex(&h)
}
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0 }

/// the address other devices in the Wi-Fi reach this PC at (no packet is sent)
fn lan_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("8.8.8.8", 80)).ok()?;
    match s.local_addr().ok()?.ip() { IpAddr::V4(v) if !v.is_loopback() && !v.is_unspecified() => Some(v), _ => None }
}
fn url() -> Option<String> { lan_ip().map(|ip| format!("http://{ip}:{}/", st(|s| s.port))) }

fn qr_svg(text: &str) -> String {
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else { return String::new() };
    let w = code.width();
    let colors = code.to_colors();
    let q = 2; // quiet zone
    let mut path = String::new();
    for (i, c) in colors.iter().enumerate() {
        if *c == qrcode::Color::Dark { path += &format!("M{} {}h1v1h-1z", i % w + q, i / w + q); }
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges"><rect width="{n}" height="{n}" fill="#fff"/><path d="{path}" fill="#111"/></svg>"##, n = w + 2 * q)
}

// ---------------------------------------------------------------- the app's tab

#[derive(Serialize)]
pub struct DeckState { on: bool, running: bool, url: String, qr: String, password: bool, devices: Vec<Value>, sounds: Vec<Sound>, error: String }

fn state_now() -> DeckState {
    let running = RUN.load(SeqCst);
    let url = if running { url().unwrap_or_default() } else { String::new() };
    let qr = if url.is_empty() { String::new() } else { qr_svg(&url) };
    st(|s| DeckState {
        on: s.cfg.on, running, qr, url,
        password: !s.cfg.hash.is_empty(),
        devices: s.cfg.devices.iter().map(|d| json!({ "id": &d.token[..12.min(d.token.len())], "name": d.name, "added": d.added, "seen": d.seen })).collect(),
        sounds: s.cfg.sounds.clone(), error: s.error.clone(),
    })
}

#[tauri::command]
pub fn deck_state() -> DeckState { state_now() }

#[tauri::command]
pub async fn deck_set(on: Option<bool>, password: Option<String>, forget: Option<String>) -> Result<DeckState, String> {
    blocking(move || {
        if let Some(pw) = password {
            let pw = pw.trim().to_string();
            if pw.chars().count() < 4 { return Err("The password needs at least 4 characters".into()); }
            if pw.chars().count() > 64 { return Err("The password is too long".into()); }
            let salt = random(16);
            let hash = pw_hash(&salt, &pw);
            // a new password logs every device out
            let cfg = st(|s| { s.cfg.salt = salt; s.cfg.hash = hash; s.cfg.devices.clear(); s.cfg.clone() });
            save(&cfg)?;
        }
        if let Some(f) = forget.filter(|f| !f.is_empty()) {
            let cfg = st(|s| { s.cfg.devices.retain(|d| f != "all" && !d.token.starts_with(&f)); s.cfg.clone() });
            save(&cfg)?;
        }
        if let Some(o) = on {
            if o && st(|s| s.cfg.hash.is_empty()) { return Err("Set a password first".into()); }
            let cfg = st(|s| { s.cfg.on = o; s.cfg.clone() });
            save(&cfg)?;
            if o { start_server(); } else { stop(); }
        }
        Ok(state_now())
    })
    .await
}

#[tauri::command]
pub async fn deck_sound_add(app: AppHandle) -> Result<DeckState, String> {
    let owner = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        if st(|s| s.cfg.sounds.len()) >= MAX_SOUNDS { return Err(format!("{MAX_SOUNDS} sounds at most")); }
        let files = unsafe { pick_sounds(owner) };
        for src in files {
            if st(|s| s.cfg.sounds.len()) >= MAX_SOUNDS { break; }
            let src = PathBuf::from(src);
            let size = fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            if size == 0 || size > 10 << 20 { return Err("A sound can be 10 MB at most".into()); }
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !["mp3", "wav", "m4a", "aac", "wma", "flac"].contains(&ext.as_str()) { return Err("Pick an MP3, WAV, M4A or FLAC file".into()); }
            let name: String = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Sound").replace(['_', '-'], " ").trim().chars().take(24).collect();
            let id = random(6);
            let _ = fs::create_dir_all(sounds_dir());
            fs::copy(&src, sounds_dir().join(format!("{id}.{ext}"))).map_err(|_| "The sound could not be copied".to_string())?;
            let cfg = st(|s| { s.cfg.sounds.push(Sound { id, name, ext }); s.cfg.clone() });
            save(&cfg)?;
        }
        Ok(state_now())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn deck_sound_edit(id: String, name: Option<String>, remove: Option<bool>) -> Result<DeckState, String> {
    blocking(move || {
        let cfg = st(|s| {
            if remove == Some(true) {
                if let Some(x) = s.cfg.sounds.iter().find(|x| x.id == id) { let _ = fs::remove_file(sounds_dir().join(format!("{}.{}", x.id, x.ext))); }
                s.cfg.sounds.retain(|x| x.id != id);
            } else if let Some(n) = name {
                let n: String = n.trim().chars().filter(|c| !c.is_control()).take(24).collect();
                if let Some(x) = s.cfg.sounds.iter_mut().find(|x| x.id == id) { if !n.is_empty() { x.name = n; } }
            }
            s.cfg.clone()
        });
        save(&cfg)?;
        Ok(state_now())
    })
    .await
}

#[tauri::command]
pub async fn deck_sound_play(id: String) -> Result<(), String> { blocking(move || play(&id)).await }

unsafe fn pick_sounds(owner: isize) -> Vec<String> {
    use windows::core::w;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    let mut out = Vec::new();
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let Ok(d) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_ALL) else { return out };
    let types = [COMDLG_FILTERSPEC { pszName: w!("Sounds"), pszSpec: w!("*.mp3;*.wav;*.m4a;*.aac;*.wma;*.flac") }];
    let _ = d.SetFileTypes(&types);
    let _ = d.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT);
    if let Ok(m) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Music, KF_FLAG_DEFAULT, None) { let _ = d.SetDefaultFolder(&m); }
    if d.Show(Some(HWND(owner as _))).is_err() { return out; }
    let Ok(items) = d.GetResults() else { return out };
    for i in 0..items.GetCount().unwrap_or(0) {
        if let Ok(p) = items.GetItemAt(i).and_then(|it| it.GetDisplayName(SIGDN_FILESYSPATH)) {
            if let Ok(s) = p.to_string() { out.push(s); }
            CoTaskMemFree(Some(p.0 as _));
        }
    }
    out
}

fn play(id: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Foundation::Uri;
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};
    let s = st(|s| s.cfg.sounds.iter().find(|x| x.id == id).cloned()).ok_or("That sound is gone")?;
    let path = sounds_dir().join(format!("{}.{}", s.id, s.ext));
    if !path.exists() { return Err("That sound is gone".into()); }
    com();
    let url = format!("file:///{}", path.to_string_lossy().replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23"));
    let src = MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(url)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let p = MediaPlayer::new().map_err(|e| e.to_string())?;
    p.SetSource(&src).map_err(|e| e.to_string())?;
    p.Play().map_err(|e| e.to_string())?;
    let mut all = PLAYERS.lock().unwrap_or_else(|e| e.into_inner());
    // players that are done can go; a few may overlap like on a real soundboard
    all.retain(|x| x.PlaybackSession().and_then(|s| s.PlaybackState()).map(|st| st == MediaPlaybackState::Playing || st == MediaPlaybackState::Opening || st == MediaPlaybackState::Buffering).unwrap_or(false));
    while all.len() >= 6 { let old = all.remove(0); let _ = old.Pause(); }
    all.push(p);
    Ok(())
}
fn stop_sounds() {
    let mut all = PLAYERS.lock().unwrap_or_else(|e| e.into_inner());
    for p in all.drain(..) { let _ = p.Pause(); }
}

// ---------------------------------------------------------------- the server

pub fn start(app: &AppHandle) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
    if st(|s| s.cfg.on && !s.cfg.hash.is_empty()) { std::thread::spawn(start_server); }
}

pub fn stop() {
    RUN.store(false, SeqCst);
    GEN.fetch_add(1, SeqCst);
    stop_sounds();
}

fn start_server() {
    if RUN.load(SeqCst) { return; }
    // switched off a moment ago: the old server lets go of the port within a few tries
    let mut bound = None;
    for _ in 0..15 {
        if let Ok(l) = TcpListener::bind(("0.0.0.0", PORT)) { bound = Some(l); break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    let Some(listener) = bound else { st(|s| s.error = format!("Port {PORT} is used by another program")); emit(); return; };
    let _ = listener.set_nonblocking(true);
    st(|s| { s.error.clear(); s.port = PORT; });
    RUN.store(true, SeqCst);
    let gen = GEN.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || ping_loop(gen));
    std::thread::spawn(move || {
        while RUN.load(SeqCst) && GEN.load(SeqCst) == gen {
            match listener.accept() {
                Ok((s, peer)) => { std::thread::spawn(move || { let _ = handle(s, peer); }); }
                Err(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
    });
    emit();
}

struct Req { method: String, path: String, query: String, headers: Vec<(String, String)>, body: Vec<u8> }
impl Req {
    fn header(&self, k: &str) -> &str { self.headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.as_str()).unwrap_or("") }
    fn cookie(&self, k: &str) -> String {
        self.header("cookie").split(';').filter_map(|c| c.trim().split_once('=')).find(|(n, _)| *n == k).map(|(_, v)| v.to_string()).unwrap_or_default()
    }
}

fn read_req(s: &mut TcpStream) -> Option<Req> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(8)));
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let end = loop {
        let n = s.read(&mut chunk).ok()?;
        if n == 0 { return None; }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break i; }
        if buf.len() > 16 << 10 { return None; }
    };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    let (path, query) = target.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((target, String::new()));
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    if len > 64 << 10 { return None; }
    let mut body = buf[end + 4..].to_vec();
    while body.len() < len {
        let n = s.read(&mut chunk).ok()?;
        if n == 0 { break; }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some(Req { method, path, query, headers, body })
}

fn send(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8], extra: &str) {
    let reason = match code { 200 => "OK", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 429 => "Too Many Requests", _ => "Error" };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}
fn send_json(s: &mut TcpStream, code: u16, v: &Value, extra: &str) { send(s, code, "application/json; charset=utf-8", v.to_string().as_bytes(), extra); }

/// only plain addresses, so a web page from the internet can't reach the server through a fake domain name
fn host_ok(h: &str) -> bool {
    let host = if let Some(rest) = h.strip_prefix('[') { rest.split(']').next().unwrap_or("") } else { h.rsplit_once(':').map(|(a, _)| a).unwrap_or(h) };
    host.parse::<IpAddr>().is_ok() || host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".local")
}

fn device_name(ua: &str) -> String {
    let ua_l = ua.to_ascii_lowercase();
    let kind = if ua_l.contains("ipad") || (ua_l.contains("macintosh") && ua_l.contains("mobile")) { "iPad" }
        else if ua_l.contains("iphone") { "iPhone" }
        else if ua_l.contains("android") { if ua_l.contains("mobile") { "Android phone" } else { "Android tablet" } }
        else if ua_l.contains("windows") { "Windows PC" }
        else if ua_l.contains("macintosh") { "Mac" }
        else { "Browser" };
    kind.to_string()
}

fn authed(r: &Req) -> Option<String> {
    let t = r.cookie("deck");
    if t.len() != 64 { return None; }
    let h = sha(&t);
    st(|s| {
        let d = s.cfg.devices.iter_mut().find(|d| same(&d.token, &h))?;
        // "last seen" is saved at most every 10 minutes
        let n = now_s();
        let dirty = n.saturating_sub(d.seen) > 600;
        d.seen = n;
        if dirty { let _ = save(&s.cfg); }
        Some(h)
    })
}

fn handle(mut s: TcpStream, _peer: SocketAddr) -> Option<()> {
    let r = read_req(&mut s)?;
    if !RUN.load(SeqCst) { return None; }
    if !host_ok(r.header("host")) { send(&mut s, 403, "text/plain", b"forbidden", ""); return Some(()); }
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => send(&mut s, 200, "text/html; charset=utf-8", PAGE.as_bytes(), ""),
        ("GET", "/icon.png") | ("GET", "/apple-touch-icon.png") => send(&mut s, 200, "image/png", ICON, ""),
        ("GET", "/manifest.webmanifest") => {
            let m = json!({ "name": "PC Deck", "short_name": "Deck", "display": "standalone", "start_url": "/", "background_color": "#0b0c0f", "theme_color": "#0b0c0f",
                "icons": [{ "src": "/icon.png", "sizes": "256x256", "type": "image/png" }] });
            send(&mut s, 200, "application/manifest+json", m.to_string().as_bytes(), "");
        }
        ("POST", p) => {
            // a page from somewhere else can't send this header without asking first, and nobody answers that question
            if r.header("x-deck") != "1" { send(&mut s, 403, "text/plain", b"forbidden", ""); return Some(()); }
            match p {
                "/api/login" => login(&mut s, &r),
                "/api/logout" => {
                    if let Some(h) = authed(&r) { let cfg = st(|x| { x.cfg.devices.retain(|d| d.token != h); x.cfg.clone() }); let _ = save(&cfg); emit(); }
                    send_json(&mut s, 200, &json!({ "ok": true }), "Set-Cookie: deck=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict\r\n");
                }
                "/api/do" => {
                    if authed(&r).is_none() { send_json(&mut s, 401, &json!({ "error": "login" }), ""); return Some(()); }
                    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
                    match act(&v) {
                        Ok(()) => send_json(&mut s, 200, &json!({ "ok": true }), ""),
                        Err(e) => send_json(&mut s, 400, &json!({ "error": e }), ""),
                    }
                }
                _ => send(&mut s, 404, "text/plain", b"not found", ""),
            }
        }
        ("GET", "/api/state") => {
            if authed(&r).is_none() { send_json(&mut s, 401, &json!({ "error": "login" }), ""); return Some(()); }
            *LAST_ASK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            let art = r.query.split('&').find_map(|kv| kv.strip_prefix("art=")).unwrap_or("").to_string();
            send_json(&mut s, 200, &snapshot(&art), "");
        }
        _ => send(&mut s, 404, "text/plain", b"not found", ""),
    }
    Some(())
}

fn login(s: &mut TcpStream, r: &Req) {
    let locked = st(|x| match x.locked { Some(t) if t.elapsed() < Duration::from_secs(60) => true, Some(_) => { x.locked = None; x.fails = 0; false } None => false });
    if locked { send_json(s, 429, &json!({ "error": "wait" }), ""); return; }
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    let pw = v["password"].as_str().unwrap_or("").trim().to_string();
    let (salt, hash) = st(|x| (x.cfg.salt.clone(), x.cfg.hash.clone()));
    if hash.is_empty() || !same(&pw_hash(&salt, &pw), &hash) {
        std::thread::sleep(Duration::from_millis(600));
        let now_locked = st(|x| { x.fails += 1; if x.fails >= 5 { x.locked = Some(Instant::now()); true } else { false } });
        send_json(s, if now_locked { 429 } else { 401 }, &json!({ "error": if now_locked { "wait" } else { "wrong" } }), "");
        return;
    }
    let token = random(32);
    let dev = Device { token: sha(&token), name: device_name(r.header("user-agent")), added: now_s(), seen: now_s() };
    let cfg = st(|x| { x.fails = 0; x.cfg.devices.push(dev); if x.cfg.devices.len() > 20 { x.cfg.devices.remove(0); } x.cfg.clone() });
    let _ = save(&cfg);
    emit();
    send_json(s, 200, &json!({ "ok": true }), &format!("Set-Cookie: deck={token}; Max-Age=31536000; Path=/; HttpOnly; SameSite=Strict\r\n"));
}

// ---------------------------------------------------------------- what the page shows

fn snapshot(art_known: &str) -> Value {
    let rt = tauri::async_runtime::block_on(async {
        let stats = crate::stats().await;
        let media = crate::media::media_now().await;
        let mixer = crate::audio::volume_list().await.ok();
        (stats, media, mixer)
    });
    let (stats, media, mixer) = rt;
    let clips = serde_json::to_value(crate::clips::clips_state()).unwrap_or(Value::Null);
    let mut media = serde_json::to_value(media).unwrap_or(Value::Null);
    if let Some(m) = media.as_object_mut() {
        let art = m.remove("art").and_then(|a| a.as_str().map(str::to_string)).unwrap_or_default();
        let key = if art.is_empty() { String::new() } else { format!("{:x}", { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); art.hash(&mut h); h.finish() }) };
        if !key.is_empty() && key != art_known { m.insert("art".into(), json!(art)); }
        m.insert("art_key".into(), json!(key));
    }
    let plan = serde_json::to_value(crate::plan::plan_get()).unwrap_or(Value::Null);
    let today = plan["today"].as_str().unwrap_or("").to_string();
    let todos: Vec<Value> = plan["todos"].as_array().map(|a| a.iter()
        .filter(|t| !t["done"].as_bool().unwrap_or(false))
        .filter(|t| { let d = t["due"].as_str().unwrap_or(""); !d.is_empty() && d <= today.as_str() })
        .take(8)
        .map(|t| json!({ "id": t["id"], "text": t["text"], "time": t["time"], "late": t["due"].as_str().unwrap_or("") < today.as_str() }))
        .collect()).unwrap_or_default();
    let mut events: Vec<&Value> = plan["events"].as_array().map(|a| a.iter().filter(|e| e["date"].as_str().unwrap_or("") >= today.as_str()).collect()).unwrap_or_default();
    events.sort_by_key(|e| (e["date"].as_str().unwrap_or("").to_string(), e["time"].as_str().unwrap_or("").to_string()));
    let next = events.first().map(|e| json!({ "title": e["title"], "date": e["date"], "time": e["time"], "color": e["color"] }));
    json!({
        "lang": clips["lang"],
        "today": today,
        "stats": stats,
        "clips": { "on": clips["on"], "active": clips["active"], "recording": clips["recording"], "saving": clips["saving"], "secs": clips["secs"] },
        "media": media,
        "mixer": mixer,
        "todos": todos,
        "next": next,
        "ping": PING.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        "sounds": st(|s| s.cfg.sounds.iter().map(|x| json!({ "id": x.id, "name": x.name })).collect::<Vec<_>>()),
    })
}

fn act(v: &Value) -> Result<(), String> {
    let a = v["a"].as_str().unwrap_or("");
    let rt = |f: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>>| tauri::async_runtime::block_on(f);
    match a {
        "clip" => { crate::clips::clips_save(); Ok(()) }
        "record" => rt(Box::pin(async { crate::clips::clips_record().await.map(|_| ()) })),
        "media" => {
            let cmd = v["cmd"].as_str().unwrap_or("").to_string();
            if !["toggle", "next", "prev"].contains(&cmd.as_str()) { return Err("unknown".into()); }
            rt(Box::pin(crate::media::media_cmd(cmd, None)))
        }
        "volume" => {
            let key = v["key"].as_str().unwrap_or("").to_string();
            if key.is_empty() { return Err("unknown".into()); }
            let volume = v["volume"].as_f64().map(|x| x as f32);
            let muted = v["muted"].as_bool();
            rt(Box::pin(crate::audio::volume_set(key, volume, muted)))
        }
        "sound" => play(v["id"].as_str().unwrap_or("")),
        "stop" => { stop_sounds(); Ok(()) }
        "todo" => {
            let id = v["id"].as_str().unwrap_or("");
            let plan = serde_json::to_value(crate::plan::plan_get()).map_err(|e| e.to_string())?;
            let mut todos: Vec<crate::plan::Todo> = serde_json::from_value(plan["todos"].clone()).map_err(|e| e.to_string())?;
            let t = todos.iter_mut().find(|t| t.id == id).ok_or("That to-do is gone")?;
            t.done = !t.done;
            crate::plan::todos_save(todos).map(|_| ())
        }
        "lock" => run("rundll32.exe", &["user32.dll,LockWorkStation"]),
        "sleep" => {
            // first answer the phone, then go to sleep
            std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(800)); unsafe { let _ = windows::Win32::System::Power::SetSuspendState(false, false, false); } });
            Ok(())
        }
        "restart" => run("shutdown.exe", &["/r", "/t", "5"]),
        _ => Err("unknown".into()),
    }
}

fn run(exe: &str, args: &[&str]) -> Result<(), String> {
    let p = std::env::var("SystemRoot").map(|r| PathBuf::from(r).join("System32").join(exe)).unwrap_or_else(|_| PathBuf::from(exe));
    Command::new(p).args(args).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- ping of the game that runs

/// the game in front: its name and process id. Steam, Epic and Riot games count, and anything in fullscreen.
fn game() -> Option<(String, u32)> {
    use windows::Win32::Foundation::{CloseHandle, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};
    unsafe {
        let w = GetForegroundWindow();
        if w.0.is_null() { return None; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid as *mut u32));
        if pid == 0 || pid == std::process::id() { return None; }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok { return None; }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let low = path.to_ascii_lowercase();
        let stem = PathBuf::from(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let skip = ["explorer", "chrome", "msedge", "firefox", "opera", "brave", "discord", "spotify", "code", "steam", "steamwebhelper", "epicgameslauncher", "searchhost", "shellexperiencehost", "applicationframehost", "lockapp"];
        if skip.contains(&stem.to_ascii_lowercase().as_str()) { return None; }
        for marker in ["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\"] {
            if let Some(i) = low.find(marker) {
                let rest = &path[i + marker.len()..];
                let name = rest.split('\\').next().unwrap_or(&stem).to_string();
                return Some((name, pid));
            }
        }
        // anything else only counts in fullscreen
        let mut r = RECT::default();
        let _ = GetWindowRect(w, &mut r);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return None; }
        let m = mi.rcMonitor;
        (r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom).then_some((stem, pid))
    }
}

/// a server the game talks to over TCP; many games only use UDP, then there is none
fn game_server(pid: u32) -> Option<SocketAddr> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_CONNECTIONS};
    use windows::Win32::Networking::WinSock::AF_INET;
    unsafe {
        let mut size = 0u32;
        let _ = GetExtendedTcpTable(None, &mut size, false, AF_INET.0 as u32, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        if size == 0 { return None; }
        let mut buf = vec![0u8; size as usize + 1024];
        size = buf.len() as u32;
        if GetExtendedTcpTable(Some(buf.as_mut_ptr() as _), &mut size, false, AF_INET.0 as u32, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 { return None; }
        let t = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
        let rows = std::slice::from_raw_parts(t.table.as_ptr(), t.dwNumEntries as usize);
        let mut best: Option<(i32, SocketAddr)> = None;
        for r in rows.iter().filter(|r| r.dwOwningPid == pid && r.dwState == 5) { // 5 = established
            let ip = Ipv4Addr::from(u32::from_be(r.dwRemoteAddr));
            let port = u16::from_be((r.dwRemotePort & 0xffff) as u16);
            if ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() { continue; }
            // web ports are mostly shops, news and stats; a game server port wins
            let score = if port == 443 || port == 80 { 1 } else { 2 };
            if best.map_or(true, |(b, _)| score > b) { best = Some((score, SocketAddr::new(IpAddr::V4(ip), port))); }
        }
        best.map(|(_, a)| a)
    }
}

fn ping_loop(gen: u64) {
    let mut hist: VecDeque<u32> = VecDeque::new();
    let mut last_game: Option<(String, u32, Instant)> = None;
    let mut target_key = String::new();
    while RUN.load(SeqCst) && GEN.load(SeqCst) == gen {
        let asked = LAST_ASK.lock().unwrap_or_else(|e| e.into_inner()).map_or(false, |t| t.elapsed() < Duration::from_secs(15));
        if !asked { std::thread::sleep(Duration::from_secs(1)); continue; }
        if let Some((n, p)) = game() { last_game = Some((n, p, Instant::now())); }
        // keep the game for a while when something else is in front (alt-tab, the dashboard itself)
        if last_game.as_ref().is_some_and(|g| g.2.elapsed() > Duration::from_secs(120)) { last_game = None; }
        let server = last_game.as_ref().and_then(|g| game_server(g.1));
        let (label, from_game, ms) = match (&last_game, server) {
            (Some((n, _, _)), Some(addr)) => (n.clone(), true, crate::net::ping_addr(addr)),
            (Some((n, _, _)), None) => (n.clone(), false, crate::net::ping_addr(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443))),
            (None, _) => (String::new(), false, crate::net::ping_addr(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443))),
        };
        let key = format!("{label}|{from_game}");
        if key != target_key { hist.clear(); target_key = key; }
        if let Some(m) = ms { hist.push_back(m); if hist.len() > 30 { hist.pop_front(); } }
        *PING.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({ "game": label, "server": from_game, "ms": ms, "hist": hist }));
        std::thread::sleep(Duration::from_secs(2));
    }
    *PING.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert!(host_ok("192.168.178.20:8778"));
        assert!(host_ok("[fe80::1]:8778"));
        assert!(host_ok("my-pc.local:8778"));
        assert!(!host_ok("evil.example.com:8778"));
        assert!(!host_ok("192.168.178.20.evil.com"));
        assert!(!host_ok(""));
    }

    #[test]
    fn password() {
        let salt = random(16);
        let h = pw_hash(&salt, "geheim");
        assert!(same(&h, &pw_hash(&salt, "geheim")));
        assert!(!same(&h, &pw_hash(&salt, "Geheim")));
        assert!(!same(&h, &pw_hash(&random(16), "geheim")));
        assert_eq!(random(32).len(), 64);
    }

    #[test]
    fn devices() {
        assert_eq!(device_name("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)"), "iPhone");
        assert_eq!(device_name("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit Mobile/15E148"), "iPad");
        assert_eq!(device_name("Mozilla/5.0 (Linux; Android 13; SM-T500) AppleWebKit"), "Android tablet");
        assert_eq!(device_name("Mozilla/5.0 (Linux; Android 13; Pixel 7) Mobile Safari"), "Android phone");
    }

    #[test]
    fn qr() {
        let s = qr_svg("http://192.168.178.20:8778/");
        assert!(s.starts_with("<svg") && s.contains("<path d=\"M"));
    }

    #[test]
    fn page_is_inside() {
        assert!(PAGE.contains("/api/state") && PAGE.contains("x-deck"));
    }
}
