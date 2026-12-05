// Top bar (YASB 2) and tiling (GlazeWM): install them with winget, put a theme from the YASB
// community on the bar, change a few GlazeWM settings. Files the user made themself are never replaced without
// their OK, and always backed up first.
use crate::clips::data;
use crate::{home, run, NO_WINDOW};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

const MARK: &str = "# Made by PC Dashboard";
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Saved { theme: String }

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Glaze { inner: u16, outer: u16, border: bool, color: String }
impl Default for Glaze { fn default() -> Self { Glaze { inner: 12, outer: 12, border: true, color: "#8ab4ff".into() } } }

fn saved_path() -> PathBuf { data().join("bar.json") }
fn load() -> Saved { fs::read_to_string(saved_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn store(s: &Saved) -> Result<(), String> {
    let _ = fs::create_dir_all(data());
    fs::write(saved_path(), serde_json::to_string_pretty(s).unwrap_or_default()).map_err(|e| format!("Could not save: {e}"))
}

fn yasb_dir() -> PathBuf { home().join(r".config\yasb") }
fn glaze_cfg() -> PathBuf { home().join(r".glzr\glazewm\config.yaml") }

fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

// ---------------------------------------------------------------- finding the apps

/// the program's exe, from Windows' list of installed programs (or the usual folders)
fn find(name: &str, exe: &str, usual: &[PathBuf]) -> Option<PathBuf> {
    let roots = [(HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall")];
    for (hive, path) in roots {
        let Ok(k) = RegKey::predef(hive).open_subkey(path) else { continue };
        for sub in k.enum_keys().flatten() {
            let Ok(s) = k.open_subkey(&sub) else { continue };
            let dn: String = s.get_value("DisplayName").unwrap_or_default();
            if !dn.to_lowercase().contains(name) { continue; }
            let loc: String = s.get_value("InstallLocation").unwrap_or_default();
            let icon: String = s.get_value("DisplayIcon").unwrap_or_default();
            let icon = icon.trim_matches('"').split(',').next().unwrap_or("").to_string();
            for p in [PathBuf::from(loc.trim_matches('"')).join(exe), PathBuf::from(icon)] {
                if p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(exe)) && p.is_file() { return Some(p); }
            }
        }
    }
    usual.iter().find(|p| p.is_file()).cloned()
}
fn yasb_exe() -> Option<PathBuf> {
    let pf = crate::env_path("ProgramFiles");
    find("yasb", "yasb.exe", &[pf.join(r"YASB\yasb.exe"), crate::local().join(r"Programs\YASB\yasb.exe")])
}
fn glaze_exe() -> Option<PathBuf> {
    let pf = crate::env_path("ProgramFiles");
    find("glazewm", "glazewm.exe", &[pf.join(r"glzr.io\GlazeWM\glazewm.exe"), pf.join(r"glzr.io\glazewm.exe")])
}
fn running() -> (bool, bool) {
    let list = run("tasklist", &["/FO", "CSV", "/NH"]).unwrap_or_default().to_lowercase();
    (list.contains("\"yasb.exe\""), list.contains("\"glazewm.exe\""))
}

#[derive(Serialize)]
pub struct App { installed: bool, running: bool }
#[derive(Serialize)]
pub struct Status {
    yasb: App, glaze: App,
    yasb_cfg: &'static str,  // "none", "ours", "theirs"
    glaze_cfg: bool,
    saved: Saved,
    glaze_now: Option<Glaze>,
}

fn yasb_cfg_kind() -> &'static str {
    match fs::read_to_string(yasb_dir().join("config.yaml")) {
        Err(_) => "none",
        Ok(t) if t.starts_with(MARK) => "ours",
        Ok(_) => "theirs",
    }
}

#[tauri::command]
pub async fn bar_status() -> Status {
    crate::blocking(|| {
        let (yr, gr) = running();
        let glaze_now = fs::read_to_string(glaze_cfg()).ok().map(|t| glaze_read(&t));
        Status {
            yasb: App { installed: yasb_exe().is_some(), running: yr },
            glaze: App { installed: glaze_exe().is_some(), running: gr },
            yasb_cfg: yasb_cfg_kind(), glaze_cfg: glaze_now.is_some(), saved: load(), glaze_now,
        }
    }).await
}

/// runs a program with admin rights; Windows shows its permission prompt
fn elevated(exe: &str, args: &[&str], wait: bool) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let file = HSTRING::from(exe);
    let params = HSTRING::from(args.join(" "));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(params.as_ptr()), nShow: 0, ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|_| "Windows didn't allow it".to_string())?;
        let mut code = 0u32;
        if !info.hProcess.is_invalid() {
            if wait {
                WaitForSingleObject(info.hProcess, INFINITE);
                let _ = windows::Win32::System::Threading::GetExitCodeProcess(info.hProcess, &mut code);
            }
            let _ = CloseHandle(info.hProcess);
        }
        // 3010 = done, needs a restart
        if code != 0 && code != 3010 { return Err(format!("Failed with exit code {code}")); }
    }
    Ok(())
}
const NEEDS_ADMIN: &str = "(os error 740)";

