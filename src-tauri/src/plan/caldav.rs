// CalDAV with iCloud, through Windows' own curl.exe. The password goes to curl through stdin,
// never on the command line.
use crate::NO_WINDOW;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

pub struct Creds { pub user: String, pub pass: String }
pub struct Resp { pub status: u16, pub etag: String, pub body: String }

pub const ROOT: &str = "https://caldav.icloud.com/";

fn curl_path() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("System32").join("curl.exe") }
fn q(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

pub fn req(c: &Creds, method: &str, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Resp, String> {
    if !url.starts_with("https://") || !(url_host(url).ends_with(".icloud.com") || url_host(url) == "icloud.com") { return Err("Unexpected calendar address".into()); }
    let mut cmd = Command::new(curl_path());
    cmd.creation_flags(NO_WINDOW).args(["-s", "-S", "--max-time", "40", "-i", "-K", "-", "-X", method, "-H", "Expect:", "--data-binary", body]);
    for (k, v) in headers { cmd.arg("-H").arg(format!("{k}: {v}")); }
    cmd.arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("curl could not start ({e})"))?;
    if let Some(mut i) = child.stdin.take() { let _ = writeln!(i, "user = \"{}:{}\"", q(&c.user), q(&c.pass)); }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if e.contains("resolve") || e.contains("connect") { "No internet connection".into() } else { format!("Network error ({})", e.chars().take(120).collect::<String>()) });
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    // skip "HTTP/1.1 100 Continue" blocks, then headers / body
    let mut rest = text.as_str();
    loop {
        let Some(i) = rest.find("\r\n\r\n") else { return Err("Bad answer from iCloud".into()) };
        let head = &rest[..i];
        let body = &rest[i + 4..];
        let status: u16 = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        if status == 100 { rest = body; continue; }
        let etag = head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("etag")).map(|(_, v)| v.trim().to_string())).unwrap_or_default();
        return Ok(Resp { status, etag, body: body.to_string() });
    }
}

pub fn url_host(url: &str) -> &str { url.trim_start_matches("https://").split(['/', ':']).next().unwrap_or("") }
/// "/123/calendars/x/" on the server of `base` -> full address
pub fn join(base: &str, href: &str) -> String {
    if href.starts_with("https://") { return href.to_string(); }
    let rest = base.trim_start_matches("https://");
    let origin = rest.split('/').next().unwrap_or("");
    format!("https://{origin}{}{}", if href.starts_with('/') { "" } else { "/" }, href)
}

/* ---------- a tiny XML reader (names without namespace prefix) ---------- */
#[derive(Debug, Default)]
pub struct Node { pub name: String, pub attrs: String, pub text: String, pub kids: Vec<Node> }
impl Node {
    pub fn find(&self, name: &str) -> Option<&Node> {
        if self.name == name { return Some(self); }
        self.kids.iter().find_map(|k| k.find(name))
    }
    pub fn all<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        if self.name == name { out.push(self); return; }
        for k in &self.kids { k.all(name, out); }
    }
    pub fn text_of(&self, name: &str) -> String { self.find(name).map(|n| n.text.trim().to_string()).unwrap_or_default() }
}
fn decode(s: &str) -> String {
    let mut o = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(&rest[..i]);
        let Some(j) = rest[i..].find(';') else { o.push_str(&rest[i..]); return o };
        let ent = &rest[i + 1..i + j];
        match ent {
            "lt" => o.push('<'), "gt" => o.push('>'), "amp" => o.push('&'), "quot" => o.push('"'), "apos" => o.push('\''),
            e if e.starts_with("#x") => if let Some(c) = u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32) { o.push(c) },
            e if e.starts_with('#') => if let Some(c) = e[1..].parse().ok().and_then(char::from_u32) { o.push(c) },
            _ => { o.push('&'); o.push_str(ent); o.push(';'); }
        }
        rest = &rest[i + j + 1..];
    }
    o.push_str(rest);
    o
}
pub fn xml(s: &str) -> Node {
    let mut stack = vec![Node::default()];
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        let text = &rest[..i];
        if !text.trim().is_empty() { if let Some(top) = stack.last_mut() { top.text.push_str(&decode(text)); } }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let j = r.find("]]>").unwrap_or(r.len());
            if let Some(top) = stack.last_mut() { top.text.push_str(&r[..j]); }
            rest = r.get(j + 3..).unwrap_or("");
            continue;
        }
        let Some(j) = rest.find('>') else { break };
        let tag = &rest[1..j];
        rest = &rest[j + 1..];
        if tag.starts_with('?') || tag.starts_with('!') { continue; }
        if tag.starts_with('/') {
            if stack.len() > 1 { let n = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(n); }
            continue;
        }
        let self_close = tag.ends_with('/');
        let t = tag.trim_end_matches('/');
        let (raw, attrs) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        let name = raw.rsplit(':').next().unwrap_or(raw).to_string();
        let n = Node { name, attrs: attrs.to_string(), ..Default::default() };
        if self_close { stack.last_mut().unwrap().kids.push(n); } else { stack.push(n); }
    }
    while stack.len() > 1 { let n = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(n); }
    stack.pop().unwrap()
}

