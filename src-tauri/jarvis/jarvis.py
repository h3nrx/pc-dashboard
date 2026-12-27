"""Jarvis - voice agent backend for Mission Control.

Brain:  Groq, or a small model on this PC
Voice:  ElevenLabs, or Piper on this PC
Ears:   Whisper at Groq, or on this PC
Hands:  actions.py
On this PC:                 local.py
Keys and model names:       config.py

Pick another voice with:  python jarvis.py --voices
"""
import json
import re
import sys
import time
import urllib.request

import actions
import call
import config
import eyes
import later
import local
import plain
import spoken
import texts
from config import ELEVEN_KEY, ELEVEN_MODEL, ELEVEN_VOICE, GROQ_KEY

ELEVEN_URL = "https://api.elevenlabs.io/v1/text-to-speech/"
W = texts.pick(texts.WORDS, config.LANG)        # the wording for this language

PERSONA = texts.pick(texts.PERSONA, config.LANG)

MAX_TURNS = 12          # questions kept in memory, with what was done for them
MAX_CHARS = 7000        # and not more than this, the model has room for 8192 tokens in all
history = []            # plain chat messages, tool calls included, so "nochmal" has something to refer to


def reset():
    history.clear()


def _trim():
    """Whole questions go, never half of one: a tool result without its call is an error."""
    starts = [i for i, m in enumerate(history) if m["role"] == "user"]
    size = lambda i: sum(len(str(m.get("content") or "")) + len(str(m.get("tool_calls") or "")) for m in history[i:])
    keep = next((i for i in starts[-MAX_TURNS:] if size(i) <= MAX_CHARS), starts[-1] if starts else 0)
    del history[:keep]


# ----------------------------------------------------------------- helpers
_request, _error_text = config.post, config.error_text


def context(stats):
    """One compact block of live machine state for the system prompt."""
    if not stats:
        return ""
    cpu, gpu, ram = stats.get("cpu", {}), stats.get("gpu", {}), stats.get("ram", {})
    gb = lambda b: round((b or 0) / 1073741824, 1)
    bits = [f"CPU {cpu.get('name') or '?'}: {round(cpu.get('load') or 0)}% {W['load']}"]
    if cpu.get("temp") is not None:
        bits.append(f"{round(cpu['temp'])} {W['deg']}")
    if cpu.get("ghz") is not None:
        bits.append(f"{cpu['ghz']} {W['ghz']}")
    if gpu.get("load") is not None:
        g = f"GPU {gpu.get('name') or '?'}: {round(gpu['load'])}% {W['load']}"
        if gpu.get("temp") is not None:
            g += f", {round(gpu['temp'])} {W['deg']}"
        bits.append(g)
    bits.append(f"RAM: {gb(ram.get('used'))} / {gb(ram.get('total'))} {W['gb']} {W['used']} "
                f"({round(ram.get('percent') or 0)}%), "
                f"{gb((ram.get('total') or 0) - (ram.get('used') or 0))} {W['gb']} {W['free']}")
    for d in stats.get("disks", [])[:4]:
        bits.append(f"{W['drive']} {d['name']}: {round(d['percent'])}% {W['full']}, "
                    f"{gb(d['total'] - d['used'])} {W['gb']} {W['free']}")
    top = ", ".join(f"{t['name']} {t['cpu']}%" for t in (stats.get("top") or [])[:5])
    if top:
        bits.append(f"{W['top']}: " + top)
    u = stats.get("uptime") or 0
    bits.append(f"{W['uptime']}: {u // 86400} {W['days']} {u % 86400 // 3600} {W['hours']} "
                f"{u % 3600 // 60} {W['mins']}")
    return f"{W['head']}:\n- " + "\n- ".join(bits)


# ------------------------------------------------------------------- brain
MAX_STEPS = 5           # tool rounds per question, so he cannot loop forever


def _complete(messages, use=True):
    payload = {"messages": messages, "temperature": 0.5, "max_completion_tokens": 500}
    if use:
        payload.update(tools=actions.tools(), tool_choice="auto")
    return config.brain(payload)


def _live(stats):
    """What changes from one question to the next. At the end of the prompt, so the rest can stay cached."""
    out = [W["now"].format(day=W["week"][time.localtime().tm_wday], t=time.localtime())]
    if call.ready():            # said outright, or a small model makes some up
        out.append(W["calls"] + (", ".join(time.strftime("%d.%m. %H:%M ", time.localtime(c["at"])) + c["reason"]
                                           for c in later.all()[:5]) or W["none"]))
        out.append(W["oncall" if call.active() else "nocall"])
    try:
        out.append(W["windows"] + "\n" + eyes.overview())
    except Exception:
        pass                    # he can answer without
    out.append(context(stats))
    return W["live"] + "\n" + "\n".join(x for x in out if x)