/// starts a program; if it needs admin rights (GlazeWM after its installer started it as admin), asks Windows
fn launch(exe: &Path, args: &[&str]) -> Result<(), String> {
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    match Command::new(exe).args(args).current_dir(dir).creation_flags(NO_WINDOW).spawn() {
        Ok(_) => Ok(()),
        Err(e) if e.raw_os_error() == Some(740) => elevated(&exe.to_string_lossy(), args, false),
        Err(e) => Err(e.to_string()),
    }
}
/// like `run`, with the same admin fallback (waits, but there is no output then)
fn run_any(exe: &str, args: &[&str]) -> Result<String, String> {
    match run(exe, args) {
        Err(e) if e.contains(NEEDS_ADMIN) => elevated(exe, args, true).map(|_| String::new()),
        r => r,
    }
}

fn winget_id(app: &str) -> Result<&'static str, String> {
    match app { "yasb" => Ok("AmN.yasb"), "glaze" => Ok("glzr-io.glazewm"), _ => Err("Unknown app".into()) }
}
fn installed(app: &str) -> bool { if app == "yasb" { yasb_exe().is_some() } else { glaze_exe().is_some() } }
fn winget_error(e: String, fallback: &str) -> String {
    if e.is_empty() || e.contains("(os error 2)") { return "winget is missing. Install the App Installer from the Microsoft Store.".into(); }
    e.lines().map(str::trim).filter(|l| l.len() > 3 && !l.contains('█') && !l.contains('▒')).last().unwrap_or(fallback).to_string()
}

/// installs YASB or GlazeWM from the official winget source
#[tauri::command]
pub async fn bar_install(app: String) -> Result<(), String> {
    let id = winget_id(&app)?;
    crate::blocking(move || {
        let r = run_any("winget", &["install", "--id", id, "-e", "--silent", "--disable-interactivity",
            "--accept-package-agreements", "--accept-source-agreements"]);
        match r {
            _ if installed(&app) => Ok(()),
            Ok(_) => Err("Installed, but Windows needs a moment. Press Refresh.".into()),
            Err(e) => Err(winget_error(e, "Install failed")),
        }
    }).await
}

/// stops the app and removes it with winget. Its settings files stay where they are.
#[tauri::command]
pub async fn bar_uninstall(app: String, folders: bool) -> Result<(), String> {
    let id = winget_id(&app)?;
    crate::blocking(move || {
        let _ = stop(&app);
        std::thread::sleep(std::time::Duration::from_millis(800));
        // GlazeWM's installer also puts Zebar on the PC under the same winget id, so winget can't
        // tell them apart. Windows' own list knows exactly which entry is which.
        let r = match msi_code(&app) {
            Some(code) => {
                let _ = run("taskkill", &["/IM", if app == "yasb" { "yasb.exe" } else { "glazewm-watcher.exe" }, "/F"]);
                elevated("msiexec.exe", &["/x", &code, "/qn", "/norestart"], true).map(|_| String::new())
            }
            None => run_any("winget", &["uninstall", "--id", id, "-e", "--silent", "--disable-interactivity", "--accept-source-agreements"]),
        };
        std::thread::sleep(std::time::Duration::from_millis(500));
        match r {
            _ if !installed(&app) => {
                // settings only if asked, and only to the Recycle Bin. Zebar's folder next to GlazeWM's stays.
                let dir = if app == "yasb" { yasb_dir() } else { home().join(r".glzr\glazewm") };
                if folders && dir.exists() { crate::recycle(&dir).map_err(|e| format!("Removed, but the settings folder stayed: {e}"))?; }
                Ok(())
            }
            Ok(_) => Err("Removed, but Windows needs a moment. Press Refresh.".into()),
            Err(e) => Err(winget_error(e, "Uninstall failed")),
        }
    }).await
}

