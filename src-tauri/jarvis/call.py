"""Jarvis rings your phone: a Discord call from his own account to yours.

He needs an account of his own that is friends with you. Discord does not allow
programs to run a normal account and may close it - the dashboard says so before
the token is entered. That is also why nothing here runs in the background: he
signs in for the call and signs out again afterwards.

Order of a call: prepare the first sentence, ring, wait until you pick up, say why
he is calling, then listen and answer until one of you hangs up. If nobody picks
up he leaves the reason as a text message.
"""
import asyncio
import ctypes
import io
import json
import os
import struct
import threading
import time
from ctypes import wintypes

import config
import texts

SAY = texts.pick(texts.CALL, config.LANG)
RING = 40               # seconds before he gives up
QUIET = 0.8             # a pause this long ends your sentence
ALONE = 60              # nobody says anything: hang up
LONGEST = 1800
KEYS = 10               # seconds for the end-to-end keys after you pick up

status = {"state": "idle", "error": "", "result": ""}
_busy = threading.Lock()
_bye = threading.Event()


def _set(**kw):
    status.update(kw)


# ------------------------------------------------------------------- token
class _Blob(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("data", ctypes.POINTER(ctypes.c_ubyte))]


def unprotect(text):
    """The dashboard stores the token encrypted for this Windows user (hex)."""
    raw = bytes.fromhex(text)
    buf = (ctypes.c_ubyte * len(raw)).from_buffer_copy(raw)
    src, out = _Blob(len(raw), buf), _Blob()
    if not ctypes.WinDLL("crypt32").CryptUnprotectData(
            ctypes.byref(src), None, None, None, None, 1, ctypes.byref(out)):
        raise RuntimeError("The saved Discord token cannot be read. Enter it again.")
    try:
        return ctypes.string_at(out.data, out.size).decode()
    finally:
        free = ctypes.WinDLL("kernel32").LocalFree
        free.argtypes = [ctypes.c_void_p]
        free(ctypes.cast(out.data, ctypes.c_void_p))


def ready():
    return bool(config.S["discord_token"] and config.S["discord_friend"])


def active():
    return status["state"] == "talking"


def hang_up():
    _bye.set()
    return {"ok": True, "result": SAY["bye"]}


_now = None             # (event loop, client, dm, line) while you are talking


def share_screen(on=True, screen=None):
    """Runs in the thread that answers you, the connection lives in the other one."""
    import eyes
    import share
    if not active() or not _now:
        return {"ok": False, "result": SAY["nocall"]}
    loop, client, dm, line = _now
    if not on:
        asyncio.run_coroutine_threadsafe(share.stop(), loop).result(20)
        return {"ok": True, "result": SAY["unshared"]}
    try:                                # "the other one" means: not the one you see right now
        n, area = eyes.choose(screen, getattr(share_screen, "area", None) if share.running() else None)
    except ValueError:                  # rather ask than show the wrong one
        return {"ok": False, "result": f"Nothing shared: which screen is '{screen}'? There are: " + " | ".join(eyes.layout())}
    asyncio.run_coroutine_threadsafe(share.start(client, dm, line._connection.session_id, area), loop).result(40)
    share_screen.area = area
    return {"ok": True, "result": SAY["shared"].format(n=n), "screen": n}