# "Ich habe Discord gestartet", "Der Ton ist jetzt aus", "Ich rufe Sie an"
_CLAIM = re.compile(
    r"\b(habe|wurde|wurden|ist|sind)\b[^.?!]{0,70}\b(ge(oe|ö)ffnet|gestartet|geschlossen|angeklickt|geklickt|getippt|gedr(ue|ü)ckt|"
    r"eingegeben|gesperrt|minimiert|pausiert|gestoppt|gesprungen|geteilt|geplant|gel(oe|ö)scht|angehalten|umgeschaltet|eingestellt|"
    r"lauter gestellt|leiser gestellt|aufgerufen|abgebrochen|storniert|kopiert|eingef(ue|ü)gt|gesendet|verschickt)\b|"
    r"\bich (rufe Sie (jetzt|in|um|gleich)|(oe|ö)ffne|starte|schlie(ss|ß)e|klicke|tippe|sperre|minimiere|pausiere|stoppe|teile)\b|"
    r"\bI(\'ve| have) (opened|started|closed|clicked|typed|pressed|locked|paused|stopped|shared|deleted|sent)\b|"
    r"\bI am (opening|starting|closing|calling|sharing)\b", re.I)
_NEGATED = re.compile(r"\b(nicht|kein\w*|leider|konnte|fehl\w*|not|cannot|no|unable|sorry|failed)\b", re.I)


def _before():
    """What the user said last, and the one tool that ran for it."""
    said = [i for i, m in enumerate(history) if m["role"] == "user"]
    if not said:
        return "", None
    used = [c["function"] for m in history[said[-1]:] for c in m.get("tool_calls") or []]
    last = None
    if len(used) == 1:
        try:
            last = used[0]["name"], json.loads(used[0]["arguments"])
        except ValueError:
            pass
    return history[said[-1]]["content"], last


def _remember(text, steps, reply):
    history.append({"role": "user", "content": text})
    for m in steps:
        if m["role"] == "tool" and len(m["content"]) > 400:
            m = {**m, "content": m["content"][:400] + "..."}
        history.append(m)
    history.append({"role": "assistant", "content": reply})
    _trim()


def _do(name, args, text, before, done):
    """Run one tool the way the user meant it. Returns its result."""
    name, args, wrong = actions.repair(name, args)
    if name == "call_me" and not wrong:
        args = plain.fix_call(args, text)
    elif name == "volume" and not wrong:
        args = plain.fix_volume(args, text)
    elif "screen" in actions.takes(name) and not wrong:
        args = plain.fix_screen(args, text, name == "share_screen", before, (_before()[1] or ("", {}))[1])
    if wrong:
        out = {"ok": False, "result": wrong}
    elif not plain.asked(name, args, text, before):
        out = {"ok": False, "result": actions.t("unasked")}
        done.append({"tool": name, "args": args, "ran": False, **out})
        return name, args, out
    else:
        out = actions.run(name, args)
    out = {"ok": bool(out.get("ok")), "result": str(out.get("result", ""))}
    done.append({"tool": name, "args": args, "ran": not wrong, **out})
    return name, args, out


def _quick(text):
    """The few commands nobody needs to think about. None = ask the model."""
    before, last = _before()
    hit = plain.quick(text, call.active(), call.ready(), last)
    if not hit:
        return None
    tool, args = hit
    if tool in ("clock", "cancall"):
        reply = W[tool].format(t=time.localtime())
        _remember(text, [], reply)
        return {"text": reply, "actions": []}
    out = actions.run(tool, args)
    reply = _promise(out["result"]) if tool == "call_me" and out["ok"] else W.get({"call_me": "ring", "hang_up": "bye"}.get(tool) or args.get("action"), W["ok"]) if out["ok"] else out["result"]
    _remember(text, _steps([(tool, args, out)]), reply)
    return {"text": reply, "actions": [{"tool": tool, "args": args, "ok": out["ok"], "result": out["result"]}]}


def _filled(messages, note, schema):
    """An answer that has to fit this form. The rest of the prompt stays the same, so it is quick."""
    msg = config.brain({"messages": messages + [{"role": "user", "content": note}], "tools": actions.tools(),
                        "max_completion_tokens": 300, "response_format": {
                            "type": "json_schema", "json_schema": {"name": "answer", "schema": schema}}})
    try:
        out = json.loads(msg.get("content") or "")
    except ValueError:
        return {}
    return out if isinstance(out, dict) else {}


