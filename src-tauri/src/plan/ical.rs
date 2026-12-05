// iCalendar (RFC 5545), only what calendars from an iPhone need: events, all-day events,
// repeats (RRULE / EXDATE / moved single dates), the first reminder (VALARM).
use super::time::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dt { pub day: i64, pub min: Option<i32> } // in local time; min = None for all-day

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub notes: String,
    pub url: String,
    pub start: Option<Dt>,
    pub end: Option<Dt>,
    pub dur: Option<i64>, // minutes
    pub rrule: String,
    pub exdates: Vec<i64>,
    pub recurrence: Option<Dt>,
    pub alarm: Option<i32>, // minutes before
    pub cancelled: bool,
}

/// joins folded lines
pub fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if (l.starts_with(' ') || l.starts_with('\t')) && !out.is_empty() { out.last_mut().unwrap().push_str(&l[1..]); }
        else if !l.is_empty() { out.push(l.to_string()); }
    }
    out
}
/// "DTSTART;TZID=Europe/Berlin:20261201T100000" -> ("DTSTART", "TZID=Europe/Berlin", "20261201T100000")
fn split(line: &str) -> (String, String, String) {
    let mut q = false;
    let mut colon = line.len();
    for (i, c) in line.char_indices() { if c == '"' { q = !q; } else if c == ':' && !q { colon = i; break; } }
    let head = &line[..colon];
    let value = line.get(colon + 1..).unwrap_or("").to_string();
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    (name.to_ascii_uppercase(), params.to_string(), value)
}
fn unescape(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' { match it.next() { Some('n') | Some('N') => o.push('\n'), Some(x) => o.push(x), None => {} } } else { o.push(c); }
    }
    o
}
pub fn escape(s: &str) -> String { s.replace('\r', "").replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n") }

pub fn parse_dt(params: &str, v: &str) -> Option<Dt> {
    let v = v.trim();
    if v.len() < 8 { return None; }
    let (y, m, d) = (v[..4].parse::<i64>().ok()?, v[4..6].parse::<u32>().ok()?, v[6..8].parse::<u32>().ok()?);
    if !(1..=12).contains(&m) || d == 0 || d > month_len(y, m) { return None; }
    let day = days_from_civil(y, m, d);
    if v.len() < 13 || params.to_ascii_uppercase().contains("VALUE=DATE") && !params.to_ascii_uppercase().contains("DATE-TIME") {
        return Some(Dt { day, min: None });
    }
    let (h, mi) = (v[9..11].parse::<i32>().ok()?, v[11..13].parse::<i32>().ok()?);
    let min = h * 60 + mi;
    // UTC is turned into local time; a named zone or none is taken as the local wall clock
    if v.ends_with('Z') { let (d2, m2) = utc_to_local(day, min); Some(Dt { day: d2, min: Some(m2) }) } else { Some(Dt { day, min: Some(min) }) }
}
/// "-PT15M", "P1D", "PT1H30M" -> signed minutes
pub fn duration(v: &str) -> Option<i64> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') { Some(r) => (true, r), None => (false, v.strip_prefix('+').unwrap_or(v)) };
    let v = v.strip_prefix('P')?;
    let (mut total, mut num, mut in_time) = (0i64, String::new(), false);
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (c, in_time) { ('W', _) => n * 7 * 1440, ('D', _) => n * 1440, ('H', true) => n * 60, ('M', true) => n, ('S', true) => n / 60, _ => return None };
            }
            _ => return None,
        }
    }
    Some(if neg { -total } else { total })
}