# -------------------------------------------------------------- the line
def secure_classes():
    """The library's connection with working end-to-end keys, for the voice and for share.py.
    Built on demand: discord is only installed once calls are set up."""
    import discord
    from discord.gateway import DiscordVoiceWebSocket
    from discord.voice_state import ConnectionFlowState, VoiceConnectionState

    class Socket(DiscordVoiceWebSocket):
        """davey 0.2 only switches to new keys when told to (prepare, then execute). The
        library was written for 0.1 and never does: without this nobody hears anybody."""
        async def received_binary_message(self, msg):
            state, op = self._connection, msg[2]
            if state.dave_session is None or op not in (self.MLS_ANNOUNCE_COMMIT_TRANSITION, self.MLS_WELCOME):
                return await super().received_binary_message(msg)
            self.seq_ack, _, change = struct.unpack_from(">HBH", msg)
            try:
                if op == self.MLS_WELCOME:
                    state.dave_session.process_welcome(msg[5:])
                elif not state.dave_session.process_commit(msg[5:]):
                    return                      # not meant for this group
                state.dave_session.prepare_transition(change, state.dave_protocol_version)
            except Exception:
                return await state._recover_from_invalid_commit(change)
            if change:                          # 0 is already in use, all others wait for Discord's go
                state.dave_pending_transitions[change] = state.dave_protocol_version
                await self.send_transition_ready(change)

    class State(VoiceConnectionState):
        talks = Socket

        async def _connect_websocket(self, resume):
            last = self.ws.seq_ack if self.ws is not discord.utils.MISSING else -1
            ws = await self.talks.from_connection_state(self, resume=resume, hook=self.hook, seq_ack=last)
            self.state = ConnectionFlowState.websocket_connected
            return ws

        async def _execute_transition(self, change):
            await super()._execute_transition(change)
            if change and self.dave_session:
                self.dave_session.execute_transition(change)

    return Socket, State


def _line_class():
    import davey
    import discord
    import nacl.secret
    import numpy as np
    State = secure_classes()[1]

    class Line(discord.VoiceClient):
        """A voice connection that can also listen. The library only sends, so the
        way back is done here: RTP packet -> transport key -> end-to-end key -> Opus."""
        supported_modes = ("aead_xchacha20_poly1305_rtpsize",)

        def __init__(self, client, channel):
            self.friend = channel.recipient.id
            self.who = {}                       # ssrc -> user id
            self.lock = threading.Lock()
            self.heard, self.spoke, self.began = [], 0.0, 0.0
            self.floor, self.seq = 200.0, None
            self.decoder = discord.opus.Decoder()
            self.stats = {"sent": 0, "ok": 0, "bad": 0}
            super().__init__(client, channel)

        def create_connection_state(self):
            return State(self, hook=self._event)

        async def _event(self, _ws, msg):
            if msg["op"] == 5 and "ssrc" in msg["d"]:
                self.who[msg["d"]["ssrc"]] = int(msg["d"]["user_id"])
            elif msg["op"] == 21 and self._connection.dave_session:
                self._connection.dave_session.prepare_transition(msg["d"]["transition_id"], msg["d"]["protocol_version"])

        def secure(self):
            """Can the friend hear what is sent now?"""
            c = self._connection
            return not c.dave_protocol_version or bool(c.dave_session and c.dave_session.can_encrypt)

        def send_audio_packet(self, data, *, encode=True):
            if self.secure():
                super().send_audio_packet(data, encode=encode)
                self.stats["sent"] += 1

        def listen(self):
            self._connection.add_socket_listener(self._packet)

        def open(self, data):
            """One UDP packet -> Opus frame of the friend, or None."""
            if len(data) < 32 or data[0] >> 6 != 2 or data[1] & 0x7F != 120:
                return None                     # not a voice packet
            seq, _, ssrc = struct.unpack_from(">HII", data, 2)
            if self.who.get(ssrc, self.friend) != self.friend:
                return None
            if self.seq is not None and not 0 < (seq - self.seq) & 0xFFFF < 0x8000:
                return None                     # late or double
            ext = data[0] & 0x10
            head = 12 + 4 * (data[0] & 15) + (4 if ext else 0)
            body = nacl.secret.Aead(bytes(self.secret_key)).decrypt(
                data[head:-4], data[:head], data[-4:] + bytes(20))
            self.seq = seq
            if ext:
                body = body[4 * struct.unpack_from(">H", data, head - 2)[0]:]
            if data[0] & 0x20 and body:
                body = body[:-body[-1]]
            if body[-2:] == b"\xfa\xfa":        # end-to-end encrypted
                body = self._connection.dave_session.decrypt(self.friend, davey.MediaType.audio, body)
            return None if not body or body == b"\xf8\xff\xfe" else body

        def _packet(self, data):
            try:
                frame = self.open(data)
                if frame is None:
                    return
                self.sound(self.decoder.decode(frame))
                self.stats["ok"] += 1
            except Exception:
                self.stats["bad"] += 1          # one lost frame is 20 ms, not worth stopping for

        def sound(self, pcm):
            """20 ms of 48 kHz stereo. Remembers when the friend last really spoke."""
            mono = np.frombuffer(pcm, np.int16).reshape(-1, 2).mean(axis=1)
            level = float(np.sqrt((mono ** 2).mean()))
            loud = level > max(260.0, self.floor * 3)
            if not loud:
                self.floor += (level - self.floor) * 0.05
            now = time.monotonic()
            with self.lock:
                if loud:
                    if now - self.spoke > QUIET:
                        self.began = now
                    self.spoke = now
                self.heard.append(mono.astype(np.int16))
                if not self.spoke:
                    del self.heard[:-25]        # keep half a second from before you start
                del self.heard[:-3000]          # and never more than a minute

        def talking(self):
            return time.monotonic() - self.spoke < QUIET

        def sentence(self):
            """What was said, once you have stopped talking. Otherwise None."""
            with self.lock:
                if not self.spoke or time.monotonic() - self.spoke < QUIET:
                    return None
                got, self.heard, self.spoke = self.heard, [], 0.0
            return np.concatenate(got) if got else None

        def forget(self):
            with self.lock:
                self.heard, self.spoke = [], 0.0

    return Line