def _skipped(messages, text, more=False):
    """A small model likes to say "done" without doing anything. Asked to pick from a list it knows very well
    what was wanted. Returns (tool, args) or None."""
    if config.BRAIN != "local":
        return None
    what = plain.clicks(text)
    if what and not more:
        return "click_on", {"what": what}
    spec = {x["function"]["name"]: x["function"]["parameters"] for x in actions.tools()}
    tool = "look_at_screen" if plain.reads(text) and not more else "call_me" if plain.rings(text) and call.ready() and not more else _filled(messages, W["more" if more else "which"].format(t=text), {
        "type": "object", "required": ["tool"],
        "properties": {"tool": {"type": "string", "enum": ["none"] + [n for n in spec if n != "lock_pc"]}}}).get("tool")
    if tool not in spec:
        return None
    if not spec[tool]["properties"]:
        return tool, {}
    args = _filled(messages, W["fill"].format(t=text, n=tool), spec[tool])
    return tool, {k: v for k, v in args.items() if v != tool}       # it sometimes writes the tool's own name there


_count = 0


def _steps(ran, content=""):
    """One round of tools as chat messages."""
    global _count
    calls, results = [], []
    for name, args, out in ran:
        _count += 1
        calls.append({"id": f"call_{_count}", "type": "function",
                      "function": {"name": name, "arguments": json.dumps(args, ensure_ascii=False)}})
        results.append({"role": "tool", "tool_call_id": f"call_{_count}", "content": json.dumps(out, ensure_ascii=False)})
    return [{"role": "assistant", "content": content or "", "tool_calls": calls}] + results


def _examples():
    out = []
    for said, ran, reply in texts.pick(texts.EXAMPLES, config.LANG):
        out.append({"role": "user", "content": said})
        for name, args, result in ran:
            out += _steps([(name, args, {"ok": True, "result": result})])
        out.append({"role": "assistant", "content": reply})
    return out


EXAMPLES = _examples()


def ask(text, stats=None):
    """Answer one spoken line, using tools when it needs them.

    Returns {"text": ..., "actions": [...]} or {"error": ...}.
    """
    text = (text or "").strip()
    if not text:
        return {"error": W["empty"]}
    fast = _quick(text)
    if fast:
        return fast
    if config.BRAIN != "local" and not GROQ_KEY:
        return {"error": W["nokey"]}

    head = [{"role": "system", "content": PERSONA + "\n" + _live(stats) + "\n\n" + W["examples"]},
            *EXAMPLES, *history, {"role": "user", "content": text}]
    before, _ = _before()
    steps, done, seen, hinted, checked, reply = [], [], {}, False, False, ""
    try:
        for n in range(MAX_STEPS + 1):
            again = any(v > 1 for v in seen.values())
            msg = _complete(head + steps, use=n < MAX_STEPS and not again)
            calls = (msg.get("tool_calls") or [])[:MAX_STEPS]
            if calls:
                ran = []
                for c in calls:
                    fn = c["function"]
                    key = fn["name"] + str(fn.get("arguments"))
                    if key in seen and n:           # the same thing again: that is a loop, not a wish
                        seen[key] += 1
                        ran.append((fn["name"], {}, {"ok": True, "result": actions.t("twice", r=done[-1]["result"])}))
                        continue
                    seen[key] = 1
                    ran.append(_do(fn["name"], fn.get("arguments"), text, before, done))
                steps += _steps(ran, msg.get("content"))
                continue
            reply = (msg.get("content") or "").strip()
            ok = [d for d in done if d["ok"]]
            more = len(done) == 1 and bool(ok) and plain.several(text)
            if not checked and (not done or more):
                checked = True
                hit = _skipped(head + steps, text, more)
                key = hit and hit[0] + json.dumps(hit[1], ensure_ascii=False)
                if hit and not (done and hit[0] == done[0]["tool"]):
                    seen[key] = 1
                    steps += _steps([_do(*hit, text, before, done)])
                    continue
            if hinted or not reply or _NEGATED.search(reply):
                break
            if not ok and _CLAIM.search(reply):     # says so, but nothing happened
                hinted = True
                steps = steps + [{"role": "assistant", "content": reply},
                                 {"role": "user", "content": W["failed" if done else "noproof"]}]
                continue
            break
    except Exception as e:
        return {"error": ("Ollama: " if config.BRAIN == "local" else "Groq: ") + _error_text(e),
                "actions": _shown(done)}

    if hinted:                          # the hint is not part of the conversation
        steps = [m for i, m in enumerate(steps) if not (
            m["role"] == "user" or m["role"] == "assistant" and not m.get("tool_calls"))]
    did = [d for d in done if d["ran"]]
    if len(did) == 1 and did[0]["tool"] == "call_me" and did[0]["ok"] and did[0]["args"].get("reason"):
        reply = _promise(did[0]["result"])          # what the call is about belongs in the call
    if not reply:
        reply = done[-1]["result"] if did else W["stuck"]
    _remember(text, steps, reply)
    return {"text": reply, "actions": _shown(done)}


