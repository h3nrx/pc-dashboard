// The mirrored picture: one TCP stream of 128-byte headers + payloads. Type 1 = SPS/PPS (plain),
// type 0 = H.264 or H.265 frame (AES-CTR, one key stream for the whole connection).
use aes::Aes128;
use ctr::cipher::{KeyIvInit, StreamCipher};
use sha2::{Digest, Sha512};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

type Ctr = ctr::Ctr128BE<Aes128>;
const START: [u8; 4] = [0, 0, 0, 1];

pub struct Handle { pub port: u16, stop: Arc<AtomicBool> }
impl Drop for Handle { fn drop(&mut self) { self.stop.store(true, SeqCst); } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Codec { H264, H265 }

/// where the decoder-ready stream (Annex B) goes
pub trait Sink: Send {
    /// params: the stream's SPS/PPS (VPS too for H.265); other params mean a new stream
    fn format(&mut self, w: u32, h: u32, codec: Codec, params: &[u8]);
    /// key: a decoder can start with this frame
    fn frame(&mut self, annexb: &[u8], key: bool);
}

/// the SPS/PPS packet as Annex B. H.264 comes as avcC, H.265 as an hvc1 box with an hvcC box inside
fn params(p: &[u8]) -> Option<(Codec, Vec<u8>)> {
    // one entry: 2 bytes length + data
    fn take(p: &[u8], at: &mut usize, out: &mut Vec<u8>) -> Option<()> {
        let n = u16::from_be_bytes([*p.get(*at)?, *p.get(*at + 1)?]) as usize;
        out.extend_from_slice(&START);
        out.extend_from_slice(p.get(*at + 2..*at + 2 + n)?);
        *at += 2 + n;
        Some(())
    }
    let mut out = vec![];
    if p.get(4..8) == Some(b"hvc1") {
        let mut at = p.windows(4).position(|w| w == b"hvcC")? + 4 + 22;
        let lists = *p.get(at)?;
        at += 1;
        for _ in 0..lists {
            let n = u16::from_be_bytes([*p.get(at + 1)?, *p.get(at + 2)?]);
            at += 3;
            for _ in 0..n { take(p, &mut at, &mut out)?; }
        }
        return (!out.is_empty()).then_some((Codec::H265, out));
    }
    let mut at = 6;
    take(p, &mut at, &mut out)?;
    at += 1;
    take(p, &mut at, &mut out)?;
    Some((Codec::H264, out))
}

pub fn start(aeskey: [u8; 16], id: u64, device: String) -> std::io::Result<Handle> {
    let l = TcpListener::bind(("0.0.0.0", 0))?;
    l.set_nonblocking(true)?;
    let port = l.local_addr()?.port();
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    thread::spawn(move || {
        let t = Instant::now();
        while !s2.load(SeqCst) && t.elapsed() < Duration::from_secs(20) {
            match l.accept() {
                Ok((c, _)) => {
                    let mut sink = super::sink(device, s2.clone());
                    let _ = run(c, &aeskey, id, &s2, sink.as_mut());
                    return;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(50)),
                Err(_) => return,
            }
        }
    });
    Ok(Handle { port, stop })
}

/// reads exactly n bytes, but gives up when the session is stopped
fn read_full(c: &mut TcpStream, buf: &mut [u8], stop: &AtomicBool) -> std::io::Result<()> {
    let mut at = 0;
    while at < buf.len() {
        if stop.load(SeqCst) { return Err(ErrorKind::Interrupted.into()); }
        match c.read(&mut buf[at..]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => at += n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn run(mut c: TcpStream, aeskey: &[u8; 16], id: u64, stop: &AtomicBool, sink: &mut dyn Sink) -> std::io::Result<()> {
    c.set_nonblocking(false)?;
    c.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut h = Sha512::new();
    h.update(format!("AirPlayStreamKey{id}").as_bytes());
    h.update(aeskey);
    let key = h.finalize();
    let mut h = Sha512::new();
    h.update(format!("AirPlayStreamIV{id}").as_bytes());
    h.update(aeskey);
    let iv = h.finalize();
    let mut cipher = Ctr::new(key[..16].into(), iv[..16].into());
    let mut head = [0u8; 128];
    let mut pending: Option<Vec<u8>> = None; // SPS + PPS, put in front of the next frame
    loop {
        read_full(&mut c, &mut head, stop)?;
        let size = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        if size > 16 << 20 { return Err(ErrorKind::InvalidData.into()); }
        let mut p = vec![0u8; size];
        read_full(&mut c, &mut p, stop)?;
        match head[4] {
            0 => {
                cipher.apply_keystream(&mut p);
                // 4-byte lengths -> start codes
                let mut at = 0;
                let mut ok = true;
                while at + 4 <= p.len() {
                    let n = u32::from_be_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]]) as usize;
                    if n > p.len() - at - 4 { ok = false; break; }
                    p[at..at + 4].copy_from_slice(&START);
                    at += 4 + n;
                }
                if !ok || at != p.len() { continue; }
                match pending.take() {
                    Some(mut sp) => { sp.extend_from_slice(&p); sink.frame(&sp, true); }
                    None => sink.frame(&p, false),
                }
            }
            1 => {
                let Some((codec, sp)) = params(&p) else { continue };
                let f = |i: usize| f32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as u32;
                sink.format(f(56), f(60), codec, &sp);
                pending = Some(sp);
            }
            _ => {} // reports and heartbeats
        }
    }
}

/// writes the raw stream to a file (for testing) and reports progress
pub struct Probe { pub device: String, pub file: Option<std::fs::File>, pub frames: u64, pub size: (u32, u32) }
impl Sink for Probe {
    fn format(&mut self, w: u32, h: u32, _: Codec, _: &[u8]) { self.size = (w, h); super::set_mirroring(Some((self.device.clone(), w, h))); }
    fn frame(&mut self, b: &[u8], _: bool) {
        self.frames += 1;
        if let Some(f) = self.file.as_mut() { let _ = f.write_all(b); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn params_of_both_codecs() {
        let avcc = [1, 100, 0, 51, 0xFF, 0xE1, 0, 3, 0x67, 1, 2, 1, 0, 2, 0x68, 3];
        assert_eq!(params(&avcc), Some((Codec::H264, vec![0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3])));
        // size + hvc1 + 78 bytes about the picture + size + hvcC + 22 bytes + 3 lists with one entry each
        let mut h = vec![0, 0, 0, 130];
        h.extend_from_slice(b"hvc1");
        h.extend_from_slice(&[0; 78]);
        h.extend_from_slice(&[0, 0, 0, 44]);
        h.extend_from_slice(b"hvcC");
        h.extend_from_slice(&[0; 22]);
        h.push(3);
        assert_eq!(h.len(), 0x75); // where Apple's lists start
        for t in [0x40u8, 0x42, 0x44] { h.extend_from_slice(&[0xA0, 0, 1, 0, 2, t, 1]); }
        assert_eq!(params(&h), Some((Codec::H265, vec![0, 0, 0, 1, 0x40, 1, 0, 0, 0, 1, 0x42, 1, 0, 0, 0, 1, 0x44, 1])));
        // cut off anywhere: refused, never a crash
        for n in 0..h.len() { assert_eq!(params(&h[..n]), None); }
        for n in 0..avcc.len() { assert_eq!(params(&avcc[..n]), None); }
    }
}
