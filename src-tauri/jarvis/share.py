"""Jarvis shows you the screen of this PC during a Discord call.

A shared screen is a second connection next to the call: Discord names a server for it,
then H.264 pictures go there, end-to-end encrypted like the voice. The library knows
nothing about this, so the few messages it takes are here. Only the friend on the phone
can watch, only while the call lasts, and nothing is recorded.
"""
import asyncio
import collections
import struct
import threading
import time
import types

# bits a second, pictures a second, longest side: the best first, then what a bad line gets
LEVELS = ((2_000_000, 15, 1280), (1_200_000, 15, 1280), (700_000, 12, 960), (350_000, 8, 960))
RATE, FPS, LONG = LEVELS[0]
PIECE = 1100                                # bytes of video in one packet
CREATE, DELETE, PAUSED = 18, 19, 22         # what the gateway calls starting and stopping
H264 = 101
RTX = H264 + 1                              # a packet that is sent again
# asks the phone to keep 100 to 400 ms of pictures: enough to get a lost packet a second time
DELAY = b"\x52\x00\xa0\x28"
_ENCODERS = (("h264_nvenc", {"preset": "p3", "tune": "ull", "rc": "vbr", "zerolatency": "1", "forced-idr": "1",
                             "delay": "0", "no-scenecut": "1", "multipass": "qres"}),
             ("libx264", {"preset": "superfast", "tune": "zerolatency",
                          "x264-params": "scenecut=0:sliced-threads=0:threads=1"}))