def _shown(done):
    return [{k: d[k] for k in ("tool", "args", "ok", "result")} for d in done if d["ran"]]


def _promise(result):
    m = re.search(r"((?:\d+\.\d+\. )?)(\d\d?:\d\d)", result)
    return W["ringat"].format(d=(W["on"] + m[1]) if m[1] else "", t=m[2]) if m else W["ring"]


# ------------------------------------------------------------------- voice
def speak(text):
    """Text to mp3 or wav. Returns (audio_bytes, None) or (None, error_text)."""
    text = (text or "").strip()
    if not text:
        return None, W["notext"]
    text = spoken.spoken(text, config.LANG)     # clock times, dates and units as words
    if config.SPEECH == "local":
        try:
            return local.say(text[:2500], config.LANG), None
        except Exception as e:
            return None, "Piper: " + _error_text(e)
    if not ELEVEN_KEY:
        return None, W["novoicekey"]
    payload = json.dumps({
        "text": text[:2500],
        "model_id": ELEVEN_MODEL,
        "voice_settings": {"stability": 0.45, "similarity_boost": 0.8, "style": 0.0},
    }).encode()
    url = f"{ELEVEN_URL}{ELEVEN_VOICE}?output_format=mp3_44100_128"
    try:
        return _request(url, payload,
                        {"xi-api-key": ELEVEN_KEY,
                         "Content-Type": "application/json",
                         "Accept": "audio/mpeg"}, 40), None
    except Exception as e:
        return None, "ElevenLabs: " + _error_text(e)


def transcribe(audio, mime="audio/webm"):
    """Speech to text with Whisper, here or at Groq (same Groq key). Used by the PC
    Dashboard app, whose WebView has no built-in speech recognition. Returns (text, error)."""
    if not audio:
        return None, W["empty"]
    if config.EARS == "local":
        try:
            return local.hear(local.pcm(audio, 16000), config.LANG), None
        except Exception as e:
            return None, "Whisper: " + _error_text(e)
    if not GROQ_KEY:
        return None, W["nokey"]
    ext = "ogg" if "ogg" in (mime or "") else "wav" if "wav" in (mime or "") else "webm"
    boundary = "----pcdash" + str(abs(hash(audio[:64])))
    parts = []
    for k, v in (("model", "whisper-large-v3-turbo"), ("language", config.LANG),
                 ("response_format", "json")):
        parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode())
    parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="talk.{ext}"\r\n'
                 f'Content-Type: {mime or "audio/webm"}\r\n\r\n'.encode() + audio + b"\r\n")
    parts.append(f"--{boundary}--\r\n".encode())
    try:
        raw = _request("https://api.groq.com/openai/v1/audio/transcriptions", b"".join(parts),
                       {"Authorization": "Bearer " + GROQ_KEY,
                        "Content-Type": "multipart/form-data; boundary=" + boundary}, 40)
        return (json.loads(raw).get("text") or "").strip(), None
    except Exception as e:
        return None, "Groq Whisper: " + _error_text(e)


def voices():
    """All voices on the ElevenLabs account, for picking ELEVEN_VOICE."""
    try:
        req = urllib.request.Request("https://api.elevenlabs.io/v1/voices",
                                     headers={"xi-api-key": ELEVEN_KEY,
                                              "User-Agent": "MissionControl/1.0"})
        with urllib.request.urlopen(req, timeout=15) as r:
            data = json.load(r)
        return {"voices": [{"id": v["voice_id"], "name": v.get("name"),
                            "labels": v.get("labels", {})}
                           for v in data.get("voices", [])],
                "current": ELEVEN_VOICE}
    except Exception as e:
        return {"error": "ElevenLabs: " + _error_text(e)}


if __name__ == "__main__":
    if "--voices" in sys.argv:
        v = voices()
        if "error" in v:
            print(v["error"])
        else:
            print(f"Aktuelle Stimme: {v['current']}\n")
            for x in v["voices"]:
                print(f'{x["id"]}  {x["name"]:<22} {x["labels"]}')
        sys.exit()
    print("Gehirn:", local.MODEL if config.BRAIN == "local" else config.GROQ_MODEL)
    print(ask(" ".join(sys.argv[1:]) or "Melde dich kurz, Jarvis."))
    audio, err = speak("Systeme bereit, Sir.")
    print("TTS:", err or f"{len(audio)} Bytes mp3 OK")