/// the Windows Installer code of exactly this app (YASB, or GlazeWM but never Zebar)
fn msi_code(app: &str) -> Option<String> {
    let roots = [(HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall")];
    for (hive, path) in roots {
        let Ok(k) = RegKey::predef(hive).open_subkey(path) else { continue };
        for sub in k.enum_keys().flatten() {
            let Ok(s) = k.open_subkey(&sub) else { continue };
            let dn: String = s.get_value("DisplayName").unwrap_or_default();
            let dn = dn.trim().to_lowercase();
            let hit = if app == "yasb" { dn.starts_with("yasb") } else { dn == "glazewm" };
            let un: String = s.get_value("UninstallString").unwrap_or_default();
            if hit && un.to_lowercase().contains("msiexec") && sub.starts_with('{') && sub.ends_with('}') { return Some(sub); }
        }
    }
    None
}

fn stop(app: &str) -> Result<(), String> {
    let (yr, gr) = running();
    if app == "yasb" {
        if !yr { return Ok(()); }
        return run_any("taskkill", &["/IM", "yasb.exe", "/F"]).map(|_| ());
    }
    if !gr { return Ok(()); }
    let exe = glaze_exe().ok_or("Not installed yet")?;
    run_any(&exe.to_string_lossy(), &["command", "wm-exit"]).map(|_| ())
}

/// starts or stops YASB / GlazeWM
#[tauri::command]
pub async fn bar_run(app: String, on: bool) -> Result<(), String> {
    crate::blocking(move || {
        if !on { return stop(&app); }
        let exe = if app == "yasb" { yasb_exe() } else { glaze_exe() }.ok_or("Not installed yet")?;
        if app == "yasb" { launch(&exe, &[]) } else { launch(&exe, &["start"]) }
    }).await
}

// ---------------------------------------------------------------- YASB themes from the community

fn hex(c: &str, or: &str) -> String {
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
    if ok { c.to_lowercase() } else { or.to_string() }
}

const THEMES: &str = "https://raw.githubusercontent.com/amnweb/yasb-themes/main/themes.json";
const RAW: &str = "https://raw.githubusercontent.com/amnweb/yasb-themes/main/";

#[derive(Serialize, Clone)]
pub struct Theme { id: String, name: String, author: String, image: String, about: String, glaze: bool, #[serde(skip)] config: String, #[serde(skip)] style: String }

fn download(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let out = crate::update::curl().args(["--max-time", "30", url]).output().map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.len() > max { return Err("The themes could not be loaded. Check your internet.".into()); }
    Ok(out.stdout)
}

/// the community list, newest first. Themes for Komorebi (another tiling tool) are left out:
/// their workspace buttons would stay empty next to GlazeWM.
fn themes() -> Result<Vec<Theme>, String> {
    static CACHE: std::sync::Mutex<Option<Vec<Theme>>> = std::sync::Mutex::new(None);
    if let Some(t) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).clone() { return Ok(t); }
    let list: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&download(THEMES, 4 << 20)?).map_err(|_| "The themes could not be loaded.".to_string())?;
    let mut out: Vec<(String, Theme)> = vec![];
    for v in list.values() {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let widgets = v["widgets"].as_array().map(|a| a.iter().filter_map(|w| w.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let ok_url = |u: &str| u.starts_with(RAW);
        if v["disabled"].as_bool() == Some(true) || widgets.contains("Komorebi") || !ok_url(&s("config")) || !ok_url(&s("style")) || !ok_url(&s("image")) { continue; }
        out.push((s("publish_date"), Theme { id: s("id"), name: s("name"), author: s("author"), image: s("image"), about: s("description"),
            glaze: widgets.contains("Glaze"), config: s("config"), style: s("style") }));
    }
    out.sort_by(|a, b| b.1.glaze.cmp(&a.1.glaze).then(b.0.cmp(&a.0)));
    let t: Vec<Theme> = out.into_iter().map(|x| x.1).collect();
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    Ok(t)
}

#[tauri::command]
pub async fn bar_themes() -> Result<Vec<Theme>, String> { crate::blocking(themes).await }

/// is a font family installed (for this user or for everyone)?
fn has_font(name: &str) -> bool {
    let name = name.to_lowercase();
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|h| {
        RegKey::predef(h).open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")
            .map(|k| k.enum_values().flatten().any(|(n, _)| n.to_lowercase().starts_with(&name))).unwrap_or(false)
    })
}

#[derive(Serialize)]
pub struct Used { backup: String, font: bool }

/// puts a community theme on the bar. `ok` = the user agreed to replace settings they made themself.
#[tauri::command]
pub async fn bar_use(id: String, ok: bool) -> Result<Used, String> {
    crate::blocking(move || {
        let t = themes()?.into_iter().find(|t| t.id == id).ok_or("This theme is gone")?;
        let dir = yasb_dir();
        if yasb_cfg_kind() == "theirs" && !ok { return Err("ASK".into()); }
        let config = String::from_utf8(download(&t.config, 1 << 20)?).map_err(|_| "This theme is broken")?;
        let style = String::from_utf8(download(&t.style, 1 << 20)?).map_err(|_| "This theme is broken")?;
        if !config.contains("bars:") { return Err("This theme is broken".into()); }
        let mut backup = String::new();
        if yasb_cfg_kind() == "theirs" || (yasb_cfg_kind() == "none" && dir.join("styles.css").exists()) {
            let to = dir.join(format!("backup-{}", stamp()));
            fs::create_dir_all(&to).map_err(|e| format!("Could not make the backup: {e}"))?;
            for f in ["config.yaml", "styles.css"] {
                if dir.join(f).exists() { fs::copy(dir.join(f), to.join(f)).map_err(|e| format!("Could not make the backup: {e}"))?; }
            }
            backup = to.to_string_lossy().to_string();
        }
        // most themes draw their icons with this font; without it they show empty boxes
        let mut font = false;
        if (style.contains("JetBrainsMono") || config.contains("JetBrainsMono")) && !has_font("JetBrainsMono NF") {
            let _ = run_any("winget", &["install", "--id", "DEVCOM.JetBrainsMonoNerdFont", "-e", "--silent", "--disable-interactivity",
                "--accept-package-agreements", "--accept-source-agreements"]);
            font = true;
        }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let head = format!("{MARK}: \"{}\" by {}. Pick another one in PC Dashboard > Customize.\n", t.name.replace('"', ""), t.author);
        fs::write(dir.join("styles.css"), style).map_err(|e| format!("Could not write the theme: {e}"))?;
        fs::write(dir.join("config.yaml"), head + &config).map_err(|e| format!("Could not write the theme: {e}"))?;
        store(&Saved { theme: t.id.clone() })?;
        // GlazeWM's gap follows the new bar's height (only once the user allowed GlazeWM changes)
        if glaze_backed_up() {
            if let Ok(g) = fs::read_to_string(glaze_cfg()) { let _ = glaze_save(&glaze_read(&g), true); }
        }
        // YASB watches its files only if the theme says so; a restart always works
        if running().0 {
            let _ = run("taskkill", &["/IM", "yasb.exe", "/F"]);
            std::thread::sleep(std::time::Duration::from_millis(600));
            if let Some(exe) = yasb_exe() { let _ = launch(&exe, &[]); }
        }
        Ok(Used { backup, font })
    }).await
}

// ---------------------------------------------------------------- GlazeWM settings

/// where a key's value starts and ends in its line, e.g. `  inner_gap: '20px' # note`
fn value_span(line: &str) -> Option<(usize, usize)> {
    let colon = line.find(':')?;
    let rest = &line[colon + 1..];
    let lead = rest.len() - rest.trim_start().len();
    let start = colon + 1 + lead;
    let v = &line[start..];
    let len = match v.chars().next() {
        Some(q @ ('\'' | '"')) => v[1..].find(q).map(|i| i + 2).unwrap_or(v.len()),
        _ => v.find(" #").unwrap_or(v.len()),
    };
    Some((start, start + v[..len].trim_end().len()))
}

/// walks a YAML file key by key; calls `f` with the line number of `path` (a.b.c)
fn yaml_find(lines: &[&str], path: &[&str]) -> Option<usize> {
    let mut stack: Vec<(usize, String)> = vec![];
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.is_empty() || t.starts_with('#') { continue; }
        let ind = l.len() - t.len();
        while stack.last().is_some_and(|(d, _)| *d >= ind) { stack.pop(); }
        let Some(key) = t.split(':').next().filter(|k| t.contains(':') && !k.starts_with('-') && !k.contains(' ')) else { continue };
        stack.push((ind, key.trim_matches(['\'', '"']).to_string()));
        if stack.len() == path.len() && stack.iter().zip(path).all(|((_, k), p)| k == p) { return Some(i); }
    }
    None
}

pub fn yaml_get(text: &str, path: &[&str]) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let i = yaml_find(&lines, path)?;
    let (a, b) = value_span(lines[i])?;
    Some(lines[i][a..b].trim_matches(['\'', '"']).to_string())
}

