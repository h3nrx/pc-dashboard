"""env python src-tauri/tests/test_share.py - does the shared screen arrive, on a bad line too?
Plays Discord's stream server and the watching phone: real sockets on this PC, real keys,
real video. The phone loses, delays and reorders packets, asks for them again and counts
what it could really show. It films made-up moving pictures. Nothing leaves the PC.
  test_share.py screen     films the real screens instead (kept in memory only)
  test_share.py table      only the numbers, no checks (JARVIS_DIR = another version's folder)
Needs what test_secure.py needs."""
import asyncio, contextlib, io, json, os, random, socket, struct, sys, threading, time, types
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import av, davey, nacl.secret, numpy as np
from test_secure import Server, ROOM, ME, FRIEND, KEY       # also finds the jarvis folder
if os.environ.get("JARVIS_DIR"): sys.path.insert(0, os.environ["JARVIS_DIR"])
from curl_cffi.const import CurlWsFlag
import share

SERVER, AUDIO_SSRC, SSRC, RTX_SSRC = ROOM + 1, 7, 8, 9
box = nacl.secret.Aead(KEY)


class Net:
    """What happens to a packet on its way. loss: share lost at random, burst: seconds in which
    everything is lost, line: kbit/s that fit through, the rest waits up to 150 ms and is then lost."""
    def __init__(self, loss=0.0, burst=(), line=0, seed=1, mute=False):
        self.mute = mute                # reports never reach Jarvis
        self.loss, self.burst, self.line, self.dice, self.free = loss, burst, line, random.Random(seed), 0.0
        self.after = 0.0

    def arrives(self, now, since, size):
        if self.dice.random() < self.loss or any(a <= since < b for a, b in self.burst): return None
        if self.line:
            self.free = max(self.free, now) + size * 8 / self.line / 1000
            if self.free - now > 0.15: self.free -= size * 8 / self.line / 1000; return None
            now = self.free
        self.after = max(self.after, now + 0.025 + self.dice.random() * 0.005)
        return self.after + (0.012 if self.dice.random() < 0.01 else 0)     # 1 % are overtaken by others