# ------------------------------------------------------- voice <-> samples
def _voice(text):
    """Text -> 48 kHz stereo, whole 20 ms frames, ready to send."""
    import jarvis
    import local
    audio, err = jarvis.speak(text)
    if err:
        raise RuntimeError(err)
    raw = local.pcm(audio, 48000, 2).tobytes()
    return raw + bytes(-len(raw) % 3840)


def _understand(samples):
    """48 kHz mono samples -> text."""
    import wave

    import jarvis
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(48000)
        w.writeframes(samples.tobytes())
    text, err = jarvis.transcribe(out.getvalue(), "audio/wav")
    if err:
        raise RuntimeError(err)
    return text


# -------------------------------------------------------------- the call
async def _signed_in(job):
    """Sign in, run the job, always sign out again."""
    import discord
    client, up = discord.Client(), asyncio.Event()

    @client.event
    async def on_ready():
        up.set()

    run = asyncio.create_task(client.start(unprotect(config.S["discord_token"])))
    wait = asyncio.create_task(up.wait())
    try:
        await asyncio.wait({run, wait}, timeout=45, return_when=asyncio.FIRST_COMPLETED)
        if run.done():
            run.result()                        # raises what went wrong
        if not up.is_set():
            raise RuntimeError(SAY["nologin"])
        return await job(client)
    except discord.LoginFailure:
        raise RuntimeError(SAY["badtoken"]) from None
    finally:
        wait.cancel()
        await client.close()
        run.cancel()
        await asyncio.gather(run, wait, return_exceptions=True)


async def _friends(client):
    return [{"id": str(r.user.id), "name": r.user.display_name, "user": r.user.name}
            for r in client.friends]


def friends():
    """Who could be called. Doubles as the check that the token works."""
    if not _busy.acquire(blocking=False):
        return {"error": SAY["busy"]}
    try:
        return {"friends": asyncio.run(_signed_in(_friends))}
    except Exception as e:
        return {"error": config.error_text(e)}
    finally:
        _busy.release()


async def _speak(line, data):
    """Play it, but let the other side interrupt."""
    import discord
    line.forget()
    done = []
    line.play(discord.PCMAudio(io.BytesIO(data)), after=done.append)
    while not done:
        await asyncio.sleep(0.05)
        if line.talking() and line.spoke - line.began > 0.6:
            line.stop()
            return
    if done[0]:
        raise done[0]
    line.forget()