/// changes one value and nothing else (comments, order and line endings stay)
pub fn yaml_set(text: &str, path: &[&str], value: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let i = yaml_find(&lines, path)?;
    let (a, b) = value_span(lines[i])?;
    let new = format!("{}{}{}", &lines[i][..a], value, &lines[i][b..]);
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    out[i] = new;
    let mut s = out.join(nl);
    if text.ends_with('\n') { s.push_str(nl); }
    Some(s)
}

fn px(v: Option<String>, or: u16) -> u16 { v.and_then(|s| s.trim_end_matches("px").trim().parse().ok()).unwrap_or(or) }

pub fn glaze_read(t: &str) -> Glaze {
    let d = Glaze::default();
    Glaze {
        inner: px(yaml_get(t, &["gaps", "inner_gap"]), d.inner),
        outer: px(yaml_get(t, &["gaps", "outer_gap", "right"]), d.outer),
        border: yaml_get(t, &["window_effects", "focused_window", "border", "enabled"]).map(|v| v == "true").unwrap_or(d.border),
        color: yaml_get(t, &["window_effects", "focused_window", "border", "color"]).map(|c| hex(&c, &d.color)).unwrap_or(d.color),
    }
}

/// how much the GlazeWM gap at the top / bottom has to change so that windows sit exactly
/// "space between windows" away from the visible bar
fn bar_space() -> (i32, i32) {
    if yasb_exe().is_none() { return (0, 0); }
    fs::read_to_string(yasb_dir().join("config.yaml")).map(|t| bar_room(&t)).unwrap_or((0, 0))
}

