// Calendar + to-dos. Own events and to-dos live in plan.json; an iCloud calendar can be linked both ways
// (CalDAV with an app-specific password, kept encrypted by Windows). Reminders pop up at the bottom right.
pub mod caldav;
pub mod ical;
pub mod remind;
pub mod time;

use crate::clips::data;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use time::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Todo { pub id: String, pub text: String, pub done: bool, pub due: String, pub time: String, pub remind: bool, pub created: u64, pub done_at: u64 }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: String, pub title: String, pub date: String, pub time: String, pub end: String, pub color: String,
    /// minutes before; -1 = no reminder
    pub remind: i32,
    /// "" = only in the dashboard, else the address of an iCloud calendar
    pub cal: String,
    /// part of a repeating iCloud event: change it on the iPhone
    pub recur: bool,
    pub location: String,
    pub notes: String,
    pub url: String,
}
impl Default for Event {
    fn default() -> Self { Event { id: String::new(), title: String::new(), date: String::new(), time: String::new(), end: String::new(), color: "silver".into(), remind: -1, cal: String::new(), recur: false, location: String::new(), notes: String::new(), url: String::new() } }
}

/// what the server knows about an iCloud event
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Meta { href: String, etag: String, raw: String, dirty: bool }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings { pub reminders: bool, pub remind_default: i32 }
impl Default for Settings { fn default() -> Self { Settings { reminders: true, remind_default: 15 } } }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Store { todos: Vec<Todo>, events: Vec<Event>, meta: BTreeMap<String, Meta>, settings: Settings, fired: Vec<String>, gone: Vec<(String, String)> }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cal { pub href: String, pub name: String, pub color: String, pub show: bool, pub write: bool }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Apple { user: String, pass: String, home: String, cals: Vec<Cal>, target: String, last: u64 }

#[derive(Serialize)]
pub struct AppleView { user: String, connected: bool, cals: Vec<Cal>, target: String, syncing: bool, error: String, last: u64 }
#[derive(Serialize)]
pub struct View { todos: Vec<Todo>, events: Vec<Event>, settings: Settings, apple: AppleView, today: String }

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static APPLE: Mutex<Option<Apple>> = Mutex::new(None);
static ERROR: Mutex<String> = Mutex::new(String::new());
static SYNCING: AtomicBool = AtomicBool::new(false);
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);

fn store_path() -> PathBuf { data().join("plan.json") }
fn apple_path() -> PathBuf { data().join("apple.json") }
fn load<T: for<'a> Deserialize<'a> + Default>(p: PathBuf) -> T { fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn write<T: Serialize>(p: PathBuf, v: &T) -> Result<(), String> {
    let _ = fs::create_dir_all(data());
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).and_then(|_| fs::rename(&tmp, &p)).map_err(|e| format!("Could not save ({e})"))
}
fn st<R>(f: impl FnOnce(&mut Store) -> R) -> R { let mut g = STORE.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(|| load(store_path()))) }
fn ap<R>(f: impl FnOnce(&mut Apple) -> R) -> R { let mut g = APPLE.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(|| load(apple_path()))) }
fn save_store() -> Result<(), String> { let s = st(|s| s.clone()); write(store_path(), &s) }
fn save_apple() -> Result<(), String> { let a = ap(|a| a.clone()); write(apple_path(), &a) }
fn set_error(e: &str) { *ERROR.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string(); }
pub(crate) fn emit() { if let Some(a) = APP.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = a.emit("plan", ()); } }
fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
fn rand_hex(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::getrandom(&mut b); b.iter().map(|x| format!("{x:02x}")).collect() }
fn cut(s: &str, max: usize) -> String { s.trim().replace(['\r', '\n'], " ").chars().take(max).collect() }