class Phone(threading.Thread):
    """The watcher, as strict as a real one: only complete pictures, only in order, after a gap
    only from a whole picture on. Asks for lost packets (NACK) and for whole pictures (PLI)."""
    def __init__(self, wire, net):
        super().__init__(daemon=True)
        self.wire, self.net, self.stop, self.began = wire, net, False, None
        self.dec, self.shown, self.times = av.CodecContext.create("h264", "r"), [], []
        self.way, self.back = [], []                # packets under way to the phone, reports under way to Jarvis
        self.got, self.miss, self.top, self.next = {}, {}, None, None
        self.last_seq = self.nonce = self.count = self.base = self.last_count = 0
        self.stuck, self.begged, self.reported, self.sr = None, 0.0, 0.0, None
        self.n = {"arrived": 0, "lost": 0, "again": 0, "nack": 0, "pli": 0, "sr": 0, "bytes": 0}
        self.size, self.codes = 0, set()

    def run(self):
        while not self.stop:
            now = time.monotonic(); self.take(now)
            for q, do in ((self.way, self.packet), (self.back, self.wire.answer)):
                for x in sorted(x for x in q if x[0] <= now): q.remove(x); do(x[1])
            if self.top is not None: self.show(now); self.ask(now)
            time.sleep(0.001)

    def take(self, now):
        for data in self.wire.read():
            if self.began is None: self.began = now
            at = self.net.arrives(now, now - self.began, len(data)); self.n["bytes"] += len(data)
            if at: self.way.append((at, data))
            else: self.n["lost"] += 1

    def packet(self, p):
        self.n["arrived"] += 1; assert p[0] >> 6 == 2 and len(p) < 1300, p[:2]
        if p[1] == 200:                             # sender report
            plain = box.decrypt(p[8:-4], p[:8], p[-4:] + bytes(20)); assert len(plain) == 20 and p[4:8] == struct.pack(">I", SSRC)
            self.sr = (struct.unpack(">Q", plain[:8])[0] >> 16 & 0xFFFFFFFF, time.monotonic()); self.n["sr"] += 1; return
        seq, stamp, ssrc = struct.unpack_from(">HII", p, 2); assert p[0] == 0x90 and p[12:16] == b"\xbe\xde\0\1"
        body = box.decrypt(p[16:-4], p[:16], p[-4:] + bytes(20))[4:]
        if p[1] & 127 == 102:
            assert ssrc == RTX_SSRC; seq, body = struct.unpack_from(">H", body)[0], body[2:]; self.n["again"] += 1
        else: assert p[1] & 127 == 101 and ssrc == SSRC, (p[1], ssrc); self.count += 1
        if self.top is None: self.top, self.next, self.base = seq - 1, seq - 1000, seq   # starts with a whole picture
        seq = self.top + ((seq - self.top + 0x8000) & 0xFFFF) - 0x8000      # numbers start over at 65536
        for s in range(self.top + 1, seq): self.miss[s] = [time.monotonic() + 0.015, 0]
        self.top = max(self.top, seq); self.miss.pop(seq, None)
        if seq >= self.next: self.got[seq] = (stamp, p[1] >> 7, body)

    def whole(self, first):
        """The packets of the picture that starts here, if all are there."""
        out, s = [], first
        while s in self.got:
            out.append(self.got[s])
            if out[-1][1]: return out
            s += 1

    def show(self, now):
        while True:
            parts, at = self.whole(self.next), self.next
            if not parts:                           # is there a later one that stands on its own?
                at = next((s for s in sorted(self.got) if s > self.next and self.got[s][2][0] & 31 == 7 and self.whole(s)), None)
                if at is None: return
                parts = self.whole(at)
            for s in [s for s in self.got if s < at + len(parts)]: del self.got[s]
            for s in [s for s in self.miss if s < at + len(parts)]: del self.miss[s]
            self.next, self.stuck = at + len(parts), None
            self.decode(parts, now)

    def decode(self, parts, now):
        now_, first = [], parts[0][2][0] & 31
        for _, _, body in parts:
            if body[0] & 31 == 28:
                if body[1] & 0x80: now_ += [b"\0\0\0\1", bytes([body[0] & 0xE0 | body[1] & 31])]
                now_.append(body[2:])
            else: now_ += [b"\0\0\0\1", body]
        frame = b"".join(now_); assert frame[-2:] == b"\xfa\xfa", "sent without the end-to-end key"
        with self.wire.lock: plain = self.wire.phone.decrypt(ME, davey.MediaType.video, frame)
        if first == 7: self.size = max(self.size, len(plain)); self.codes.add(parts[0][2])
        for f in self.dec.decode(av.Packet(plain)): self.shown = self.shown[:9] + [f]; self.times.append(now)

    def ask(self, now):
        due = [s for s, m in self.miss.items() if m[0] <= now and m[1] < 10]
        if due:
            for s in due: self.miss[s] = [now + 0.07, self.miss[s][1] + 1]
            self.n["nack"] += len(due); fci = b""
            while due: s = due[0]; fci += struct.pack(">HH", s & 0xFFFF, sum(1 << d - s - 1 for d in due if 0 < d - s < 17)); due = [d for d in due if d - s > 16]
            self.tell(205, 1, struct.pack(">II", 1, SSRC) + fci, now)
        if self.miss or not self.shown: self.stuck = self.stuck or now
        else: self.stuck = None
        if self.stuck and now - self.stuck > 0.25 and now - self.begged > 0.3:
            self.begged = now; self.n["pli"] += 1; self.tell(206, 1, struct.pack(">II", 1, SSRC), now)
        if now - self.reported > 1:
            want, had = self.top - self.base + 1 - self.last_seq, self.count - self.last_count
            lost = max(0, min(255, int(256 * (want - had) / max(1, want)))); self.last_seq += want; self.last_count += had
            self.reported = now; sr = (self.sr[0], int(max(0, now - self.sr[1]) * 65536)) if self.sr else (0, 0)
            self.tell(201, 1, struct.pack(">IIIIIII", 1, SSRC, lost << 24, self.top & 0xFFFFFFFF, 0, *sr), now)

    def tell(self, kind, fmt, body, now):
        """Reports travel together (RFC 3550): an empty receiver report leads."""
        plain = struct.pack(">BBHI", 0x80, 201, 1, 1) + struct.pack(">BBH", 0x80 | fmt, kind, len(body) // 4) + body
        self.nonce += 1; nonce = struct.pack(">I", self.nonce)
        at = self.net.arrives(now, now - self.began, 60)
        if at and not self.net.mute: self.back.append((at, plain[:8] + box.encrypt(plain[8:], plain[:8], nonce + bytes(20)).ciphertext + nonce))


class Wire:
    """The websocket and the UDP port of the stream server."""
    def __init__(self, tid, net):
        self.inbox, self.sent, self.tid, self.seq = asyncio.Queue(), [], tid, 0
        self.mls, self.phone, self.lock, self.who = Server(), None, threading.Lock(), None
        self.udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); self.udp.bind(("127.0.0.1", 0)); self.udp.setblocking(False)
        self.udp.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4 << 20)
        self.closed = False; self.viewer = Phone(self, net); self.viewer.start()

    def say(self, op, d): self.inbox.put_nowait((json.dumps({"op": op, "d": d}).encode(), CurlWsFlag.TEXT))
    def raw(self, op, b): self.seq += 1; self.inbox.put_nowait((struct.pack(">HB", self.seq, op) + b, CurlWsFlag.BINARY))
    async def recv(self): return await self.inbox.get()
    async def close(self, *_): self.closed = True

    async def send_str(self, s):
        m = json.loads(s); op, d = m["op"], m["d"]; self.sent.append(m)
        if op == 0:
            assert d["video"] and d["streams"][0]["type"] == "screen" and d["server_id"] == str(SERVER) and d["session_id"] == "sess"
            self.say(8, {"heartbeat_interval": 20000})
            self.say(2, {"ssrc": AUDIO_SSRC, "ip": "127.0.0.1", "port": self.udp.getsockname()[1], "modes": ["aead_aes256_gcm_rtpsize", "aead_xchacha20_poly1305_rtpsize"],
                         "streams": [{"type": "screen", "rid": "100", "quality": 100, "ssrc": SSRC, "rtx_ssrc": RTX_SSRC, "active": False}]})
        elif op == 1:
            assert d["codecs"][1]["name"] == "H264" and d["data"]["mode"] == "aead_xchacha20_poly1305_rtpsize"
            self.say(4, {"mode": d["data"]["mode"], "secret_key": list(KEY), "dave_protocol_version": 1})
        elif op == 23:
            with self.lock: self.phone.execute_transition(self.tid)
            self.say(22, {"transition_id": self.tid})

    async def send_bytes(self, b):
        if b[0] == 26:                                      # key package: someone starts to watch
            self.phone = davey.DaveSession(1, FRIEND, ROOM); self.phone.set_external_sender(self.mls.sender)
            self.raw(25, self.mls.sender); self.raw(27, b"\0" + self.mls.add(0, self.phone.get_serialized_key_package()))
        elif b[0] == 28:
            commit, welcome = self.mls.split(b[1:])
            self.phone.process_welcome(welcome); self.phone.prepare_transition(self.tid, 1)
            self.raw(29, struct.pack(">H", self.tid) + commit)

    def read(self):
        while True:
            try: data, self.who = self.udp.recvfrom(4096)
            except OSError: return
            if data[:2] == b"\0\1":                         # what is my address?
                self.udp.sendto(struct.pack(">HHI", 2, 70, AUDIO_SSRC) + self.who[0].encode().ljust(64, b"\0") + struct.pack(">H", self.who[1]), self.who)
            else: yield data

    def answer(self, data):
        with contextlib.suppress(OSError): self.udp.sendto(data, self.who)


