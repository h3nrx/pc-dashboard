"""Brain, ears and voice that run on this PC - no key, no limits, nothing leaves it.

Brain:  Ollama with a small Qwen model. A private copy on its own port, so it never
        gets in the way of an Ollama the user installed themselves.
Ears:   faster-whisper on the processor
Voice:  Piper

Each part is downloaded from the dashboard (Set up Jarvis) and only takes up memory
while it is in use: five quiet minutes and it is unloaded again.
"""
import ctypes
import io
import json
import os
import subprocess
import threading
import time
import urllib.request
import wave
from ctypes import wintypes

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS = os.environ.get("JARVIS_PARTS") or os.path.join(HERE, "local")
OLLAMA = os.path.join(PARTS, "ollama", "ollama.exe")
OLLAMA_MODELS = os.path.join(PARTS, "models")
PORT = 11435                    # Ollama's own default is 11434
URL = f"http://127.0.0.1:{PORT}"
MODEL = "qwen3.5:4b"
EARS = os.path.join(PARTS, "ears")
VOICES = os.path.join(PARTS, "voices")
VOICE = {"de": "de_DE-thorsten-high", "en": "en_GB-alan-medium"}
# words the small model gets wrong without a hint
HINTS = {"de": "Jarvis, PC, Discord, Spotify, Grafikkarte, Prozessor, Arbeitsspeicher, Laufwerk C, Laufwerk D",
         "en": "Jarvis, PC, Discord, Spotify, graphics card, processor, memory, drive C, drive D"}
IDLE = 300                      # seconds until a part is unloaded
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def voice_file(lang):
    return os.path.join(VOICES, VOICE.get(lang, VOICE["en"]) + ".onnx")


# ------------------------------------------------- children die with Jarvis
class _Limits(ctypes.Structure):
    _fields_ = [("time", ctypes.c_int64 * 2), ("flags", wintypes.DWORD),
                ("sizes", ctypes.c_size_t * 2), ("active", wintypes.DWORD),
                ("affinity", ctypes.c_size_t), ("priority", wintypes.DWORD),
                ("scheduling", wintypes.DWORD), ("io", ctypes.c_uint64 * 6),
                ("memory", ctypes.c_size_t * 4)]


_job = None


def _tie(proc):
    """Put a child into a job that Windows closes together with this process. The
    dashboard ends Jarvis hard, so there is no chance to clean up on the way out."""
    global _job
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.CreateJobObjectW.restype = wintypes.HANDLE
    k.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
    k.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    if _job is None:
        job, lim = k.CreateJobObjectW(None, None), _Limits(flags=0x2000)    # KILL_ON_JOB_CLOSE
        if not job or not k.SetInformationJobObject(job, 9, ctypes.byref(lim), ctypes.sizeof(lim)):
            raise OSError(ctypes.get_last_error(), "job object")
        _job = job
    if not k.AssignProcessToJobObject(_job, int(proc._handle)):
        raise OSError(ctypes.get_last_error(), "job object")


# ------------------------------------------------------------------- brain
_brain_lock = threading.Lock()
_brain = None


def brain_up(timeout=0.5):
    try:
        with urllib.request.urlopen(URL + "/api/version", timeout=timeout) as r:
            return r.status == 200
    except Exception:
        return False


def start_brain():
    global _brain
    with _brain_lock:
        if brain_up():
            return
        if not os.path.exists(OLLAMA):
            raise RuntimeError("Ollama is not downloaded yet")
        env = dict(os.environ, OLLAMA_HOST=f"127.0.0.1:{PORT}", OLLAMA_MODELS=OLLAMA_MODELS,
                   OLLAMA_KEEP_ALIVE=f"{IDLE}s", OLLAMA_CONTEXT_LENGTH="8192",
                   OLLAMA_NUM_PARALLEL="1", OLLAMA_MAX_LOADED_MODELS="1",
                   OLLAMA_FLASH_ATTENTION="1", OLLAMA_NO_CLOUD="1")
        _brain = subprocess.Popen([OLLAMA, "serve"], env=env, creationflags=NO_WINDOW,
                                  stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL)
        try:
            _tie(_brain)
        except OSError:
            _brain.kill()
            raise
        for _ in range(100):
            if brain_up():
                return
            if _brain.poll() is not None:
                break
            time.sleep(0.2)
        raise RuntimeError("Ollama did not start")