/// From the first bar in a YASB config.
/// - Windows app bar (most themes): Windows keeps the whole bar plus its padding free, and GlazeWM
///   measures from there. The padding on the side towards the windows is empty space, so it comes off.
/// - Normal window: GlazeWM measures from the screen edge, so the padding and the bar itself go on top.
pub fn bar_room(t: &str) -> (i32, i32) {
    let lines: Vec<&str> = t.lines().collect();
    let Some(i) = yaml_find(&lines, &["bars"]) else { return (0, 0) };
    let Some(name) = lines[i + 1..].iter().map(|l| l.trim()).find(|l| !l.is_empty() && !l.starts_with('#'))
        .and_then(|l| l.split(':').next()).map(|k| k.trim().trim_matches(['\'', '"']).to_string()) else { return (0, 0) };
    let get = |p: &[&str]| { let mut v = vec!["bars", name.as_str()]; v.extend_from_slice(p); yaml_get(t, &v) };
    let n = |p: &[&str]| get(p).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0).clamp(0, 200);
    let bottom = get(&["alignment", "position"]).as_deref() == Some("bottom");
    // padding on the screen-edge side and on the windows side
    let (edge, inner) = if bottom { (n(&["padding", "bottom"]), n(&["padding", "top"])) } else { (n(&["padding", "top"]), n(&["padding", "bottom"])) };
    let room = if get(&["window_flags", "windows_app_bar"]).as_deref() == Some("true") { -inner } else { edge + n(&["dimensions", "height"]).max(20) };
    if bottom { (0, room) } else { (room, 0) }
}

pub fn glaze_write(t: &str, g: &Glaze, space: (i32, i32)) -> String {
    let mut t = t.to_string();
    let inner = format!("'{}px'", g.inner.min(60));
    let o = g.outer.min(80);
    let outer = format!("'{o}px'");
    let top = format!("'{}px'", o as i32 + space.0);
    let bottom = format!("'{}px'", o as i32 + space.1);
    let color = format!("'{}'", hex(&g.color, "#8ab4ff"));
    let sets: [(&[&str], &str); 7] = [
        (&["gaps", "inner_gap"], &inner),
        (&["gaps", "outer_gap", "top"], &top), (&["gaps", "outer_gap", "right"], &outer),
        (&["gaps", "outer_gap", "bottom"], &bottom), (&["gaps", "outer_gap", "left"], &outer),
        (&["window_effects", "focused_window", "border", "enabled"], if g.border { "true" } else { "false" }),
        (&["window_effects", "focused_window", "border", "color"], &color),
    ];
    for (p, v) in sets { if let Some(n) = yaml_set(&t, p, v) { t = n; } }
    t
}

/// changes gaps and the border of the focused window in GlazeWM's own config.
/// The first time it asks (`ok`) and keeps a copy of the file next to it.
#[tauri::command]
pub async fn glaze_apply(glaze: Glaze, ok: bool) -> Result<String, String> {
    crate::blocking(move || glaze_save(&glaze, ok)).await
}