class Film:
    """Takes the place of the screen grabber: text that scrolls, a window that moves, 15 times a second."""
    def __init__(self, w=1920, h=1080, fps=15):
        dice = np.random.default_rng(3); page = np.full((h * 2, w), 235, np.uint8)
        for y in range(10, h * 2 - 20, 22):
            for x in range(20, w - 20, 11):
                if dice.random() < 0.8: page[y:y + 12, x:x + 8] = np.repeat(np.repeat(dice.integers(0, 2, (6, 4), np.uint8) * 200, 2, 0), 2, 1)
        self.stop, self.fps, self.shots = False, fps, []
        for n in range(45):
            img = np.roll(page, -n * 4, 0)[:h].copy(); x = 100 + n * 20; img[200:500, x:x + 400] = 60 + n * 3
            self.shots.append(av.VideoFrame.from_ndarray(np.repeat(img[..., None], 3, 2), "rgb24").reformat(format="bgr0"))
    def __enter__(self): return self
    def __exit__(self, *_): pass
    def decode(self, video=0):
        start, n = time.monotonic(), 0
        while True:
            time.sleep(max(0, start + n / self.fps - time.monotonic())); yield self.shots[n % len(self.shots)]
            n = max(n + 1, int((time.monotonic() - start) * self.fps))