pub fn parse(text: &str) -> Vec<Item> {
    let mut items = vec![];
    let (mut cur, mut depth_alarm, mut in_ev) = (Item::default(), false, false);
    for l in unfold(text) {
        let (name, params, value) = split(&l);
        match (name.as_str(), value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => { cur = Item::default(); in_ev = true; continue; }
            ("END", "VEVENT") => { if in_ev && cur.start.is_some() { items.push(std::mem::take(&mut cur)); } in_ev = false; continue; }
            ("BEGIN", "VALARM") => { depth_alarm = true; continue; }
            ("END", "VALARM") => { depth_alarm = false; continue; }
            _ => {}
        }
        if !in_ev { continue; }
        if depth_alarm {
            if name == "TRIGGER" && cur.alarm.is_none() && !params.to_ascii_uppercase().contains("VALUE=DATE-TIME") && !params.to_ascii_uppercase().contains("RELATED=END") {
                if let Some(m) = duration(&value) { cur.alarm = Some((-m).max(0) as i32); }
            }
            continue;
        }
        match name.as_str() {
            "UID" => cur.uid = value,
            "SUMMARY" => cur.summary = unescape(&value).replace('\n', " "),
            "LOCATION" => cur.location = unescape(&value).replace('\n', ", "),
            "DESCRIPTION" => cur.notes = unescape(&value).replace("\r\n", "\n").trim_end().to_string(),
            "URL" => cur.url = value.trim().to_string(),
            "DTSTART" => cur.start = parse_dt(&params, &value),
            "DTEND" => cur.end = parse_dt(&params, &value),
            "DURATION" => cur.dur = duration(&value),
            "RRULE" => cur.rrule = value,
            "EXDATE" => for v in value.split(',') { if let Some(d) = parse_dt(&params, v) { cur.exdates.push(d.day); } },
            "RECURRENCE-ID" => cur.recurrence = parse_dt(&params, &value),
            "STATUS" => cur.cancelled = value.eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    items
}

/// the days on which a repeating event starts, inside [from, to]
pub fn expand(start: i64, rrule: &str, from: i64, to: i64) -> Vec<i64> {
    let mut freq = "";
    let (mut interval, mut count, mut until) = (1i64, u32::MAX, i64::MAX);
    let (mut byday, mut bymonthday): (Vec<(i32, u32)>, Vec<i32>) = (vec![], vec![]);
    for kv in rrule.split(';') {
        let Some((k, v)) = kv.split_once('=') else { continue };
        match k.to_ascii_uppercase().as_str() {
            "FREQ" => freq = match v.to_ascii_uppercase().as_str() { "DAILY" => "D", "WEEKLY" => "W", "MONTHLY" => "M", "YEARLY" => "Y", _ => "" },
            "INTERVAL" => interval = v.parse().unwrap_or(1).max(1),
            "COUNT" => count = v.parse().unwrap_or(u32::MAX),
            "UNTIL" => until = parse_dt("", v).map(|d| d.day).unwrap_or(i64::MAX),
            "BYDAY" => for d in v.split(',') {
                let d = d.trim();
                if d.len() < 2 { continue; }
                let (n, wd) = d.split_at(d.len() - 2);
                let wd = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|x| x.eq_ignore_ascii_case(wd));
                if let Some(wd) = wd { byday.push((n.parse().unwrap_or(0), wd as u32)); }
            },
            "BYMONTHDAY" => for d in v.split(',') { if let Ok(n) = d.trim().parse() { bymonthday.push(n); } },
            _ => {}
        }
    }
    let mut out = vec![];
    let mut seen = 0u32;
    let mut take = |d: i64, out: &mut Vec<i64>| -> bool {
        if d < start { return true; }
        if d > until || d > to || seen >= count { return false; }
        seen += 1;
        if d >= from { out.push(d); }
        true
    };
    let (sy, sm, sd) = civil(start);
    match freq {
        "D" => { let mut d = start; while take(d, &mut out) { d += interval; if out.len() > 2000 { break; } } }
        "W" => {
            let mut days: Vec<u32> = if byday.is_empty() { vec![weekday(start)] } else { byday.iter().map(|b| b.1).collect() };
            days.sort(); days.dedup();
            let mut monday = start - weekday(start) as i64;
            'w: loop {
                for wd in &days { if !take(monday + *wd as i64, &mut out) { break 'w; } }
                monday += 7 * interval;
                if out.len() > 2000 { break; }
            }
        }
        "M" | "Y" => {
            let (mut y, mut m) = (sy, sm);
            'm: for _ in 0..3000 {
                let len = month_len(y, m) as i32;
                let first = days_from_civil(y, m, 1);
                let mut list: Vec<i64> = vec![];
                if freq == "Y" { if sd as i32 <= len { list.push(first + sd as i64 - 1); } }
                else if !byday.is_empty() {
                    for (n, wd) in &byday {
                        let all: Vec<i64> = (0..len as i64).map(|i| first + i).filter(|d| weekday(*d) == *wd).collect();
                        match *n { 0 => list.extend(all), k if k > 0 => if let Some(d) = all.get(k as usize - 1) { list.push(*d); }, k => if let Some(d) = all.iter().rev().nth((-k) as usize - 1) { list.push(*d); } }
                    }
                } else {
                    let md = if bymonthday.is_empty() { vec![sd as i32] } else { bymonthday.clone() };
                    for n in md { let d = if n > 0 { n } else { len + n + 1 }; if d >= 1 && d <= len { list.push(first + d as i64 - 1); } }
                }
                list.sort(); list.dedup();
                for d in list { if !take(d, &mut out) { break 'm; } }
                if freq == "Y" { y += interval; } else { let k = (m as i64 - 1) + interval; y += k / 12; m = (k % 12) as u32 + 1; }
                if days_from_civil(y, m, 1) > to.min(until) { break; }
            }
        }
        _ => { take(start, &mut out); }
    }
    out
}

fn fold(line: &str) -> String {
    let mut out = String::new();
    let mut n = 0;
    for c in line.chars() {
        if n + c.len_utf8() > 74 { out.push_str("\r\n "); n = 1; }
        out.push(c);
        n += c.len_utf8();
    }
    out.push_str("\r\n");
    out
}

/// the lines that describe what the dashboard can change
pub struct Extra<'a> { pub location: &'a str, pub notes: &'a str, pub url: &'a str }
pub fn core_lines(title: &str, day: i64, start: Option<i32>, end: Option<i32>, alarm: Option<i32>, x: &Extra) -> Vec<String> {
    let (nd, nm) = super::time::now_utc();
    let mut v = vec![format!("DTSTAMP:{}", ics_utc(nd, nm)), format!("SUMMARY:{}", escape(title))];
    if !x.location.is_empty() { v.push(format!("LOCATION:{}", escape(x.location))); }
    if !x.notes.is_empty() { v.push(format!("DESCRIPTION:{}", escape(x.notes))); }
    if !x.url.is_empty() { v.push(format!("URL;VALUE=URI:{}", x.url)); }
    match start {
        Some(s) => {
            let e = end.filter(|e| *e > s).unwrap_or((s + 60).min(1439));
            let (d1, m1) = local_to_utc(day, s);
            let (d2, m2) = local_to_utc(day, e);
            v.push(format!("DTSTART:{}", ics_utc(d1, m1)));
            v.push(format!("DTEND:{}", ics_utc(d2, m2)));
        }
        None => {
            v.push(format!("DTSTART;VALUE=DATE:{}", ics_date(day)));
            v.push(format!("DTEND;VALUE=DATE:{}", ics_date(day + 1)));
        }
    }
    if let Some(a) = alarm {
        v.extend(["BEGIN:VALARM".into(), "ACTION:DISPLAY".into(), format!("DESCRIPTION:{}", escape(title)), format!("TRIGGER:-PT{a}M"), "END:VALARM".into()]);
    }
    v
}

pub fn new_event(uid: &str, core: &[String]) -> String {
    let mut s = String::new();
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//h3nrx//PC Dashboard//EN", "CALSCALE:GREGORIAN", "BEGIN:VEVENT"] { s.push_str(l); s.push_str("\r\n"); }
    s.push_str(&fold(&format!("UID:{uid}")));
    for l in core { s.push_str(&fold(l)); }
    s.push_str("END:VEVENT\r\nEND:VCALENDAR\r\n");
    s
}

/// changes an event from the iPhone, but keeps everything the dashboard doesn't show (guests, travel time …)
pub fn patch(raw: &str, core: &[String]) -> String {
    // the map pin from the iPhone only stays while the place text is the same
    let old_loc = parse(raw).first().map(|i| i.location.clone()).unwrap_or_default();
    let new_loc = parse(&new_event("x", core)).first().map(|i| i.location.clone()).unwrap_or_default();
    let keep_pin = old_loc == new_loc && !new_loc.is_empty();
    let mut out = String::new();
    let (mut in_ev, mut done, mut in_alarm) = (false, false, false);
    for l in unfold(raw) {
        let (name, _, value) = split(&l);
        let up = value.to_ascii_uppercase();
        if name == "BEGIN" && up == "VEVENT" { in_ev = !done; }
        if in_ev {
            if name == "BEGIN" && up == "VALARM" { in_alarm = true; continue; }
            if in_alarm { if name == "END" && up == "VALARM" { in_alarm = false; } continue; }
            if ["SUMMARY", "DTSTART", "DTEND", "DURATION", "DTSTAMP", "LOCATION", "DESCRIPTION", "URL", "X-ALT-DESC"].contains(&name.as_str()) { continue; }
            if name == "X-APPLE-STRUCTURED-LOCATION" && !keep_pin { continue; }
            if name == "SEQUENCE" { let n: i64 = value.trim().parse().unwrap_or(0); out.push_str(&fold(&format!("SEQUENCE:{}", n + 1))); continue; }
            if name == "END" && up == "VEVENT" { for c in core { out.push_str(&fold(c)); } in_ev = false; done = true; }
        }
        out.push_str(&fold(&l));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeats() {
        let s = days_from_civil(2026, 12, 1); // Tuesday
        let w = expand(s, "FREQ=WEEKLY;BYDAY=TU,TH;COUNT=4", s, s + 60);
        assert_eq!(w.iter().map(|d| date_str(*d)).collect::<Vec<_>>(), ["2026-12-01", "2026-12-03", "2026-12-08", "2026-12-10"]);
        let m = expand(days_from_civil(2026, 1, 31), "FREQ=MONTHLY", s, s + 120);
        assert_eq!(m.iter().map(|d| date_str(*d)).collect::<Vec<_>>(), ["2026-12-31", "2027-01-31", "2027-03-31"]);
        let l = expand(days_from_civil(2026, 11, 27), "FREQ=MONTHLY;BYDAY=-1FR", s, s + 40);
        assert_eq!(l.iter().map(|d| date_str(*d)).collect::<Vec<_>>(), ["2026-12-25"]);
        let y = expand(days_from_civil(2020, 5, 4), "FREQ=YEARLY;UNTIL=20280101", s, s + 3000);
        assert_eq!(y.iter().map(|d| date_str(*d)).collect::<Vec<_>>(), ["2027-05-04"]);
        assert_eq!(duration("-PT1H30M"), Some(-90));
        assert_eq!(duration("P1D"), Some(1440));
    }
    #[test]
    fn parse_and_patch() {
        let raw = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:abc\r\nSUMMARY:Zahn\\, Arzt\r\nLOCATION:Praxis\r\nDTSTART;VALUE=DATE:20261201\r\nDTEND;VALUE=DATE:20261202\r\nSEQUENCE:2\r\nBEGIN:VALARM\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let it = &parse(raw)[0];
        assert_eq!(it.summary, "Zahn, Arzt");
        assert_eq!(it.start, Some(Dt { day: days_from_civil(2026, 12, 1), min: None }));
        assert_eq!(it.alarm, Some(30));
        assert_eq!(it.location, "Praxis");
        let x = Extra { location: "Praxis", notes: "Themen:\n- Brüche, Prozent\n- Geometrie", url: "" };
        let p = patch(raw, &core_lines("Neu", days_from_civil(2026, 12, 2), None, None, None, &x));
        let it = &parse(&p)[0];
        assert_eq!((it.summary.as_str(), it.alarm, it.uid.as_str()), ("Neu", None, "abc"));
        assert_eq!(it.notes, "Themen:\n- Brüche, Prozent\n- Geometrie");
        assert!(p.contains("LOCATION:Praxis") && p.contains("SEQUENCE:3") && p.contains("20261202"));
        assert_eq!(p.matches("LOCATION:").count(), 1);
    }
}