/* ---------- the password, encrypted for this Windows user only ---------- */
pub(crate) fn protect(plain: &str, encrypt: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::*;
    let bytes: Vec<u8> = if encrypt { plain.as_bytes().to_vec() } else { (0..plain.len() / 2).filter_map(|i| u8::from_str_radix(plain.get(i * 2..i * 2 + 2)?, 16).ok()).collect() };
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        if encrypt { CryptProtectData(&input, windows::core::w!("PC Dashboard"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
        else { CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
    };
    if ok.is_err() || out.pbData.is_null() { return None; }
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe { let _ = LocalFree(Some(HLOCAL(out.pbData as _))); }
    Some(v)
}
fn creds() -> Option<caldav::Creds> {
    let (user, enc) = ap(|a| (a.user.clone(), a.pass.clone()));
    if user.is_empty() || enc.is_empty() { return None; }
    let pass = String::from_utf8(protect(&enc, false)?).ok()?;
    Some(caldav::Creds { user, pass })
}

fn view() -> View {
    let (d, _) = now_local();
    let (todos, events, settings) = st(|s| (s.todos.clone(), s.events.clone(), s.settings.clone()));
    let a = ap(|a| a.clone());
    View {
        todos, events, settings, today: date_str(d),
        apple: AppleView { connected: !a.user.is_empty() && !a.pass.is_empty(), user: a.user, cals: a.cals, target: a.target, syncing: SYNCING.load(SeqCst), error: ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone(), last: a.last },
    }
}

#[tauri::command]
pub fn plan_get() -> View { view() }

#[tauri::command]
pub fn todos_save(todos: Vec<Todo>) -> Result<View, String> {
    let mut v: Vec<Todo> = todos.into_iter().filter(|t| !t.id.is_empty()).map(|mut t| {
        t.text = cut(&t.text, 300);
        if parse_date(&t.due).is_none() { t.due.clear(); }
        if parse_time(&t.time).is_none() || t.due.is_empty() { t.time.clear(); }
        if t.due.is_empty() { t.remind = false; }
        if !t.done { t.done_at = 0; } else if t.done_at == 0 { t.done_at = now_ms(); }
        if t.created == 0 { t.created = now_ms(); }
        t
    }).filter(|t| !t.text.is_empty()).collect();
    v.truncate(1000);
    st(|s| s.todos = v);
    save_store()?;
    emit();
    Ok(view())
}

#[tauri::command]
pub async fn event_save(ev: Event) -> Result<View, String> {
    crate::blocking(move || {
        let mut e = ev;
        e.title = cut(&e.title, 200);
        e.location = cut(&e.location, 300);
        e.notes = e.notes.replace("\r\n", "\n").trim_end().chars().take(10000).collect();
        e.url = cut(&e.url, 1000);
        if !e.url.is_empty() && !e.url.contains("://") { e.url = format!("https://{}", e.url); }
        if e.url.chars().any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>') { e.url.clear(); }
        if e.title.is_empty() { return Err("The event needs a title".to_string()); }
        let day = parse_date(&e.date).ok_or("Pick a day")?;
        if parse_time(&e.time).is_none() { e.time.clear(); e.end.clear(); }
        if parse_time(&e.end).is_none() || parse_time(&e.end) <= parse_time(&e.time) { e.end.clear(); }
        if !["silver", "sky", "mint", "amber", "rose", "violet"].contains(&e.color.as_str()) { e.color = "silver".into(); }
        e.remind = if e.remind < 0 { -1 } else { e.remind.min(7 * 1440) };
        e.recur = false;
        let cals = ap(|a| a.cals.clone());
        if !e.cal.is_empty() && !cals.iter().any(|c| c.href == e.cal && c.write) { e.cal.clear(); }
        let old = st(|s| s.events.iter().find(|x| x.id == e.id).cloned());
        if let Some(o) = &old { if o.recur { return Err("Repeating events can only be changed on your iPhone".to_string()); } }
        // moved to another calendar: delete there, create anew here
        if let Some(o) = &old {
            if o.cal != e.cal {
                if !o.cal.is_empty() { st(|s| if let Some(m) = s.meta.remove(&o.id) { if !m.etag.is_empty() || !m.raw.is_empty() { s.gone.push((m.href, m.etag)); } }); }
                st(|s| s.events.retain(|x| x.id != o.id));
                e.id.clear();
            }
        }
        if e.id.is_empty() {
            if e.cal.is_empty() { e.id = format!("l|{}", rand_hex(8)); }
            else {
                let uid = format!("{}@pc-dashboard", rand_hex(12).to_uppercase());
                e.id = format!("ap|{uid}");
                st(|s| s.meta.insert(e.id.clone(), Meta { href: format!("{}{}.ics", e.cal.trim_end_matches('/').to_string() + "/", uid), ..Default::default() }));
            }
        }
        let _ = day;
        st(|s| {
            if let Some(m) = s.meta.get_mut(&e.id) { m.dirty = true; }
            match s.events.iter_mut().find(|x| x.id == e.id) { Some(x) => *x = e.clone(), None => s.events.push(e.clone()) }
            s.events.truncate(5000);
        });
        save_store()?;
        emit();
        if !e.cal.is_empty() { thread::spawn(sync); }
        Ok(view())
    }).await
}

#[tauri::command]
pub async fn event_delete(id: String) -> Result<View, String> {
    crate::blocking(move || {
        let Some(e) = st(|s| s.events.iter().find(|x| x.id == id).cloned()) else { return Ok(view()) };
        if e.recur { return Err("Repeating events can only be changed on your iPhone".to_string()); }
        st(|s| {
            s.events.retain(|x| x.id != id);
            if let Some(m) = s.meta.remove(&id) { if !m.raw.is_empty() { s.gone.push((m.href, m.etag)); } }
        });
        save_store()?;
        emit();
        if !e.cal.is_empty() { thread::spawn(sync); }
        Ok(view())
    }).await
}

#[tauri::command]
pub fn plan_settings(reminders: Option<bool>, remind_default: Option<i32>) -> Result<View, String> {
    st(|s| {
        if let Some(r) = reminders { s.settings.reminders = r; }
        if let Some(d) = remind_default { s.settings.remind_default = if d < 0 { -1 } else { d.min(7 * 1440) }; }
    });
    save_store()?;
    emit();
    Ok(view())
}

#[tauri::command]
pub async fn apple_connect(user: String, pass: String) -> Result<View, String> {
    crate::blocking(move || {
        let user = user.trim().to_string();
        let pass: String = pass.chars().filter(|c| !c.is_whitespace()).collect();
        if !user.contains('@') { return Err("Enter the email address of your Apple ID".to_string()); }
        if pass.len() < 16 { return Err("An app-specific password looks like abcd-efgh-ijkl-mnop".to_string()); }
        let c = caldav::Creds { user: user.clone(), pass: pass.clone() };
        let (home, cals) = caldav::discover(&c)?;
        let enc: String = protect(&pass, true).ok_or("Windows could not encrypt the password")?.iter().map(|b| format!("{b:02x}")).collect();
        ap(|a| {
            let target = cals.iter().find(|c| c.write).map(|c| c.href.clone()).unwrap_or_default();
            *a = Apple { user, pass: enc, home, cals: cals.into_iter().map(|c| Cal { href: c.href, name: c.name, color: c.color, show: true, write: c.write }).collect(), target, last: 0 };
        });
        save_apple()?;
        set_error("");
        thread::spawn(sync);
        Ok(view())
    }).await
}

#[tauri::command]
pub fn apple_disconnect() -> Result<View, String> {
    ap(|a| *a = Apple::default());
    let _ = save_apple();
    // the iCloud events stay on the iPhone; here they go
    st(|s| { s.events.retain(|e| e.cal.is_empty()); s.meta.clear(); s.gone.clear(); });
    save_store()?;
    set_error("");
    emit();
    Ok(view())
}

#[tauri::command]
pub fn apple_cal(href: String, show: Option<bool>, target: Option<bool>) -> Result<View, String> {
    ap(|a| {
        if let Some(c) = a.cals.iter_mut().find(|c| c.href == href) { if let Some(s) = show { c.show = s; } }
        if target == Some(true) && a.cals.iter().any(|c| c.href == href && c.write) { a.target = href.clone(); }
    });
    save_apple()?;
    if show == Some(false) { st(|s| s.events.retain(|e| e.cal != href || s.meta.get(&e.id).map(|m| m.dirty).unwrap_or(false))); let _ = save_store(); }
    emit();
    if show == Some(true) { thread::spawn(sync); }
    Ok(view())
}

#[tauri::command]
pub fn apple_sync() -> View { thread::spawn(sync); view() }

/* ---------- sync with iCloud: first send our changes, then take everything from the server ---------- */
fn sync() {
    if SYNCING.swap(true, SeqCst) { return; }
    emit();
    let r = sync_inner();
    SYNCING.store(false, SeqCst);
    match r { Ok(()) => set_error(""), Err(e) => set_error(&e) }
    emit();
}
fn sync_inner() -> Result<(), String> {
    let Some(c) = creds() else { return Ok(()) };
    // 1. deletes
    for (href, etag) in st(|s| s.gone.clone()) {
        let h: Vec<(&str, &str)> = if etag.is_empty() { vec![] } else { vec![("If-Match", etag.as_str())] };
        let r = caldav::req(&c, "DELETE", &href, &h, "")?;
        if (200..300).contains(&r.status) || r.status == 404 || r.status == 412 { st(|s| s.gone.retain(|g| g.0 != href)); }
    }
    // 2. new and changed events
    let dirty: Vec<(Event, Meta)> = st(|s| s.events.iter().filter_map(|e| s.meta.get(&e.id).filter(|m| m.dirty).map(|m| (e.clone(), m.clone()))).collect());
    let mut first_err = None;
    for (e, m) in dirty {
        let Some(day) = parse_date(&e.date) else { continue };
        let x = ical::Extra { location: &e.location, notes: &e.notes, url: &e.url };
        let core = ical::core_lines(&e.title, day, parse_time(&e.time), parse_time(&e.end), (e.remind >= 0).then_some(e.remind), &x);
        let (body, hdr) = if m.raw.is_empty() {
            (ical::new_event(e.id.trim_start_matches("ap|"), &core), ("If-None-Match", "*".to_string()))
        } else { (ical::patch(&m.raw, &core), ("If-Match", m.etag.clone())) };
        let mut h = vec![("Content-Type", "text/calendar; charset=utf-8")];
        if !hdr.1.is_empty() { h.push((hdr.0, hdr.1.as_str())); }
        let r = caldav::req(&c, "PUT", &m.href, &h, &body)?;
        if (200..300).contains(&r.status) || r.status == 412 {
            // 412: changed on the iPhone in between; the iPhone wins and comes back with the download
            st(|s| if let Some(x) = s.meta.get_mut(&e.id) { x.dirty = false; x.raw = body.clone(); x.etag = r.etag.clone(); });
        } else if r.status == 401 { return Err("Apple ID or app-specific password is wrong".into()); }
        else if first_err.is_none() { first_err = Some(format!("iCloud did not take \"{}\" ({})", e.title, r.status)); }
    }
    let _ = save_store();
    // 3. download: from two months back to a year ahead
    let (today, _) = now_local();
    let (from, to) = (today - 62, today + 400);
    let cals = ap(|a| a.cals.clone());
    for cal in cals.iter().filter(|c| c.show) {
        let list = caldav::events(&c, &cal.href, &ics_utc(from, 0), &ics_utc(to, 0))?;
        let mut evs: Vec<Event> = vec![];
        let mut metas: Vec<(String, Meta)> = vec![];
        for (href, etag, data) in list {
            let items = ical::parse(&data);
            let moved: Vec<(String, i64)> = items.iter().filter_map(|i| i.recurrence.map(|r| (i.uid.clone(), r.day))).collect();
            for it in &items {
                if it.cancelled { continue; }
                let Some(start) = it.start else { continue };
                let base = Event { title: if it.summary.is_empty() { "(no title)".into() } else { it.summary.clone() }, color: "silver".into(), remind: it.alarm.unwrap_or(-1), cal: cal.href.clone(), location: it.location.clone(), notes: it.notes.clone(), url: it.url.clone(), ..Default::default() };
                let end_min = match (start.min, it.end, it.dur) {
                    (Some(s), Some(e), _) if e.day == start.day => e.min.filter(|m| *m > s),
                    (Some(s), None, Some(d)) if s as i64 + d < 1440 && d > 0 => Some((s as i64 + d) as i32),
                    _ => None,
                };
                // all-day events over several days show on every day
                let span = match (start.min, it.end) { (None, Some(e)) => (e.day - start.day).clamp(1, 31), _ => 1 };
                let repeating = !it.rrule.is_empty() || it.recurrence.is_some();
                let days: Vec<i64> = if !it.rrule.is_empty() {
                    ical::expand(start.day, &it.rrule, from - span, to).into_iter()
                        .filter(|d| !it.exdates.contains(d) && !moved.iter().any(|(u, m)| *u == it.uid && m == d)).collect()
                } else { vec![start.day] };
                for d in days {
                    for k in 0..span {
                        let day = d + k;
                        if day < from || day > to { continue; }
                        let mut e = base.clone();
                        e.date = date_str(day);
                        if k == 0 { if let Some(m) = start.min { e.time = time_str(m); e.end = end_min.map(time_str).unwrap_or_default(); } }
                        if repeating || span > 1 {
                            e.recur = true;
                            e.id = format!("ap|{}|{}", it.uid, day);
                        } else {
                            e.id = format!("ap|{}", it.uid);
                            metas.push((e.id.clone(), Meta { href: href.clone(), etag: etag.clone(), raw: data.clone(), dirty: false }));
                        }
                        evs.push(e);
                    }
                }
            }
        }
        st(|s| {
            let keep: Vec<String> = s.events.iter().filter(|e| e.cal == cal.href && s.meta.get(&e.id).map(|m| m.dirty).unwrap_or(false)).map(|e| e.id.clone()).collect();
            let gone: Vec<String> = s.events.iter().filter(|e| e.cal == cal.href && !keep.contains(&e.id)).map(|e| e.id.clone()).collect();
            for g in &gone { s.meta.remove(g); }
            s.events.retain(|e| e.cal != cal.href || keep.contains(&e.id));
            for e in evs { if !keep.contains(&e.id) && !s.events.iter().any(|x| x.id == e.id) { s.events.push(e); } }
            for (id, m) in metas { if !keep.contains(&id) { s.meta.insert(id, m); } }
        });
    }
    // calendars that are hidden or no longer exist
    st(|s| { let shown: Vec<&Cal> = cals.iter().filter(|c| c.show).collect(); s.events.retain(|e| e.cal.is_empty() || shown.iter().any(|c| c.href == e.cal)); });
    ap(|a| a.last = now_ms());
    let _ = save_apple();
    save_store()?;
    match first_err { Some(e) => Err(e), None => Ok(()) }
}

pub fn start(app: &AppHandle) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
    remind::start(app);
    // every 5 minutes, plus right after start
    thread::spawn(|| loop {
        thread::sleep(Duration::from_secs(8));
        if creds().is_some() { sync(); }
        thread::sleep(Duration::from_secs(292));
    });
}

/// for the reminder loop: everything that can remind
pub(crate) fn snapshot() -> (Settings, Vec<Event>, Vec<Todo>, Vec<String>) { st(|s| (s.settings.clone(), s.events.clone(), s.todos.clone(), s.fired.clone())) }
pub(crate) fn todo_done(id: &str) {
    st(|s| if let Some(t) = s.todos.iter_mut().find(|t| t.id == id) { t.done = true; t.done_at = now_ms(); });
    let _ = save_store();
    emit();
}
pub(crate) fn mark_fired(keys: Vec<String>) {
    st(|s| { s.fired.extend(keys); let n = s.fired.len(); if n > 400 { s.fired.drain(..n - 400); } });
    let _ = save_store();
}

#[cfg(test)]
mod tests {
    #[test]
    fn password_roundtrip() {
        let enc: String = super::protect("abcd-efgh-ijkl-mnop", true).unwrap().iter().map(|b| format!("{b:02x}")).collect();
        assert!(!enc.contains("abcd"));
        assert_eq!(String::from_utf8(super::protect(&enc, false).unwrap()).unwrap(), "abcd-efgh-ijkl-mnop");
        // winter: Berlin is UTC+1, summer UTC+2 (this PC's zone)
        let d = super::time::parse_date("2026-12-01").unwrap();
        let (_, m) = super::time::utc_to_local(d, 9 * 60);
        let (_, back) = super::time::local_to_utc(d, m);
        assert_eq!(back, 9 * 60);
        println!("09:00 UTC on 2026-12-01 is {} here", super::time::time_str(m));
    }
}