@contextlib.contextmanager
def filming(film):
    real = av.open
    av.open = lambda file, *a, **k: film if file == "desktop" else real(file, *a, **k)
    try: yield
    finally: av.open = real


async def once(tid, area, net, seconds, name):
    wire, loop, asked = Wire(tid, net), asyncio.get_running_loop(), []
    key = f"call:{ROOM}:{ME}"
    async def ws_connect(url): assert url == "wss://stream.test/?v=8", url; return wire
    core = types.SimpleNamespace(loop=loop, user=types.SimpleNamespace(id=ME), http=types.SimpleNamespace(ws_connect=ws_connect), parsers={})

    class Gateway:
        async def send_as_json(self, m):
            asked.append(m)
            if m["op"] == 18:
                loop.call_soon(core.parsers["STREAM_CREATE"], {"stream_key": key, "rtc_server_id": str(SERVER)})
                loop.call_soon(core.parsers["STREAM_SERVER_UPDATE"], {"stream_key": key, "endpoint": "stream.test", "token": "t"})
    client = types.SimpleNamespace(_connection=core, loop=loop, user=core.user, http=core.http, ws=Gateway())
    await share.start(client, types.SimpleNamespace(id=ROOM), "sess", area)
    assert share.running() and not core.parsers
    await asyncio.sleep(seconds)
    await share.stop(); ended = time.monotonic()
    assert not share.running() and wire.closed and asked[-1] == {"op": 19, "d": {"stream_key": key}}, asked[-1]
    await asyncio.sleep(0.1); phone = wire.viewer; phone.stop = True; phone.join(5); wire.udp.close()
    video = [m for m in wire.sent if m["op"] == 12][-1]["d"]["streams"][0]
    assert video["active"] and video["ssrc"] == SSRC
    t = [phone.began] + phone.times + [ended]
    fps, freeze = len(phone.times) / (ended - phone.began), max(b - a for a, b in zip(t, t[1:]))
    print("%-22s %5.1f pictures/s, longest freeze %.2f s, %4d kbit/s, biggest whole picture %d KB, %s" % (
        name, fps, freeze, phone.n.pop("bytes") * 8 / 1000 / (ended - phone.began), phone.size / 1000, phone.n))
    print("   Jarvis:", share.result, flush=True)
    return fps, freeze, phone


def quiet_sps(nal):
    """True if a phone leaves this SPS alone. WebRTC rewrites one that allows reordered pictures,
    and a changed byte breaks the end-to-end encryption."""
    bits, i = "".join(f"{b:08b}" for b in nal[4:].replace(b"\0\0\3", b"\0\0")), 0
    def u(n):
        nonlocal i; i += n; return int(bits[i - n:i], 2)
    def ue():
        z = 0
        while not u(1): z += 1
        return (1 << z) - 1 + (u(z) if z else 0)
    def hrd():
        n = ue() + 1; u(8)
        for _ in range(n): ue(); ue(); u(1)
        u(20)
    assert nal[1] == 66, "baseline"; ue(); ue()
    kind = ue(); assert kind in (0, 2); kind or ue()
    refs = ue(); u(1); ue(); ue(); u(1) or u(1); u(1)
    if u(1): ue(); ue(); ue(); ue()
    if not u(1): return False
    if u(1) and u(8) == 255: u(32)
    if u(1): u(1)
    if u(1):
        u(4)
        if u(1): u(24)
    if u(1): ue(); ue()
    if u(1): u(65)
    a = u(1); a and hrd(); b = u(1); b and hrd()
    if a or b: u(1)
    u(1)
    if not u(1): return False
    u(1); ue(); ue(); ue(); ue()
    return ue() == 0 and ue() <= refs