pub fn propfind(c: &Creds, url: &str, depth: &str, props: &str) -> Result<Resp, String> {
    let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:a=\"http://apple.com/ns/ical/\"><d:prop>{props}</d:prop></d:propfind>");
    req(c, "PROPFIND", url, &[("Depth", depth), ("Content-Type", "application/xml; charset=utf-8")], &body)
}

pub struct Cal { pub href: String, pub name: String, pub color: String, pub write: bool }

/// Apple ID + app password -> address of the calendars and the list of calendars
pub fn discover(c: &Creds) -> Result<(String, Vec<Cal>), String> {
    let r = propfind(c, ROOT, "0", "<d:current-user-principal/>")?;
    if r.status == 401 || r.status == 403 { return Err("Apple ID or app-specific password is wrong".into()); }
    if r.status != 207 { return Err(format!("iCloud answered {}", r.status)); }
    let p = xml(&r.body).find("current-user-principal").map(|n| n.text_of("href")).unwrap_or_default();
    if p.is_empty() { return Err("iCloud did not name your calendars".into()); }
    let principal = join(ROOT, &p);
    let r = propfind(c, &principal, "0", "<c:calendar-home-set/>")?;
    let home = xml(&r.body).find("calendar-home-set").map(|n| n.text_of("href")).unwrap_or_default();
    if home.is_empty() { return Err("iCloud did not name your calendars".into()); }
    let home = join(&principal, &home);
    Ok((home.clone(), calendars(c, &home)?))
}

pub fn calendars(c: &Creds, home: &str) -> Result<Vec<Cal>, String> {
    let r = propfind(c, home, "1", "<d:displayname/><d:resourcetype/><a:calendar-color/><c:supported-calendar-component-set/><d:current-user-privilege-set/>")?;
    if r.status == 401 { return Err("Apple ID or app-specific password is wrong".into()); }
    if r.status != 207 { return Err(format!("iCloud answered {}", r.status)); }
    let root = xml(&r.body);
    let mut rs = vec![];
    root.all("response", &mut rs);
    let mut out = vec![];
    for r in rs {
        let Some(rt) = r.find("resourcetype") else { continue };
        if rt.find("calendar").is_none() { continue; }
        // only calendars with events (not reminders lists)
        if let Some(set) = r.find("supported-calendar-component-set") {
            let mut comps = vec![];
            set.all("comp", &mut comps);
            if !comps.is_empty() && !comps.iter().any(|c| c.attrs.contains("VEVENT")) { continue; }
        }
        let href = join(home, &r.text_of("href"));
        let name = r.text_of("displayname");
        let mut color = r.text_of("calendar-color");
        if color.len() == 9 { color.truncate(7); }
        let write = r.find("current-user-privilege-set").map(|p| p.find("write").is_some() || p.find("write-content").is_some() || p.find("all").is_some()).unwrap_or(true);
        out.push(Cal { href, name: if name.is_empty() { "Calendar".into() } else { name }, color, write });
    }
    Ok(out)
}

/// every event of one calendar between two days (as UTC stamps "20261101T000000Z")
pub fn events(c: &Creds, cal: &str, from: &str, to: &str) -> Result<Vec<(String, String, String)>, String> {
    let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><c:calendar-query xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name=\"VCALENDAR\"><c:comp-filter name=\"VEVENT\"><c:time-range start=\"{from}\" end=\"{to}\"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>");
    let r = req(c, "REPORT", cal, &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], &body)?;
    if r.status == 401 { return Err("Apple ID or app-specific password is wrong".into()); }
    if r.status != 207 { return Err(format!("iCloud answered {}", r.status)); }
    let root = xml(&r.body);
    let mut rs = vec![];
    root.all("response", &mut rs);
    Ok(rs.into_iter().filter_map(|r| {
        let data = r.text_of("calendar-data");
        (!data.is_empty()).then(|| (join(cal, &r.text_of("href")), r.text_of("getetag"), data))
    }).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_multistatus() {
        let x = r#"<?xml version="1.0"?><multistatus xmlns="DAV:"><response><href>/1/calendars/home/</href><propstat><prop><displayname>Privat &amp; Co</displayname><resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype><calendar-data xmlns="urn:ietf:params:xml:ns:caldav"><![CDATA[BEGIN:VCALENDAR]]></calendar-data></prop></propstat></response></multistatus>"#;
        let n = super::xml(x);
        assert_eq!(n.text_of("displayname"), "Privat & Co");
        assert!(n.find("resourcetype").unwrap().find("calendar").is_some());
        assert_eq!(n.text_of("calendar-data"), "BEGIN:VCALENDAR");
        assert_eq!(super::join("https://p63-caldav.icloud.com:443/1/calendars/", "/1/calendars/home/"), "https://p63-caldav.icloud.com:443/1/calendars/home/");
    }
}
