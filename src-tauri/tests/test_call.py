"""env python src-tauri/tests/test_call.py - the course of a call with a make-believe Discord:
picked up, declined, not answered, hung up. Does not go online."""
import asyncio, inspect, os, sys, time, types
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
import discord, numpy as np
import call, config, jarvis

# the parts of the library this relies on really exist
P = discord.calls.PrivateCall
for thing, names in ((P, "ringing voice_state_for stop_ringing"), (discord.DMChannel, "call recipient connect send"),
                     (discord.Client, "friends start close"), (discord.VoiceClient, "play stop is_connected disconnect secret_key send_audio_packet")):
    for n in names.split(): assert hasattr(thing, n), (thing, n)
assert "ring" in inspect.signature(discord.DMChannel.connect).parameters

import tempfile, json; config.HERE = tempfile.mkdtemp()
config.S.update(discord_token="00", discord_friend="42")
config.BRAIN = "groq"
call.RING, call.QUIET, call.KEYS = 1.2, 0.1, 0.4
call._line_class = lambda: None
said, asked = [], []
call._voice = lambda text: said.append(text) or b"\0" * 3840
call._understand = lambda s: s
jarvis.ask = lambda text, stats=None: asked.append(text) or (call.hang_up() and {"text": "Tschüss."} if "tschüss" in text else {"error": "x"} if text == "kaputt" else {"text": "Antwort"})

class Line:
    def __init__(self, dm, talk): self.dm, self.talk, self.spoke, self.began, self.stats, self.gone = dm, list(talk), 0, 0, {"ok": 1, "bad": 0}, False; self.asked = 0
    def listen(self): pass
    def forget(self): pass
    def talking(self): return False
    def secure(self): self.asked += 1; return self.dm.keys and self.asked > 3             # the keys take a moment
    def play(self, src, after): assert src.read() and self.secure(); asyncio.get_running_loop().call_later(0.05, after, self.dm.broken)
    def stop(self): pass
    def is_connected(self): return True
    def sentence(self):
        if not self.talk: self.dm.here = False; return None         # the friend hangs up
        return self.talk.pop(0)
    async def disconnect(self, force=False): self.gone = True

class DM:
    def __init__(self, friend, how, talk):
        self.friend, self.how, self.talk, self.sent, self.stopped, self.here = friend, how, talk, [], False, False
        self.recipient, self.call, self.keys, self.broken = friend, None, True, None
    async def connect(self, cls, timeout, reconnect, ring):
        assert ring
        self.start = time.monotonic(); self.line = Line(self, self.talk)
        dm = self
        class Call:
            @property
            def ringing(self): return [dm.friend] if not dm.here and not (dm.how == "no" and time.monotonic() - dm.start > 0.5) else []
            def voice_state_for(self, u):
                if dm.how == "yes" and not hasattr(dm, "picked") and time.monotonic() - dm.start > 0.4: dm.here = dm.picked = True
                return object() if dm.here else None
            async def stop_ringing(self): dm.stopped = True
        self.call = Call(); return self.line
    async def send(self, t): self.sent.append(t)

def run(how, talk=(), friends=True, **more):
    said.clear(), asked.clear(), call._bye.clear()
    friend = types.SimpleNamespace(id=42)
    dm = friend.dm_channel = DM(friend, how, talk); dm.__dict__.update(more); run.dm = dm
    client = types.SimpleNamespace(friends=[types.SimpleNamespace(user=friend)] if friends else [])
    t = time.monotonic(); r = asyncio.run(call._call(client, "Ihre Pizza ist fertig.", None))
    return r, dm, time.monotonic() - t

r, dm, _ = run("yes", ["Wie spät ist es", "", "kaputt", "tschüss", "zu spät"])
assert r == "talked" and said[0].endswith("Ihre Pizza ist fertig."), said         # the reason comes first
assert asked == ["Wie spät ist es", "kaputt", "tschüss"], asked                   # silence is not a question, and nothing after goodbye
assert said[1:] == ["Antwort", call.SAY["trouble"], "Tschüss."] and dm.line.gone and not dm.sent
assert jarvis.history[1]["content"].endswith("Ihre Pizza ist fertig.")            # he knows why he called
r, dm, _ = run("yes", ["hallo"]); assert r == "talked" and dm.line.gone           # friend hangs up
r, dm, s = run("no"); assert r == "missed" and s < 1.1 and dm.line.gone and "Pizza" in dm.sent[0], (r, s)     # declined
r, dm, s = run("never"); assert r == "missed" and s >= 1.2 and dm.stopped and dm.line.gone and len(dm.sent) == 1
# picked up but no sound possible: say so and leave the reason as text, never talk into nothing
for more, want in (({"keys": False}, call.SAY["nokeys"]), ({"broken": RuntimeError("no Opus")}, "no Opus")):
    try: run("yes", ["hallo"], **more); raise SystemExit("must fail")
    except RuntimeError as e: assert str(e) == want and run.dm.line.gone and not asked, e
    assert len(run.dm.sent) == ("keys" in more)
try: run("yes", friends=False); raise SystemExit("no friend must fail")
except RuntimeError as e: assert str(e) == call.SAY["nofriend"]

# ring(): errors end up in the status and the line is free again
config.S["discord_token"] = "zz"
try: call.ring("x"); raise SystemExit("bad token must fail")
except Exception: pass
assert call.status["state"] == "idle" and call.status["error"] and not call._busy.locked()
note = json.load(open(os.path.join(config.HERE, "last-call.json"))); assert note["reached"] == "dialing" and note["error"], note
# the token as the dashboard stores it can be read back
import ctypes
class B(ctypes.Structure): _fields_ = [("n", ctypes.c_uint32), ("p", ctypes.POINTER(ctypes.c_ubyte))]
raw = b"not-a-real-token.for-the-test"; buf = (ctypes.c_ubyte * len(raw)).from_buffer_copy(raw); o = B()
assert ctypes.WinDLL("crypt32").CryptProtectData(ctypes.byref(B(len(raw), buf)), None, None, None, None, 1, ctypes.byref(o))
assert call.unprotect(ctypes.string_at(o.p, o.n).hex()) == raw.decode()
print("calls: all fine")