AREA = (0, 0, 1920, 1080)
#        name                 the line                              at least fps, at most seconds frozen
CASES = (("clean line", dict(), 13, 0.6), ("2 % lost", dict(loss=0.02), 12, 0.8), ("5 % lost", dict(loss=0.05), 11, 1.0),
         ("10 % lost", dict(loss=0.10), 9, 1.5), ("2 % + 0.5 s all lost", dict(loss=0.02, burst=((3, 3.5),)), 10, 1.5),
         ("only 1200 kbit/s fit", dict(line=1200), 6, 2.5),
         ("2 % lost, no reports", dict(loss=0.02, mute=True), 8, 3), ("5 % lost, no reports", dict(loss=0.05, mute=True), 6, 3.5))


def check_orders():
    """Reports that travel together, and damaged ones."""
    rtcp = lambda kind, fmt, body: struct.pack(">BBH", 0x80 | fmt, kind, len(body) // 4) + body
    two = struct.pack(">II", 1, SSRC)
    both = rtcp(201, 0, b"\0\0\0\1") + rtcp(205, 1, two + struct.pack(">HH", 65535, 0b101)) + rtcp(206, 1, two) + rtcp(206, 4, struct.pack(">IIII", 1, 0, SSRC, 0))
    assert share.orders(both) == [("again", SSRC, [65535, 0, 2]), ("whole", SSRC, None), ("whole", SSRC, None)], share.orders(both)
    for n in range(len(both)): share.orders(both[:n])


class Late(share.Show):
    """Packet numbers start over at 65536 during the test."""
    def __init__(self, *a): super().__init__(*a); self.seq = 65000


async def main(mode):
    if mode == "screen":
        import actions, eyes                    # actions: real pixels on a scaled display
        for n, area in enumerate(eyes.numbered()):
            before = eyes.picture(*area); fps, freeze, phone = await once(n * 5, area, Net(), 4, str(area)); w, h = share.size(*area[2:])
            real = next(av.open(io.BytesIO(before)).decode(video=0)).reformat(w, h, "gray").to_ndarray().astype(float)
            off = min(np.abs(f.reformat(w, h, "gray").to_ndarray().astype(float) - real).mean() for f in phone.shown)
            print("   off by %.1f of 255" % off); assert fps > 10 and off < 12 and not share.result["error"]
        return
    if mode != "table": check_orders(); share.Show = Late
    film, failed = Film(), []
    for n, (name, line, least, frozen) in enumerate(CASES):
        with filming(film): fps, freeze, phone = await once(n % 2 * 5, AREA, Net(**line, seed=n + 1), 9 if line else 6, name)
        if mode == "table": continue            # key change 0: at once, 5: when the server says so
        if fps < least or freeze > frozen or share.result["error"]: failed.append(name)
        assert phone.codes and all(quiet_sps(c) for c in phone.codes), "the phone would rewrite this"
        if not n:
            assert (phone.shown[0].width, phone.shown[0].height) == share.size(*AREA[2:])
            small = lambda f: f.reformat(*share.size(*AREA[2:]), "gray").to_ndarray().astype(float)
            off = min(np.abs(small(phone.shown[-1]) - small(f)).mean() for f in film.shots); print("   off by %.1f of 255" % off); assert off < 12
    assert not failed, failed

if __name__ == "__main__":
    asyncio.run(main((sys.argv[1:] or [""])[0]))
    print("shared screen: all fine")