async def _conversation(line, there, stats):
    import jarvis
    start = last = time.monotonic()
    while there() and line.is_connected() and time.monotonic() - start < LONGEST:
        await asyncio.sleep(0.05)
        said = line.sentence()
        if said is None:
            if line.talking():
                last = time.monotonic()
            if time.monotonic() - last > ALONE:
                return await _speak(line, await asyncio.to_thread(_voice, SAY["quiet"]))
            continue
        text = await asyncio.to_thread(_understand, said)
        if text:
            out = await asyncio.to_thread(jarvis.ask, text, stats)
            answer = out.get("text") or SAY["trouble"]
            await _speak(line, await asyncio.to_thread(_voice, answer))
            if _bye.is_set():
                return
        last = time.monotonic()


async def _call(client, reason, stats):
    global _now
    import jarvis
    import local
    import share
    friend = next((r.user for r in client.friends if str(r.user.id) == str(config.S["discord_friend"])), None)
    if not friend:
        raise RuntimeError(SAY["nofriend"])
    dm = friend.dm_channel or await friend.create_dm()
    hour = time.localtime().tm_hour
    hello = SAY["morning" if 4 <= hour < 11 else "day" if hour < 18 else "evening"] + " " + reason
    opening = await asyncio.to_thread(_voice, hello)        # ready before it rings
    if config.BRAIN == "local":
        threading.Thread(target=local.warm, daemon=True).start()

    def there():
        return bool(dm.call and dm.call.voice_state_for(friend))

    _set(state="ringing")
    line = await dm.connect(cls=_line_class(), timeout=30, reconnect=False, ring=True)
    try:
        line.listen()
        rang, end = False, time.monotonic() + RING
        while not there() and time.monotonic() < end:
            ringing = bool(dm.call and friend in dm.call.ringing)
            if rang and not ringing:
                break                           # declined
            rang = rang or ringing
            await asyncio.sleep(0.2)
        if not there():
            try:
                if dm.call:
                    await dm.call.stop_ringing()
            finally:
                await dm.send(SAY["missed"].format(reason=reason))
            return "missed"
        end = time.monotonic() + KEYS
        while there() and not line.secure() and time.monotonic() < end:
            await asyncio.sleep(0.05)
        if there() and not line.secure():
            await dm.send(SAY["missed"].format(reason=reason))
            raise RuntimeError(SAY["nokeys"])
        _now = (asyncio.get_running_loop(), client, dm, line)
        share.result = None
        _set(state="talking")
        jarvis.reset()
        jarvis.history.append({"role": "user", "content": SAY["pickup"]})
        jarvis.history.append({"role": "assistant", "content": hello})
        await asyncio.sleep(1)                  # the phone needs a moment to open the sound
        await _speak(line, opening)
        await _conversation(line, there, stats)
        return "talked"
    finally:
        _now = None
        await share.stop()
        status["frames"], status["shared"] = dict(line.stats), share.result
        await line.disconnect(force=True)


def ring(reason, stats=None):
    """Call now. Blocks until the call is over; returns "talked", "missed" or raises."""
    if not _busy.acquire(blocking=False):
        raise RuntimeError(SAY["busy"])
    _bye.clear()
    _set(state="dialing", error="", result="", frames=None, shared=None)
    try:
        result = asyncio.run(_signed_in(lambda c: _call(c, reason, stats)))
        _set(result=result)
        return result
    except Exception as e:
        _set(error=config.error_text(e))
        raise
    finally:
        _note()
        _set(state="idle")
        _busy.release()


def _note():
    """How the last call went, to find faults: counts only, nothing that was said."""
    try:
        with open(os.path.join(config.HERE, "last-call.json"), "w", encoding="utf-8") as f:
            json.dump({"at": time.strftime("%Y-%m-%d %H:%M:%S"), "reached": status["state"], "result": status["result"],
                       "error": status["error"], "packets": status.get("frames"), "screen": status.get("shared")}, f)
    except OSError:
        pass


def ring_soon(reason, stats=None):
    def go():
        try:
            ring(reason, stats)
        except Exception:
            pass                                # the dashboard shows status["error"]
    if _busy.locked():
        return False
    threading.Thread(target=go, daemon=True).start()
    return True
