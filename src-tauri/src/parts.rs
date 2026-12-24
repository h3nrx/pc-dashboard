//! What Jarvis can run on this PC himself - brain, ears, voice - and the packages for his calls.
//! Every part is downloaded on its own, checked against a fixed checksum and can be stopped and continued.
use crate::update::{curl, system32, verify, NO_WINDOW};
use crate::{blocking, jarvis_dir, jarvis_kill, jarvis_spawn, jarvis_status_now, jarvis_unpack, JarvisStatus};
use serde::Serialize;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

struct File { to: &'static str, url: &'static str, sha: &'static str, size: u64 }
const fn f(to: &'static str, url: &'static str, sha: &'static str, size: u64) -> File { File { to, url, sha, size } }

const OLLAMA: File = f("ollama.zip", "https://github.com/ollama/ollama/releases/download/v0.40.25/ollama-windows-amd64.zip",
    "200af8fb0c11526e1f35fff6302edd18908e571da77d30a228eeed49a73b0ec1", 1_808_745_969);
const EARS: [File; 4] = [
    f("ears/config.json", "https://huggingface.co/Systran/faster-whisper-small/resolve/536b0662742c02347bc0e980a01041f333bce120/config.json", "b55496ac7940a7ae47d2c01eab40edfd8701feec1229d9cce3b40014383fb828", 2370),
    f("ears/vocabulary.txt", "https://huggingface.co/Systran/faster-whisper-small/resolve/536b0662742c02347bc0e980a01041f333bce120/vocabulary.txt", "34ce3fe1c5041027b3f8d42912270993f986dbc4bb34cf27f951e34a1e453913", 459_861),
    f("ears/tokenizer.json", "https://huggingface.co/Systran/faster-whisper-small/resolve/536b0662742c02347bc0e980a01041f333bce120/tokenizer.json", "fb7b63191e9bb045082c79fd742a3106a12c99513ab30df4a0d47fa6cb6fd0ab", 2_203_239),
    f("ears/model.bin", "https://huggingface.co/Systran/faster-whisper-small/resolve/536b0662742c02347bc0e980a01041f333bce120/model.bin", "3e305921506d8872816023e4c273e75d2419fb89b24da97b4fe7bce14170d671", 483_546_902),
];
const VOICE: [File; 4] = [
    f("voices/de_DE-thorsten-high.onnx.json", "https://huggingface.co/rhasspy/piper-voices/resolve/97f2183611472245675bc257b5849a85ad0e853e/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx.json", "6de734444e4c3f9e33b7ebe2746dbc19b71e85f613e79c65acf623200b99a76a", 4875),
    f("voices/en_GB-alan-medium.onnx.json", "https://huggingface.co/rhasspy/piper-voices/resolve/97f2183611472245675bc257b5849a85ad0e853e/en/en_GB/alan/medium/en_GB-alan-medium.onnx.json", "7031e69a78c5341023de991664157704abc5c2e1e8068cdf0e91c7338fcfe685", 6251),
    f("voices/en_GB-alan-medium.onnx", "https://huggingface.co/rhasspy/piper-voices/resolve/97f2183611472245675bc257b5849a85ad0e853e/en/en_GB/alan/medium/en_GB-alan-medium.onnx", "149984ff0aedb53d9d5a0051f5ce5d0532bca5237d7a8f16ec624d4d98904dd1", 63_221_984),
    f("voices/de_DE-thorsten-high.onnx", "https://huggingface.co/rhasspy/piper-voices/resolve/97f2183611472245675bc257b5849a85ad0e853e/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx", "9df1c43c61149ef9b39e618e2b861fbe41e1fcea9390b2dac62e8761573ea4f1", 113_895_201),
];

/// raise it when versions or checksums change: every part then counts as missing and is fetched again
const STAMP: &str = "1";
const STOPPED: &str = "Stopped";
static BUSY: Mutex<()> = Mutex::new(());
static STOP: AtomicBool = AtomicBool::new(false);

fn dir() -> PathBuf { jarvis_dir().join("local") }
fn env_exe(name: &str) -> PathBuf { jarvis_dir().join("env").join("Scripts").join(name) }
/// his own Python, once a part needed it; the one from the PC otherwise
pub fn pythonw() -> Option<PathBuf> { Some(env_exe("pythonw.exe")).filter(|p| p.exists()) }
pub fn have(part: &str) -> bool { fs::read_to_string(dir().join(format!("{part}.ok"))).is_ok_and(|s| s == STAMP) }

#[derive(Serialize, Clone)]
struct Progress<'a> { part: &'a str, step: &'a str, percent: u64 }

/// waits for a program, but ends it when the user presses stop
fn wait(child: &mut Child, mut tick: impl FnMut()) -> Result<bool, String> {
    loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { return Ok(s.success()); }
        if STOP.load(SeqCst) { let _ = child.kill(); let _ = child.wait(); return Err(STOPPED.into()); }
        tick();
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// one file; a broken download keeps what it has and goes on from there next time
fn get(file: &File, tell: &dyn Fn(u64)) -> Result<PathBuf, String> {
    let to = dir().join(file.to);
    if verify(&to, file.sha, file.size).is_ok() { tell(file.size); return Ok(to); }
    let part = to.with_extension(format!("{}.part", to.extension().and_then(|e| e.to_str()).unwrap_or("")));
    fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
    let have = || fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have() > file.size { let _ = fs::remove_file(&part); }
    if have() < file.size {
        // a line that has gone quiet for a minute is given up and picked up again
        let mut c = curl().args(["--retry", "5", "--retry-all-errors", "--speed-limit", "1000", "--speed-time", "60", "-C", "-", "-o"]).arg(&part).arg(file.url)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        if !wait(&mut c, || tell(have()))? { return Err("Download failed. Check your internet connection. It goes on from here when you try again.".into()); }
    }
    if let Err(e) = verify(&part, file.sha, file.size) { let _ = fs::remove_file(&part); return Err(e); }
    fs::rename(&part, &to).map_err(|e| e.to_string())?;
    tell(file.size);
    Ok(to)
}
fn get_all(files: &[File], tell: &dyn Fn(u64)) -> Result<(), String> {
    let all: u64 = files.iter().map(|f| f.size).sum();
    let mut before = 0;
    for file in files { get(file, &|n| tell((before + n) * 100 / all))?; before += file.size; }
    Ok(())
}

/// a Python the packages exist for
fn python() -> Result<Command, String> {
    for c in [&["python"][..], &["py", "-3"], &["py", "-3.14"], &["py", "-3.13"], &["py", "-3.12"]] {
        let cmd = || { let mut x = Command::new(c[0]); x.args(&c[1..]).creation_flags(NO_WINDOW).stdin(Stdio::null()); x };
        let Ok(o) = cmd().args(["-c", "import sys,struct;print(sys.version_info[0]*100+sys.version_info[1]+(0 if struct.calcsize('P')==8 else 9000))"]).output() else { continue };
        if String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().is_ok_and(|v| (312..=314).contains(&v)) { return Ok(cmd()); }
    }
    Err("This needs Python 3.12, 3.13 or 3.14 (64 bit).".into())
}

fn run(mut c: Command, fail: &str) -> Result<(), String> {
    let log = dir().join("setup.log");
    let out = fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut child = c.stdin(Stdio::null()).stdout(out).stderr(err).spawn().map_err(|e| format!("{fail} ({e})"))?;
    if wait(&mut child, || {})? { let _ = fs::remove_file(&log); return Ok(()); }
    let text = fs::read(&log).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let last: String = text.lines().rev().find(|l| l.contains("ERROR") || l.contains("Error")).unwrap_or("").trim().chars().take(160).collect();
    Err(if last.is_empty() { fail.to_string() } else { format!("{fail} {last}") })
}

/// Jarvis' own Python environment, so nothing else installed on this PC can get in the way
fn packages(part: &str) -> Result<(), String> {
    let works = env_exe("python.exe").exists() && Command::new(env_exe("python.exe")).args(["-c", "import pip"]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    if !works {
        jarvis_kill();
        let mut c = python()?;
        c.args(["-m", "venv", "--clear"]).arg(jarvis_dir().join("env"));
        run(c, "Could not prepare Python.")?;
    }
    let mut c = Command::new(env_exe("python.exe"));
    c.creation_flags(NO_WINDOW).current_dir(jarvis_dir()).env("PYTHONUTF8", "1")
        .args(["-m", "pip", "install", "-q", "--disable-pip-version-check", "--no-input", "--require-hashes", "--no-deps", "--only-binary=:all:", "--no-binary", "discord-protos", "-r", "need-base.txt", "-r"])
        .arg(format!("need-{part}.txt"));
    run(c, "Could not install the packages.")
}

fn unpack_ollama(zip: &Path) -> Result<(), String> {
    let (new, old) = (dir().join("ollama.new"), dir().join("ollama"));
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let mut c = Command::new(system32("tar.exe"));
    c.creation_flags(NO_WINDOW).arg("-xf").arg(zip).arg("-C").arg(&new);
    run(c, "Could not unpack Ollama.")?;
    if !new.join("ollama.exe").exists() { return Err("Could not unpack Ollama.".into()); }
    jarvis_kill();                  // it may be running from the old folder
    let _ = fs::remove_dir_all(&old);
    fs::rename(&new, &old).map_err(|e| format!("Could not unpack Ollama. ({e})"))?;
    let _ = fs::remove_file(zip);
    Ok(())
}

/// Ollama fetches and checks the model itself; local.py prints the percentage
fn pull(tell: &dyn Fn(u64)) -> Result<(), String> {
    let mut c = if env_exe("python.exe").exists() { let mut c = Command::new(env_exe("python.exe")); c.creation_flags(NO_WINDOW); c } else { python()? };
    let mut child = c.arg("local.py").current_dir(jarvis_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let (out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let n = now.clone();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if let Ok(p) = l.trim().parse() { n.store(p, SeqCst); } });
    let text = std::thread::spawn(move || { let mut b = vec![]; let _ = err.read_to_end(&mut b); String::from_utf8_lossy(&b).to_string() });
    if wait(&mut child, || tell(now.load(SeqCst)))? { return Ok(()); }
    let text = text.join().unwrap_or_default();
    Err(format!("The model could not be downloaded. {}", text.lines().last().unwrap_or("").chars().take(160).collect::<String>()))
}

fn install(part: &str, tell: &dyn Fn(&str, u64)) -> Result<(), String> {
    let last = Mutex::new((String::new(), 101));
    let say = |step: &str, percent: u64| {
        let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
        if l.0 != step || l.1 != percent { *l = (step.into(), percent); tell(step, percent); }
    };
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    jarvis_unpack();
    let _ = fs::remove_file(dir().join(format!("{part}.ok")));
    match part {
        "brain" => {
            if !dir().join("ollama").join("ollama.exe").exists() {
                let zip = get(&OLLAMA, &|n| say("Ollama", n * 100 / OLLAMA.size))?;
                say("Unpacking", 0);
                unpack_ollama(&zip)?;
            }
            say("Model", 0);
            pull(&|p| say("Model", p))?;
        }
        "ears" | "voice" | "calls" => {
            say("Packages", 0);
            packages(part)?;
            let files: &[File] = match part { "ears" => &EARS, "voice" => &VOICE, _ => &[] };
            if !files.is_empty() { get_all(files, &|p| say("Model", p))?; }
        }
        _ => return Err("Unknown part".into()),
    }
    fs::write(dir().join(format!("{part}.ok")), STAMP).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn jarvis_part(app: AppHandle, part: String) -> Result<JarvisStatus, String> {
    blocking(move || {
        let Ok(_one) = BUSY.try_lock() else { return Err("Already downloading".to_string()) };
        STOP.store(false, SeqCst);
        let was = crate::jarvis_up();
        let r = install(&part, &|step, percent| { let _ = app.emit("jarvis-part", Progress { part: &part, step, percent }); });
        // he has to start again to see the new packages, and may have been stopped for them
        if was { jarvis_kill(); let _ = jarvis_spawn(); }
        r.map(|_| jarvis_status_now())
    }).await
}
#[tauri::command]
pub fn jarvis_part_stop() { STOP.store(true, SeqCst); }

/// lets Jarvis ring the phone; starts him if he is not running
pub fn ring(reason: &str) -> Result<(), String> {
    jarvis_spawn()?;
    let body = serde_json::json!({ "reason": reason }).to_string();
    let mut s = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], 8765).into(), Duration::from_secs(2)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    write!(s, "POST /jarvis/call HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://tauri.localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| e.to_string())?;
    if line.contains(" 200 ") { Ok(()) } else { Err("Jarvis could not call".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// real downloads into a throw-away folder: `cargo test parts -- --ignored`
    #[test]
    #[ignore]
    fn install_voice_and_calls() {
        let tmp = std::env::temp_dir().join(format!("pc-dashboard-parts-{}", std::process::id()));
        std::env::set_var("LOCALAPPDATA", &tmp);
        assert!(jarvis_dir().starts_with(&tmp));
        let seen = Mutex::new(vec![]);
        let tell = |s: &str, p: u64| seen.lock().unwrap().push((s.to_string(), p));

        // half a file from last time goes on, a broken one starts over, and neither is ever taken as good
        let small = &EARS[2];
        let part = dir().join("ears/tokenizer.json.part");
        fs::create_dir_all(part.parent().unwrap()).unwrap();
        let file = get(small, &|_| {}).unwrap();
        let good = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        fs::write(&part, &good[..1_000_000]).unwrap();
        get(small, &|_| {}).unwrap();
        assert_eq!(fs::read(&file).unwrap(), good);
        fs::remove_file(&file).unwrap();
        fs::write(&part, vec![7u8; 1_000_000]).unwrap();
        assert!(get(small, &|_| {}).is_err());
        assert!(!file.exists() && !part.exists());
        // stop keeps what is there
        STOP.store(true, SeqCst);
        assert_eq!(get(&EARS[3], &|_| {}).unwrap_err(), STOPPED);
        STOP.store(false, SeqCst);
        assert!(!have("ears"));

        for p in ["voice", "calls"] {
            assert!(!have(p));
            install(p, &tell).unwrap();
            assert!(have(p));
        }
        let steps = seen.lock().unwrap().clone();
        assert!(steps.contains(&("Packages".into(), 0)) && steps.contains(&("Model".into(), 100)), "{steps:?}");
        let ok = Command::new(env_exe("python.exe")).current_dir(jarvis_dir())
            .args(["-c", "import local, call; assert local.say('Guten Tag, Sir.', 'de')[:4] == b'RIFF'; assert local.say('Good day, Sir.', 'en')[:4] == b'RIFF'; call._line_class()"]).status().unwrap();
        assert!(ok.success());
        assert!(install("nonsense", &tell).is_err());
        fs::remove_dir_all(&tmp).unwrap();
    }
}
