"""env python src-tauri/tests/test_secure.py - can both sides really hear each other?
Plays Discord's voice server and your phone with real end-to-end keys, but stays offline.
Needs need-calls.txt and, for this test only, the package cryptography."""
import asyncio, json, os, struct, sys, time, types
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
import davey, discord, nacl.secret, numpy as np
from cryptography.hazmat.primitives import hashes, serialization as ser
from cryptography.hazmat.primitives.asymmetric import ec
import call

ME, FRIEND, ROOM, KEY = 1111, 2222, 927310423890473011, bytes(range(32))
AUDIO, RATE = davey.MediaType.audio, 48000


def vec(b): return (bytes([len(b)]) if len(b) < 64 else struct.pack(">H", 0x4000 | len(b))) + b
def cut(b, i):
    """One length-prefixed field: where it ends, or None."""
    if i >= len(b): return None
    size = 1 << (b[i] >> 6)
    return i + size + (int.from_bytes(b[i:i + size], "big") & (1 << (8 * size - 2)) - 1)


class Server:
    """The part of Discord that lets people into the encrypted group (RFC 9420, external sender)."""
    def __init__(self):
        self.key = ec.generate_private_key(ec.SECP256R1())
        pub = self.key.public_key().public_bytes(ser.Encoding.X962, ser.PublicFormat.UncompressedPoint)
        self.sender = vec(pub) + b"\0\1" + vec(b"\0\1\1\0")

    def add(self, epoch, package):
        msg = b"\0\1\0\1" + vec(struct.pack(">Q", ROOM)) + struct.pack(">Q", epoch) + b"\2\0\0\0\0" + vec(b"") + b"\2\0\1" + package
        sign = self.key.sign(vec(b"MLS 1.0 FramedContentTBS") + vec(msg), ec.ECDSA(hashes.SHA256()))
        return vec(msg + vec(sign))

    @staticmethod
    def split(both):
        """commit + welcome -> the two parts; the welcome is suite 2 and two fields up to the end."""
        for i in range(len(both) - 1):
            a = cut(both, i + 2) if both[i:i + 2] == b"\0\2" else None
            if a and cut(both, a) == len(both): return both[:i], both[i:]
        raise AssertionError("no welcome")


class Pipe:
    """Stands in for the websocket and keeps what Jarvis sends."""
    def __init__(self): self.text, self.binary = [], []
    async def send_str(self, s): self.text.append(json.loads(s))
    async def send_bytes(self, b): self.binary.append(b)


def tone(vol, n):
    t = (np.arange(960) + n * 960) / RATE
    return np.repeat((np.sin(2 * np.pi * 440 * t) * vol).astype(np.int16), 2).tobytes()


async def talk(tid, damaged=False):
    """A call from picking up to both sides talking. tid 0 = Discord switches keys at once."""
    server, pipe, seq = Server(), Pipe(), 0
    loop = asyncio.get_running_loop()
    async def ws_connect(_url): return pipe
    core = types.SimpleNamespace(loop=loop, user=types.SimpleNamespace(id=ME), http=types.SimpleNamespace(ws_connect=ws_connect))
    client = types.SimpleNamespace(_connection=core, loop=loop, user=core.user, http=core.http)
    room = types.SimpleNamespace(id=ROOM, recipient=types.SimpleNamespace(id=FRIEND), guild=None)
    line = call._line_class()(client, room)
    state = line._connection
    state.endpoint, state.session_id, state.token, state.ssrc, state.server_id = "x", "x", "x", 7, ROOM
    ws = state.ws = await state._connect_websocket(False)
    wire = []; state.send_packet = lambda p: wire.append(bytes(p))
    line.encoder = discord.opus.Encoder()               # play() does this in a real call

    async def binary(op, data):
        nonlocal seq; seq += 1
        await ws.received_binary_message(struct.pack(">HB", seq, op) + data)

    await ws.received_message({"op": 4, "d": {"mode": line.supported_modes[0], "secret_key": list(KEY), "dave_protocol_version": 1}})
    await binary(25, server.sender)

    phone = davey.DaveSession(1, FRIEND, ROOM); phone.set_external_sender(server.sender)
    await binary(27, b"\0" + server.add(0, phone.get_serialized_key_package()))
    commit, welcome = server.split(pipe.binary[-1][1:])
    assert pipe.binary[-1][0] == 28
    if damaged:                                         # ask for a fresh start instead of dying
        before = len(pipe.binary)
        await binary(29, struct.pack(">H", tid) + commit[:-9])
        assert pipe.text[-1] == {"op": 31, "d": {"transition_id": tid}} and [b[0] for b in pipe.binary[before:]] == [26]
        assert not line.secure()
        return line
    phone.process_welcome(welcome); phone.prepare_transition(tid, 1)
    await binary(29, struct.pack(">H", tid) + commit)
    if tid:
        assert pipe.text[-1] == {"op": 23, "d": {"transition_id": tid}}, pipe.text[-1]
        if hasattr(line, "secure"):
            assert not line.secure(); line.send_audio_packet(tone(8000, 0)); assert not wire, "nothing leaves without the key"
        phone.execute_transition(tid)
        await ws.received_message({"op": 22, "d": {"transition_id": tid}})

    # Jarvis -> phone
    ear, loud = discord.opus.Decoder(), 0
    for n in range(50): line.send_audio_packet(tone(8000, n))
    assert len(wire) == 50, len(wire)
    for p in wire:
        body = nacl.secret.Aead(KEY).decrypt(p[12:-4], p[:12], p[-4:] + bytes(20))
        assert body[-2:] == b"\xfa\xfa", "Jarvis' voice is sent WITHOUT the end-to-end key, the phone throws it away"
        pcm = np.frombuffer(ear.decode(phone.decrypt(ME, AUDIO, body)), np.int16)
        loud += np.sqrt((pcm.astype(float) ** 2).mean()) > 2000
    assert loud > 45, loud

    # the same through the real player, the way he speaks in a call
    wire.clear(); state.state = discord.voice_state.ConnectionFlowState.connected
    await call._speak(line, b"".join(tone(8000, n) for n in range(25)))
    got = [phone.decrypt(ME, AUDIO, nacl.secret.Aead(KEY).decrypt(p[12:-4], p[:12], p[-4:] + bytes(20))) for p in wire]
    assert len([g for g in got if len(g) > 10]) >= 25, [len(g) for g in got]

    # phone -> Jarvis
    mouth = discord.opus.Encoder()
    await ws.received_message({"op": 5, "d": {"ssrc": 9, "user_id": str(FRIEND), "speaking": 1}})
    for n in range(50):
        head = struct.pack(">BBHII", 0x80, 120, n + 1, n * 960, 9); nonce = struct.pack(">I", n)
        body = phone.encrypt_opus(mouth.encode(tone(8000, n), 960)); assert body[-2:] == b"\xfa\xfa"
        line._packet(head + nacl.secret.Aead(KEY).encrypt(body, head, nonce + bytes(20)).ciphertext + nonce)
    assert line.stats["ok"] == 50 and line.talking(), line.stats
    return line


async def main():
    for tid in (0, 5):
        line = await talk(tid)
        print("transition %d: phone hears Jarvis, Jarvis hears the phone" % tid, line.stats)

    await talk(5, damaged=True)

if __name__ == "__main__":
    asyncio.run(main())
    print("secure line: all fine")
