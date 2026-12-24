"""env python src-tauri/tests/test_line.py - the listening half of a call, with home-made
voice packets instead of Discord. Needs the packages from need-calls.txt."""
import os, struct, sys, time, types
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
import discord, nacl.secret, numpy as np
import call

KEY, FRIEND, OTHER = bytes(range(32)), 42, 77
discord.opus._load_default()
Line = call._line_class()
line = Line.__new__(Line)
conn = types.SimpleNamespace(secret_key=list(KEY), dave_session=None)
type(line).secret_key = property(lambda s: list(KEY))
import threading
line.__dict__.update(friend=FRIEND, who={9: FRIEND, 8: OTHER}, lock=threading.Lock(), heard=[], spoke=0.0, began=0.0,
                     floor=200.0, seq=None, stats={"sent": 0, "ok": 0, "bad": 0}, _connection=conn, decoder=discord.opus.Decoder())
enc = discord.opus.Encoder()

def packet(seq, frame, ssrc=9, ext=b"", pad=0, csrc=0, nonce=1, key=KEY, kind=120):
    first = 0x80 | (0x10 if ext else 0) | (0x20 if pad else 0) | csrc
    head = struct.pack(">BBHII", first, kind, seq & 0xFFFF, seq * 960 & 0xFFFFFFFF, ssrc) + bytes(4 * csrc)
    if ext: head += struct.pack(">HH", 0xBEDE, len(ext) // 4)
    body = ext + frame + (bytes(pad - 1) + bytes([pad]) if pad else b"")
    n = struct.pack(">I", nonce)
    return head + nacl.secret.Aead(key).encrypt(body, head, n + bytes(20)).ciphertext + n

t = np.arange(960) / 48000
def tone(vol): return np.repeat((np.sin(2 * np.pi * 440 * t) * vol).astype(np.int16), 2).tobytes()
f = enc.encode(tone(8000), 960)

assert line.open(packet(1, f)) == f, "plain"
assert line.open(packet(2, f, ext=b"\x10\x20\x30\x40" * 2)) == f, "header extension"
assert line.open(packet(3, f, pad=8)) == f, "padding"
assert line.open(packet(4, f, ext=b"abcd", pad=4, csrc=2)) == f, "all together"
assert line.open(packet(4, f)) is None, "double"
assert line.open(packet(2, f)) is None, "late"
assert line.open(packet(5, f, ssrc=8)) is None, "somebody else must not be able to give orders"
assert line.open(packet(5, f, kind=72)) is None and line.open(b"\x80") is None and line.open(b"") is None
assert line.open(packet(5, b"\xf8\xff\xfe")) is None, "silence frame"
line.seq = 65535
assert line.open(packet(65536, f)) == f, "counter starts over"
before = line.stats["bad"]
line._packet(packet(65537, f, key=bytes(32)))                 # wrong key: counted, not fatal
line._packet(packet(65538, f[:-1] + b"\xfa\xfa"))             # end-to-end frame without a session: same
assert line.stats["bad"] == before + 2, line.stats

# a sentence: quiet - speech - quiet, in real time
line.forget(); line.seq = None; n = 0
quiet, loud = enc.encode(tone(20), 960), None
def send(vol, frames):
    global n
    for _ in range(frames):
        n += 1; line._packet(packet(n, enc.encode(tone(vol), 960))); time.sleep(0.02)
send(20, 40); assert line.sentence() is None and not line.talking()
send(6000, 50); assert line.talking() and line.sentence() is None
send(20, 20); assert line.sentence() is None, "a short pause does not end the sentence"
send(6000, 25); send(20, 45)
got = line.sentence(); secs = len(got) / 48000
assert got is not None and 2.4 < secs < 4.2, secs
assert line.sentence() is None, "only once"
# the phone stops sending altogether when you are silent
send(6000, 30); time.sleep(0.9); assert line.sentence() is not None
print("listening: all fine,", line.stats, "sentence %.1f s" % secs)
