"""Settings and the bit of HTTP everything here shares.

Nothing is configured in this file. Everything lives in settings.json next to
it, written by the PC Dashboard app. Environment variables still win, so you can keep the keys out of any file:
    setx GROQ_API_KEY "..."      setx ELEVENLABS_API_KEY "..."

settings.json holds your personal keys. Never pass it on.
"""
import json
import os
import urllib.error
import urllib.request

import local

HERE = os.path.dirname(os.path.abspath(__file__))

SETTINGS_FILE = os.path.join(HERE, "settings.json")


def sources():
    return [SETTINGS_FILE] if os.path.exists(SETTINGS_FILE) else []


DEFAULTS = {
    "lang": "en",                        # what a fresh install starts in
    "groq_key": "",
    "elevenlabs_key": "",
    "voice": "JBFqnCBsd6RMkjVDRZzb",     # George - warm, British
    "voice_name": "George",
    "talk_button": "x2",                 # upper thumb button
    "talk_swallow": True,
    "cpu_alert": 70,
    # where each part runs: "local" is this PC, the others need a key
    "brain": "groq",
    "ears": "groq",
    "speech": "elevenlabs",
    # calls through Discord, see call.py. The token is encrypted for this Windows user
    "discord_token": "",
    "discord_friend": "",
    "call_plan": False,                  # also ring for events and to-dos
}


def load():
    """The settings merged over the defaults. Never raises."""
    data = dict(DEFAULTS)
    for path in sources():
        try:
            with open(path, encoding="utf-8") as f:
                data.update(json.load(f))
            break
        except Exception:
            continue
    return data


def _write(path, merged):
    """Write beside the target, prove it arrived, then swap it in.

    Never open the real file for writing first: opening it empties it, and if
    the write is then discarded - which is exactly what the folder protection
    does - the old settings are gone. This way a blocked write loses nothing.
    """
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    tmp = path + ".new"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(merged, f, indent=2, ensure_ascii=False)
    with open(tmp, encoding="utf-8") as f:
        json.load(f)                 # it really is on disk and readable
    os.replace(tmp, path)
    with open(path, encoding="utf-8") as f:
        json.load(f)                 # and the swap went through as well
    return path


def save(data):
    """Returns (settings, path)."""
    merged = load()
    merged.update(data)
    return merged, _write(SETTINGS_FILE, merged)


S = load()

GROQ_KEY = os.environ.get("GROQ_API_KEY") or S["groq_key"]
ELEVEN_KEY = os.environ.get("ELEVENLABS_API_KEY") or S["elevenlabs_key"]
LANG = (os.environ.get("JARVIS_LANG") or S["lang"]).lower()[:2]
ELEVEN_VOICE = os.environ.get("ELEVENLABS_VOICE") or S["voice"]
TALK_BUTTON = str(S["talk_button"]).lower()
TALK_SWALLOW = bool(S["talk_swallow"])
CPU_ALERT = int(S["cpu_alert"])
BRAIN, EARS, SPEECH = S["brain"], S["ears"], S["speech"]

GROQ_MODEL = os.environ.get("GROQ_MODEL", "openai/gpt-oss-120b")
ELEVEN_MODEL = os.environ.get("ELEVENLABS_MODEL", "eleven_multilingual_v2")
GROQ_URL = "https://api.groq.com/openai/v1/chat/completions"


def post(url, payload, headers, timeout=30):
    """POST and return the raw body. Groq sits behind Cloudflare, which rejects
    the default urllib user agent, so every call carries our own."""
    data = payload if isinstance(payload, bytes) else json.dumps(payload).encode()
    req = urllib.request.Request(url, data=data, method="POST",
                                 headers={"User-Agent": "MissionControl/1.0", **headers})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


def brain(payload, timeout=60):
    """One chat completion, here or at Groq - both speak the same format.
    Returns the message dict."""
    if BRAIN == "local":
        local.start_brain()
        raw = post(local.URL + "/v1/chat/completions",
                   {**payload, "model": local.MODEL, "reasoning_effort": "none",
                    "temperature": 0.1, "presence_penalty": 0},     # a small model makes things up above that
                   {"Content-Type": "application/json"}, 180)   # the first one loads the model
    else:
        raw = post(GROQ_URL, {**payload, "model": GROQ_MODEL, "reasoning_effort": "low"},
                   {"Authorization": "Bearer " + GROQ_KEY,
                    "Content-Type": "application/json"}, timeout)
    return json.loads(raw)["choices"][0]["message"]


def error_text(e):
    """Turn an exception into something short enough to say out loud."""
    if isinstance(e, urllib.error.HTTPError):
        try:
            body = json.loads(e.read())
            msg = body.get("error")
            msg = msg.get("message") if isinstance(msg, dict) else msg
            if isinstance(body.get("detail"), dict):
                msg = body["detail"].get("message") or msg
            return f"HTTP {e.code}: {msg or 'unknown error'}"
        except Exception:
            return f"HTTP {e.code}"
    return str(e) or e.__class__.__name__