fn glaze_backed_up() -> bool {
    let dir = glaze_cfg().parent().map(Path::to_path_buf).unwrap_or_default();
    fs::read_dir(&dir).map(|r| r.flatten().any(|e| e.file_name().to_string_lossy().starts_with("config.backup-"))).unwrap_or(false)
}

fn glaze_save(glaze: &Glaze, ok: bool) -> Result<String, String> {
    {
        let p = glaze_cfg();
        let text = fs::read_to_string(&p).map_err(|_| "GlazeWM has no settings file yet. Start GlazeWM once, then try again.".to_string())?;
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let has_backup = glaze_backed_up();
        let mut backup = String::new();
        if !has_backup {
            if !ok { return Err("ASK".into()); }
            let to = dir.join(format!("config.backup-{}.yaml", stamp()));
            fs::copy(&p, &to).map_err(|e| format!("Could not make the backup: {e}"))?;
            backup = to.to_string_lossy().to_string();
        }
        let new = glaze_write(&text, glaze, bar_space());
        if new != text { fs::write(&p, new).map_err(|e| format!("Could not save: {e}"))?; }
        if running().1 {
            if let Some(exe) = glaze_exe() { let _ = run_any(&exe.to_string_lossy(), &["command", "wm-reload-config"]); }
        }
        Ok(backup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: &str = "general:\r\n  startup_commands: []\r\n\r\ngaps:\r\n  # The gap between windows.\r\n  inner_gap: '20px'\r\n\r\n  outer_gap:\r\n    top: '0px'\r\n    right: '20px' # side\r\n    bottom: '20px'\r\n    left: '20px'\r\n\r\nwindow_effects:\r\n  focused_window:\r\n    border:\r\n      enabled: true\r\n      color: '#cba6f7' # Catppuccin Mocha: Mauve\r\n  other_windows:\r\n    border:\r\n      enabled: true\r\n      color: '#313244'\r\n";

    #[test]
    fn glaze_roundtrip() {
        let g = glaze_read(G);
        assert_eq!(g, Glaze { inner: 20, outer: 20, border: true, color: "#cba6f7".into() });
        let out = glaze_write(G, &Glaze { inner: 8, outer: 12, border: false, color: "#FF0000".into() }, (0, 0));
        assert!(out.contains("  inner_gap: '8px'\r\n"));
        assert!(out.contains("    top: '12px'\r\n"));
        assert!(out.contains("    right: '12px' # side\r\n"));
        assert!(out.contains("      color: '#ff0000' # Catppuccin Mocha: Mauve\r\n"));
        assert!(out.contains("      color: '#313244'\r\n"), "other windows untouched");
        assert!(out.contains("  # The gap between windows.\r\n"));
        assert_eq!(out.matches("enabled: false").count(), 1);
        assert_eq!(out.lines().count(), G.lines().count());
        assert!(out.ends_with("\r\n"));
        // a 32px bar at the top: windows start 12px below it, the other edges stay at 12
        let out = glaze_write(G, &Glaze { inner: 8, outer: 12, border: true, color: "#ff0000".into() }, (32, 0));
        assert!(out.contains("    top: '44px'\r\n") && out.contains("    bottom: '12px'\r\n"));
        assert_eq!(glaze_read(&out).outer, 12);
    }

    #[test]
    fn bar_height() {
        let c = "# hi\nbars:\n  status-bar:\n    alignment:\n      position: \"top\"\n    dimensions:\n      width: \"100%\"\n      height: 32\n    padding:\n      top: 4\n      bottom: 0\nwidgets:\n  x: 1\n";
        assert_eq!(bar_room(c), (36, 0));
        // at the bottom the screen-edge padding is the bottom one (0 here)
        assert_eq!(bar_room(&c.replace("\"top\"", "'bottom'")), (0, 32));
        assert_eq!(bar_room("nothing: 1\n"), (0, 0));
        // an app bar keeps its own space free; its empty padding towards the windows comes off
        let app = c.replace("    padding:", "    window_flags:\n      windows_app_bar: true\n    padding:").replace("bottom: 0", "bottom: 24");
        assert_eq!(bar_room(&app), (-24, 0));
        let out = glaze_write(G, &Glaze { inner: 12, outer: 12, border: true, color: "#ff0000".into() }, (-24, 0));
        assert!(out.contains("    top: '-12px'\r\n"));
    }
}