def has_model():
    """Looks at the disk, so asking does not start Ollama."""
    name, tag = MODEL.split(":")
    return os.path.exists(os.path.join(OLLAMA_MODELS, "manifests", "registry.ollama.ai",
                                       "library", name, tag))


def warm():
    """Load the model while the user is still talking."""
    try:
        start_brain()
        req = urllib.request.Request(URL + "/api/generate", method="POST",
                                     data=json.dumps({"model": MODEL}).encode())
        urllib.request.urlopen(req, timeout=60).read()
    except Exception:
        pass                    # the question itself reports what is wrong


# -------------------------------------------------- loaded only while in use
class Lazy:
    """Holds something big, loads it on first use, drops it after IDLE quiet seconds."""

    def __init__(self, load):
        self._load, self._have, self._used = load, None, 0.0
        self._lock = threading.RLock()

    def __enter__(self):
        self._lock.acquire()
        try:
            if self._have is None:
                self._have = self._load()
                threading.Thread(target=self._watch, daemon=True).start()
        except BaseException:
            self._lock.release()
            raise
        return self._have

    def __exit__(self, *_):
        self._used = time.monotonic()
        self._lock.release()

    def _watch(self):
        self._used = time.monotonic()
        while True:
            time.sleep(min(IDLE, 10))
            with self._lock:
                if time.monotonic() - self._used >= IDLE:
                    self._have = None
                    return

    @property
    def loaded(self):
        return self._have is not None


# -------------------------------------------------------------------- ears
def _load_ears():
    from faster_whisper import WhisperModel
    return WhisperModel(EARS, device="cpu", compute_type="int8",
                        cpu_threads=max(2, min(6, (os.cpu_count() or 4) // 2)))


ears = Lazy(_load_ears)


def pcm(audio, rate, channels=1):
    """Any recording (webm, mp3, wav) -> 16 bit samples in the wanted rate, as numpy array."""
    import av
    import numpy as np
    out = []
    with av.open(io.BytesIO(audio)) as c:
        r = av.AudioResampler("s16", "stereo" if channels == 2 else "mono", rate)
        for f in c.decode(audio=0):
            out += [x.to_ndarray()[0] for x in r.resample(f)]
        out += [x.to_ndarray()[0] for x in r.resample(None)]
    return np.concatenate(out) if out else np.zeros(0, np.int16)


def hear(samples, lang):
    """16 kHz mono samples -> text."""
    import numpy as np
    with ears as model:
        seg, _ = model.transcribe(samples.astype(np.float32) / 32768, language=lang, beam_size=5,
                                  vad_filter=True, condition_on_previous_text=False,
                                  hotwords=HINTS.get(lang, HINTS["en"]))
        return " ".join(s.text.strip() for s in seg).strip()


# ------------------------------------------------------------------- voice
_voices = {}


def _load_voice(path):
    try:
        from piper_tts import PiperVoice
    except ImportError:
        from piper import PiperVoice
    return PiperVoice.load(path)


def say(text, lang):
    """Text -> wav bytes."""
    path = voice_file(lang)
    if not os.path.exists(path):
        raise RuntimeError("The voice is not downloaded yet")
    with _voices.setdefault(path, Lazy(lambda: _load_voice(path))) as voice:
        out = io.BytesIO()
        with wave.open(out, "wb") as w:
            voice.synthesize_wav(text, w)
        return out.getvalue()


# ----------------------------------------------------- called by the dashboard
def pull():
    """Download the model through Ollama, which checks it itself. Prints the percentage."""
    start_brain()
    req = urllib.request.Request(URL + "/api/pull", method="POST",
                                 data=json.dumps({"model": MODEL}).encode())
    last, done = -1, {}
    with urllib.request.urlopen(req, timeout=120) as r:
        for line in r:
            m = json.loads(line)
            if m.get("error"):
                raise RuntimeError(m["error"])
            if m.get("total"):
                done[m["digest"]] = (m.get("completed", 0), m["total"])
                now = sum(a for a, _ in done.values()) * 100 // sum(b for _, b in done.values())
                if now > last:
                    last = now
                    print(min(now, 99), flush=True)
    if not has_model():
        raise RuntimeError("The model did not arrive")
    # the very first start is slow, so it happens here and not with the first question
    req = urllib.request.Request(URL + "/api/generate", method="POST",
                                 data=json.dumps({"model": MODEL}).encode())
    urllib.request.urlopen(req, timeout=300).read()


if __name__ == "__main__":
    pull()