def size(w, h, longest=LONG):
    k = min(1.0, longest / max(w, h))
    return max(2, int(w * k) // 2 * 2), max(2, int(h * k) // 2 * 2)


def encoder(w, h, rate=RATE, fps=FPS):
    """The graphics card if it can, otherwise the processor."""
    import av
    from fractions import Fraction
    last = None
    for name, options in _ENCODERS:
        try:
            c = av.CodecContext.create(name, "w")
            c.width, c.height, c.pix_fmt = w, h, "yuv420p"
            c.framerate, c.time_base = Fraction(fps), Fraction(1, fps)
            # whole pictures come when _pictures asks; the small buffer keeps them small
            c.bit_rate, c.gop_size, c.max_b_frames = rate, 100000, 0
            c.options = {**options, "profile": "baseline", "maxrate": str(rate), "bufsize": str(rate // 3)}
            c.open()
            return c
        except Exception as e:
            last = e
    raise last


def units(frame):
    """An H.264 picture -> its parts, without the start codes between them."""
    out, i = [], frame.find(b"\0\0\1")
    while i >= 0:
        j = frame.find(b"\0\0\1", i + 3)
        part = frame[i + 3:j if j >= 0 else len(frame)]
        if j >= 0 and part[-1:] == b"\0":
            part = part[:-1]                # belongs to a start code of four bytes
        if part:
            out.append(part)
        i = j
    return out


def pieces(frame):
    """Parts -> what fits into packets: (payload, is it the last one), RFC 6184."""
    out = []
    for u in units(frame):
        if len(u) <= PIECE:
            out.append(u)
            continue
        kind, body = u[0] & 31, u[1:]
        cut = [body[i:i + PIECE] for i in range(0, len(body), PIECE)]
        for n, c in enumerate(cut):
            out.append(bytes([u[0] & 0xE0 | 28, kind | (0x80 if n == 0 else 0x40 if n == len(cut) - 1 else 0)]) + c)
    return [(p, n == len(out) - 1) for n, p in enumerate(out)]


def pace(level):
    """Bits a second on the line: faster than the video, but never much more than a bad line takes."""
    return LEVELS[level][0] * (1.5 if level else 3)


def orders(plain):
    """What the other side reports (RTCP, RFC 3550 and 4585) -> (kind, about which stream, value)."""
    out, i = [], 0
    while i + 8 <= len(plain):
        fmt, kind, words = plain[i] & 31, plain[i + 1], struct.unpack_from(">H", plain, i + 2)[0]
        body, i = plain[i + 4:i + 4 + words * 4], i + 4 + words * 4
        if kind in (200, 201):
            at = 24 if kind == 200 else 4
            for k in range(fmt):
                block = body[at + k * 24:at + k * 24 + 24]
                if len(block) == 24:
                    out.append(("report", struct.unpack_from(">I", block)[0],
                                (block[4] / 256, *struct.unpack_from(">II", block, 16))))
        elif kind in (205, 206) and len(body) >= 8:
            about = struct.unpack_from(">I", body, 4)[0]
            if kind == 205 and fmt == 1:
                lost = []
                for k in range(8, len(body) - 3, 4):
                    first, more = struct.unpack_from(">HH", body, k)
                    lost += [first] + [first + 1 + b & 0xFFFF for b in range(16) if more >> b & 1]
                out.append(("again", about, lost))
            elif kind == 206 and fmt == 1:
                out.append(("whole", about, None))
            elif kind == 206 and fmt == 4:
                out += [("whole", struct.unpack_from(">I", body, k)[0], None) for k in range(8, len(body) - 7, 8)]
            elif kind == 206 and fmt == 15 and body[8:12] == b"REMB" and len(body) >= 16:
                out.append(("room", about, ((body[13] & 3) << 16 | body[14] << 8 | body[15]) << (body[13] >> 2)))
    return out


def _state_class():
    import call
    Socket, State = call.secure_classes()

    class ShowSocket(Socket):
        """The voice connection's messages, with a video stream in them."""
        async def identify(self):
            c = self._connection
            await self.send_as_json({"op": self.IDENTIFY, "d": {
                "server_id": str(c.server_id), "user_id": str(c.user.id), "session_id": c.session_id, "token": c.token,
                "max_dave_protocol_version": c.max_dave_protocol_version, "video": True,
                "streams": [{"type": "screen", "rid": "100", "quality": 100}]}})

        async def initial_connection(self, data):
            first = data["streams"][0]
            self._connection.video_ssrc, self._connection.rtx_ssrc = first["ssrc"], first.get("rtx_ssrc") or 0
            await super().initial_connection(data)

        async def select_protocol(self, ip, port, mode):
            way = {"address": ip, "port": port, "mode": mode}
            await self.send_as_json({"op": self.SELECT_PROTOCOL, "d": {"protocol": "udp", "data": way, **way, "codecs": [
                {"name": "opus", "type": "audio", "priority": 1000, "payload_type": 120},
                {"name": "H264", "type": "video", "priority": 1000, "payload_type": H264, "rtx_payload_type": RTX,
                 "encode": True, "decode": True}]}})

        async def video(self, w, h):
            c = self._connection
            await self.send_as_json({"op": self.SPEAKING, "d": {"speaking": 2, "delay": 0, "ssrc": c.ssrc}})
            await self.send_as_json({"op": self.VIDEO, "d": {
                "audio_ssrc": c.ssrc, "video_ssrc": c.video_ssrc, "rtx_ssrc": c.rtx_ssrc, "streams": [{
                    "type": "video", "rid": "100", "ssrc": c.video_ssrc, "active": True, "quality": 100,
                    "rtx_ssrc": c.rtx_ssrc, "max_bitrate": RATE, "max_framerate": FPS,
                    "max_resolution": {"type": "fixed", "width": w, "height": h}}]}})

    class ShowState(State):
        talks = ShowSocket

    return ShowState


class Show:
    """One shared screen. To the library it looks like a voice client."""
    supported_modes = ("aead_xchacha20_poly1305_rtpsize",)
    guild = None

    def __init__(self, client, server_id):
        self._state, self.loop, self.user = client._connection, client.loop, client.user
        self.channel = types.SimpleNamespace(id=int(server_id) - 1)     # what the keys are made for
        self.state = _state_class()(self, hook=self._news)
        self.state.server_id = int(server_id)
        self.stop, self.threads, self.poll = threading.Event(), [], None
        self.seq = self.again = self.nonce = self.octets = 0
        self.start = time.monotonic()
        self.line, self.repairs = collections.deque(), collections.deque(maxlen=256)
        self.kept = [None] * 1024               # what was sent last, in case it gets lost
        self.twice, self.blind = collections.deque(maxlen=512), False
        self.work, self.whole = threading.Event(), threading.Event()
        self.level, self.lost, self.begged, self.drop, self.since = 0, 0, 0, 0.0, 0.0
        self.judged = {"packets": 0, "bad": 0, "good": 0, "wait": 10, "up": 0.0, "down": 0.0}
        self.stats = {"pictures": 0, "packets": 0, "skipped": 0, "error": "", "dropped": 0, "unsent": 0, "rtcp": 0, "rtcp_bad": 0,
                      "nack": 0, "resent": 0, "asked": 0, "whole": 0, "whole_max": 0, "loss": 0, "loss_max": 0, "rtt": 0,
                      "kbit": 0, "level": 0, "level_max": 0, "ops": {}}

    @property
    def ws(self):
        return self.state.ws

    def secure(self):
        c = self.state
        return not c.dave_protocol_version or bool(c.dave_session and c.dave_session.can_encrypt)

    async def connect(self, endpoint, token, session_id):
        c = self.state
        c.endpoint, c.token, c.session_id = endpoint.removeprefix("wss://"), token, session_id
        c._create_socket()
        c.ws = await c._connect_websocket(False)
        while c.ws.secret_key is None:
            await c.ws.poll_event()
        c.add_socket_listener(self._heard)
        self.poll = asyncio.create_task(self._poll())

    async def _poll(self):
        try:
            while True:
                await self.ws.poll_event()
        except asyncio.CancelledError:
            raise
        except Exception as e:
            self.stats["error"] = self.stats["error"] or f"{type(e).__name__}: {e}"
            self.stop.set()

    async def _news(self, _ws, msg):
        """Messages the library does not use. Kept as numbers: one real call then tells what Discord wanted."""
        op, d = msg["op"], msg.get("d")
        self.stats["ops"][str(op)] = self.stats["ops"].get(str(op), 0) + 1
        if op in (11, 15, 22):                  # someone new, another wish, new keys
            self.whole.set()
        if op == 15 and isinstance(d, dict):
            want = d.get(str(self.state.video_ssrc), d.get("any"))
            self.stats["wants"] = want if isinstance(want, (int, float)) else None
        elif op in (4, 14) and isinstance(d, dict) and d.get("video_codec"):
            self.stats["codec"] = str(d["video_codec"])[:12]

    async def begin(self, area):
        await self.ws.video(*size(*area[2:]))
        self.start = time.monotonic()
        self.threads = [threading.Thread(target=self._guard, args=job, daemon=True)
                        for job in ((self._pictures, area), (self._post,))]
        for t in self.threads:
            t.start()

    async def end(self):
        self.stop.set()
        if self.poll:
            self.poll.cancel()
            await asyncio.gather(self.poll, return_exceptions=True)
        self.work.set()
        for t in self.threads:
            await asyncio.to_thread(t.join, 5)
        self.stats["kbit"] = int(self.octets * 8 / 1000 / max(1.0, time.monotonic() - self.start))
        c = self.state
        c._socket_reader.stop()
        for close in (c.ws, c.socket):
            try:
                done = close.close()
                if done:
                    await done
            except Exception:
                pass

    # ------------------------------------------------------ two threads: one films, one sends
    def _guard(self, job, *args):
        try:
            job(*args)
        except Exception as e:
            self.stats["error"] = f"{type(e).__name__}: {e}"
        finally:
            self.stop.set()

    def _pictures(self, area):
        import av
        level, last, whole, epoch, fresh = None, -1, 0.0, None, True
        with av.open("desktop", format="gdigrab", options={
                "framerate": str(FPS), "offset_x": str(area[0]), "offset_y": str(area[1]),
                "video_size": f"{area[2]}x{area[3]}", "draw_mouse": "1"}) as screen:
            for shot in screen.decode(video=0):
                if self.stop.is_set():
                    return
                now = time.monotonic() - self.start
                if self.level != level:
                    old, level = level, self.level
                    rate, fps, longest = LEVELS[level]
                    w, h = size(*area[2:], longest)
                    enc, last, fresh = encoder(w, h, rate, fps), -1, True
                    self.stats["encoder"], self.stats["size"] = enc.name, f"{w}x{h}"
                    if old is not None:
                        asyncio.run_coroutine_threadsafe(self.ws.video(w, h), self.loop)
                if int(now * fps) == last:
                    continue
                last = int(now * fps)
                if not self.secure():
                    fresh = True                # nothing leaves without the key
                    continue
                if (len(self.line) + len(self.repairs)) * PIECE * 8 / self.pace() > (0.1 if self.blind else 0.04):
                    self.stats["dropped"] += 1  # the last one is still on its way: never queue
                    continue
                group = getattr(self.state.dave_session, "epoch", None)
                if group != epoch:
                    epoch, fresh = group, True  # someone came or left
                # nobody ever asked for a whole picture: maybe they cannot, so send one often
                if self.whole.is_set() and now - whole > 0.4 or now - whole > (10 if self.stats["asked"] else 2):
                    fresh = True
                if fresh:
                    self.whole.clear()
                f = shot.reformat(w, h, "yuv420p")
                f.pts, f.time_base = last, enc.time_base
                f.pict_type = av.video.frame.PictureType.I if fresh else av.video.frame.PictureType.NONE
                data = b"".join(bytes(p) for p in enc.encode(f))
                if data:
                    if fresh:
                        whole, self.since = now, time.monotonic()
                        self.repairs.clear()    # this one makes up for everything before it
                        self.stats["whole"] += 1
                        self.stats["whole_max"] = max(self.stats["whole_max"], len(data))
                    fresh = not self.send(data, int(now * 90000) & 0xFFFFFFFF)

    def send(self, frame, stamp):
        """Lines up one picture. False = it does not go out, the next one has to stand on its own."""
        import davey
        c = self.state
        try:
            if c.dave_protocol_version:
                frame = bytes(c.dave_session.encrypt(davey.MediaType.video, davey.Codec.h264, frame))
            for part, end in pieces(frame):
                self.seq = self.seq + 1 & 0xFFFF
                # [number, last one?, time stamp, video, when it was sent, when it was sent again]
                self.line.append([self.seq, 0x80 if end else 0, stamp, part, 0.0, 0.0])
            self.work.set()
            self.stats["pictures"] += 1
            return True
        except Exception as e:
            self.stats["skipped"] += 1
            if self.stats["skipped"] > FPS * 10 and not self.stats["pictures"]:
                raise
            self.stats["last"] = f"{type(e).__name__}: {e}"[:120]
            return False

    def _post(self):
        """Sends evenly instead of in bursts, repairs first. The only thread that uses the transport key."""
        free, report, judge, turn = 0.0, 0.0, self.start + 1, 0
        while not self.stop.is_set():
            now = time.monotonic()
            if now >= report and self.stats["packets"]:
                self._report()
                report = now + (1 if now - self.start < 10 else 3)
            if now >= judge:
                self._judge()
                judge = now + 1
            # not one report so far: nobody will tell what got lost, so send everything twice, a little apart
            if self.blind != (not self.stats["rtcp"] and now - self.start > 2):
                self.blind = self.stats["blind"] = not self.blind
                self.level = max(self.level, 1)
            while self.twice and now - self.twice[0][4] > 0.04:
                p = self.twice.popleft()
                if self.blind and p[4] >= self.since:
                    self.repairs.append(p)
            if not self.line and not self.repairs:
                self.work.wait(0.02 if self.twice else 0.1)
                self.work.clear()
                continue
            # when much is lost, sending all of it again would leave no room for new pictures
            again = bool(self.repairs) and (not self.line or turn % 3 != 0)
            turn += 1
            p = (self.repairs if again else self.line).popleft()
            self._packet(p, again)
            if self.blind and not again:
                self.twice.append(p)
            free = max(free, now - 0.004) + len(p[3]) * 8 / self.pace()
            if free > now + 0.002:
                time.sleep(free - now)

    def pace(self):
        return pace(self.level) * (2 if self.blind else 1)

    def _packet(self, p, again):
        c, (seq, end, stamp, part, *_) = self.state, p
        kind, ssrc = H264, c.video_ssrc
        if again and c.rtx_ssrc:                # RFC 4588: a stream of its own, the old number comes first
            self.again = self.again + 1 & 0xFFFF
            kind, ssrc, seq, part = RTX, c.rtx_ssrc, self.again, struct.pack(">H", seq) + part
        head = struct.pack(">BBHIIHH", 0x90, kind | end, seq, stamp, ssrc, 0xBEDE, 1)
        ok = self._seal(head, DELAY + part)
        p[5 if again else 4] = time.monotonic()
        if again:
            self.stats["resent"] += ok
        else:
            self.kept[p[0] & 1023] = p          # even if it did not go out: it can be asked for
            self.stats["packets"] += 1
            self.octets += len(part)

    def _seal(self, head, plain):
        import nacl.secret
        self.nonce = self.nonce + 1 & 0xFFFFFFFF
        nonce = struct.pack(">I", self.nonce)
        box = nacl.secret.Aead(bytes(self.state.secret_key))
        try:
            self._out(head + box.encrypt(plain, head, nonce + bytes(20)).ciphertext + nonce)
            return True
        except OSError as e:
            self.stats["unsent"] += 1
            self.stats["last"] = f"{type(e).__name__}: {e}"[:120]
            return False

    def _report(self):
        """RTCP sender report: ties the time stamps of the pictures to the clock."""
        t, wall = time.monotonic(), time.time() + 2208988800
        self._seal(struct.pack(">BBHI", 0x80, 200, 6, self.state.video_ssrc), struct.pack(
            ">IIIII", int(wall), int(wall % 1 * 2 ** 32), int((t - self.start) * 90000) & 0xFFFFFFFF,
            self.stats["packets"] & 0xFFFFFFFF, self.octets & 0xFFFFFFFF))

    def _judge(self):
        """Once a second: does the line cope? Two bad seconds (or one awful one) = one level down, a good while = one up."""
        s, j, now = self.stats, self.judged, time.monotonic()
        sent, j["packets"] = s["packets"] - j["packets"], s["packets"]
        lost, begged, drop = self.lost, self.begged, self.drop
        self.lost = self.begged = 0
        self.drop = 0.0
        loss = max(lost / sent if sent > 20 else 0, drop)
        s["loss"], s["loss_max"] = round(loss * 100), max(s["loss_max"], round(loss * 100))
        bad = loss > 0.15 or begged > 0
        j["bad"] = j["bad"] + 1 if bad else 0
        j["good"] = j["good"] + 1 if not bad and loss < 0.05 else 0
        if j["bad"] >= (1 if loss > 0.3 else 2) and now - j["down"] > 2.5 and self.level < len(LEVELS) - 1:
            if now - j["up"] < 15:
                j["wait"] = min(80, j["wait"] * 2)      # that was too early
            self.level, j["bad"], j["down"] = self.level + 1, 0, now
        elif j["good"] >= j["wait"] and self.level:
            self.level, j["good"], j["up"] = self.level - 1, 0, now
        s["level"], s["level_max"] = self.level, max(s["level_max"], self.level)

    def _heard(self, data):
        """One packet from Discord, in the library's reader thread. Only reports are of interest."""
        if len(data) < 28 or data[0] >> 6 != 2 or not 200 <= data[1] <= 206:
            return
        import nacl.secret
        s, c, now = self.stats, self.state, time.monotonic()
        try:
            plain = data[:8] + nacl.secret.Aead(bytes(c.secret_key)).decrypt(data[8:-4], data[:8], data[-4:] + bytes(20))
            found = orders(plain)
        except Exception:
            s["rtcp_bad"] += 1
            return
        s["rtcp"] += 1
        for kind, about, value in found:
            if kind == "room":
                s["remb"] = value // 1000       # only noted: it is unknown how Discord counts here
            elif about != c.video_ssrc:
                continue
            elif kind == "whole":
                s["asked"] += 1
                self.begged += 1
                self.whole.set()
            elif kind == "report":
                self.drop = max(self.drop, value[0])
                if value[1]:
                    wall = time.time() + 2208988800
                    trip = (int(wall % 65536 * 65536) - value[1] - value[2]) % 2 ** 32 / 65536
                    if trip < 10:
                        s["rtt"] = round(trip * 1000)
            else:
                for seq in value:
                    s["nack"] += 1
                    p = self.kept[seq & 1023]
                    if not p or p[0] != seq:
                        continue
                    self.lost += not p[5]
                    if p[4] < self.since or now - p[4] > 1.5 or now - p[5] < 0.05:
                        p[5] = p[5] or now
                        continue                # not needed any more, too old, or just sent again
                    p[5] = now
                    self.repairs.append(p)
        self.work.set()

    def _out(self, packet):
        for _ in range(50):
            try:
                return self.state.send_packet(packet)
            except BlockingIOError:
                time.sleep(0.001)
        raise OSError("The line is too slow")


# ---------------------------------------------------- called by call.py
_show = None
result = None                                   # how the last one went, for last-call.json


def running():
    return bool(_show and not _show[0].stop.is_set())


async def start(client, dm, session_id, area):
    """Share this part of the desktop with the friend in the call."""
    global _show, result
    await stop()
    key, loop = f"call:{dm.id}:{client.user.id}", asyncio.get_running_loop()
    parsers, made, where = client._connection.parsers, loop.create_future(), loop.create_future()

    def once(future):
        def got(data):
            if data.get("stream_key") == key and not future.done():
                future.set_result(data)
        return got
    parsers["STREAM_CREATE"], parsers["STREAM_SERVER_UPDATE"] = once(made), once(where)
    show = None
    try:
        await client.ws.send_as_json({"op": CREATE, "d": {
            "type": "call", "guild_id": None, "channel_id": str(dm.id), "preferred_region": None}})
        await client.ws.send_as_json({"op": PAUSED, "d": {"stream_key": key, "paused": False}})
        stream, server = await asyncio.wait_for(asyncio.gather(made, where), 15)
        show = Show(client, stream["rtc_server_id"])
        _show = (show, client, key)
        await asyncio.wait_for(show.connect(server["endpoint"], server["token"], session_id), 15)
        await show.begin(area)
    except BaseException as e:
        if show:
            show.stats["error"] = show.stats["error"] or f"{type(e).__name__}: {e}"
        else:
            result = {"error": f"{type(e).__name__}: {e}"}
            await _gone(client, key)
        await stop()
        raise
    finally:
        parsers.pop("STREAM_CREATE", None), parsers.pop("STREAM_SERVER_UPDATE", None)


async def _gone(client, key):
    try:
        await client.ws.send_as_json({"op": DELETE, "d": {"stream_key": key}})
    except Exception:
        pass                                    # the call is over anyway


async def stop():
    global _show, result
    if _show:
        (show, client, key), _show = _show, None
        await show.end()
        await _gone(client, key)
        result = dict(show.stats)
