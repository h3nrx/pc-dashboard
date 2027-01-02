// Checks every 15 s whether an event or a to-do wants to remind, and shows a small card at the bottom right.
use super::time::*;
use serde::Serialize;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Clone, Serialize)]
pub struct Active { key: String, title: String, when: String, kind: String, color: String }

static ACTIVE: Mutex<Vec<Active>> = Mutex::new(vec![]);
/// snoozed: (local day, minute, card)
static SNOOZED: Mutex<Vec<(i64, i32, Active)>> = Mutex::new(vec![]);
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
const W: f64 = 340.0;
const CARD: f64 = 112.0;

fn de() -> bool { crate::clips::german() }
fn when_text(day: i64, min: Option<i32>, now: (i64, i32)) -> String {
    let t = min.map(time_str);
    let days = day - now.0;
    let d = match days {
        0 => if de() { "Heute" } else { "Today" }.to_string(),
        1 => if de() { "Morgen" } else { "Tomorrow" }.to_string(),
        _ => { let (_, m, dd) = civil(day); format!("{dd:02}.{m:02}.") }
    };
    match t { Some(t) => format!("{d} · {t}"), None => if de() { format!("{d} · ganztägig") } else { format!("{d} · all day") } }
}

fn check(app: &AppHandle) {
    let (set, events, todos, fired) = super::snapshot();
    let now = now_local();
    let nowm = now.0 * 1440 + now.1 as i64;
    let mut new = vec![];
    let mut keys = vec![];
    if set.reminders {
        for e in &events {
            if e.remind < 0 { continue; }
            let Some(day) = parse_date(&e.date) else { continue };
            let start = parse_time(&e.time);
            let at = day * 1440 + start.unwrap_or(9 * 60) as i64 - e.remind as i64;
            // within 30 minutes after it was due (the PC may have been asleep)
            if nowm < at || nowm - at > 30 { continue; }
            let key = format!("e|{}|{}|{}|{}", e.id, e.date, e.time, e.remind);
            if fired.contains(&key) { continue; }
            keys.push(key.clone());
            new.push(Active { key, title: e.title.clone(), when: when_text(day, start, now), kind: "event".into(), color: e.color.clone() });
        }
        for t in &todos {
            if !t.remind || t.done { continue; }
            let Some(day) = parse_date(&t.due) else { continue };
            let start = parse_time(&t.time);
            let at = day * 1440 + start.unwrap_or(9 * 60) as i64;
            if nowm < at || nowm - at > 30 { continue; }
            let key = format!("t|{}|{}|{}", t.id, t.due, t.time);
            if fired.contains(&key) { continue; }
            keys.push(key.clone());
            new.push(Active { key, title: t.text.clone(), when: when_text(day, start, now), kind: "todo".into(), color: "silver".into() });
        }
    }
    {
        let mut s = SNOOZED.lock().unwrap_or_else(|e| e.into_inner());
        let (due, rest): (Vec<_>, Vec<_>) = s.drain(..).partition(|(d, m, _)| d * 1440 + *m as i64 <= nowm);
        *s = rest;
        new.extend(due.into_iter().map(|x| x.2));
    }
    if !keys.is_empty() { super::mark_fired(keys); }
    if new.is_empty() { return; }
    // Jarvis can ring the phone for it as well; the card comes either way
    if crate::jarvis_settings().get("call_plan").and_then(|v| v.as_bool()) == Some(true) {
        let what: Vec<String> = new.iter().map(|a| format!("{}, {}.", a.title.trim_end_matches('.'), a.when.replace(" · ", " "))).collect();
        let text = format!("{} {}", if de() { "Ich soll Sie erinnern:" } else { "A reminder:" }, what.join(" "));
        thread::spawn(move || { let _ = crate::parts::ring(&text); });
    }
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).extend(new);
    show(app, true);
}

fn show(app: &AppHandle, fresh: bool) {
    let n = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).len();
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let w = match a.get_webview_window("remind") {
            Some(w) => w,
            None if n > 0 => match WebviewWindowBuilder::new(&a, "remind", WebviewUrl::App("remind.html".into()))
                .title("Reminder").transparent(true).decorations(false).always_on_top(true).skip_taskbar(true)
                .resizable(false).focused(false).shadow(false).visible(false).inner_size(W, CARD).build() { Ok(w) => { crate::widgets::no_frame(&w); w } Err(_) => return },
            None => return,
        };
        if n == 0 { let _ = w.hide(); return; }
        let h = 12.0 + CARD * n.min(4) as f64;
        let _ = w.set_size(LogicalSize::new(W, h));
        if let Ok(Some(m)) = w.primary_monitor() {
            let sc = m.scale_factor();
            let wa = m.work_area();
            let x = (wa.position.x as f64 + wa.size.width as f64) / sc - W - 14.0;
            let y = (wa.position.y as f64 + wa.size.height as f64) / sc - h - 10.0;
            let _ = w.set_position(LogicalPosition::new(x, y));
        }
        let _ = w.show();
        let _ = a.emit_to("remind", "remind", fresh);
    });
}

#[derive(Serialize)]
pub struct List { de: bool, items: Vec<Active> }
#[tauri::command]
pub fn remind_list() -> List { List { de: de(), items: ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).clone() } }

/// snooze = minutes later (0 = done)
#[tauri::command]
pub fn remind_act(app: AppHandle, key: String, snooze: u32) {
    let card = {
        let mut a = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        let c = a.iter().find(|x| x.key == key).cloned();
        a.retain(|x| x.key != key);
        c
    };
    // "Done" on a to-do ticks it off
    if snooze == 0 { if let Some(id) = key.strip_prefix("t|").and_then(|r| r.split('|').next()) { super::todo_done(id); } }
    if let (Some(c), true) = (card, snooze > 0) {
        let (d, m) = now_local();
        let t = m + snooze.min(1440) as i32;
        SNOOZED.lock().unwrap_or_else(|e| e.into_inner()).push((d + (t / 1440) as i64, t % 1440, c));
    }
    show(&app, false);
}

pub fn start(app: &AppHandle) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
    let a = app.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(15));
        check(&a);
    });
}
