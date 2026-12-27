"""python src-tauri/tests/test_brain.py - what Jarvis does with a sentence, with a made-up model and made-up hands:
nothing on the PC is touched and no model is needed."""
import json, os, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
os.environ["JARVIS_LANG"] = "de"
import config
config.BRAIN, config.LANG = "local", "de"
import actions, call, eyes, jarvis, plain

eyes.screens = lambda: [(0, 0, 1920, 1080), (1920, -638, 1080, 1920)]
eyes.overview = lambda: "Screen 1: main screen"
jarvis._live = lambda stats: ""
call.ready = lambda: True
ran, script, notes = [], [], []
actions.RUN = {n: (lambda n: lambda **a: (ran.append((n, a)), {"ok": True, "result": "ok"})[1])(n) for n in actions.RUN}


def model(payload, timeout=60):
    notes.append("form" if payload.get("response_format") else "chat")
    out = script.pop(0)
    if isinstance(out, str):
        return {"content": out}
    if "form" in out:
        return {"content": json.dumps(out["form"])}
    return {"content": "", "tool_calls": [{"id": "1", "function": {"name": n, "arguments": json.dumps(a)}} for n, a in out["do"]]}


config.brain = model


def say(text, *answers, fresh=True):
    if fresh:
        jarvis.reset()
    ran.clear(), notes.clear()
    script[:] = answers
    out = jarvis.ask(text)
    assert not script, ("answers left over", text, script)
    assert "error" not in out, (text, out)
    return out["text"]


# short commands never reach the model
say("mach mal lauter"); assert ran == [("volume", {"action": "up"})], ran
say("ruf mich jetzt an"); assert ran == [("call_me", {})], ran
say("klick"); assert ran == [("mouse_click", {})], ran
say("skip mal"); say("ne wieder zurück", fresh=False); assert ran == [("media", {"action": "prev"})], ran

# "done" without doing anything: he has to pick from the list, then it really happens
assert say("starte steam", "Steam ist gestartet.", {"form": {"tool": "open_app"}}, {"form": {"name": "steam"}}, "Steam laeuft.") == "Steam laeuft."
assert ran == [("open_app", {"name": "steam"})] and notes == ["chat", "form", "form", "chat"], (ran, notes)
# only talking stays talking, and "none" is believed
assert say("ich hol mir was zu essen", "Guten Appetit.", {"form": {"tool": "none"}}) == "Guten Appetit." and not ran
# he may never lock the PC on his own, not even through the list
say("ich geh gleich schlafen", {"do": [("lock_pc", {})]}, "Gute Nacht."); assert not ran, ran
say("sperr den pc nicht", {"do": [("lock_pc", {})]}, "Gut."); assert not ran, ran
say("mach nicht lauter", {"do": [("volume", {"action": "up"})]}, "Gut."); assert not ran, ran
# the second half of a sentence is not forgotten
say("mach spotify auf und schreib hallo welt", {"do": [("open_app", {"name": "spotify"})]}, "Fertig.", {"form": {"tool": "type_text"}},
    {"form": {"text": "hallo welt"}}, "Beides erledigt.")
assert [r[0] for r in ran] == ["open_app", "type_text"], ran

# which screen: the user's words win over the model's
for text, wrong, right in (("zeig mir den hochkanten bildschirm", "1", "2"), ("teil den hauptmonitor", "2", "1"),
                           ("nicht den hochkanten den anderen", "2", "1"), ("teil den zweiten monitor", "1", "2")):
    assert plain.fix_screen({"screen": wrong}, text, True)["screen"] == right, text
assert plain.fix_screen({}, "nein den anderen", False, "was ist auf dem hochkanten monitor")["screen"] == "1"
assert plain.fix_screen({}, "nein den anderen", False, "", {"screen": "1"})["screen"] == "2"
assert plain.fix_screen({"what": "ok"}, "klick auf den zweiten button") == {"what": "ok"}

# times come from the user's words
noon = time.mktime((2026, 12, 25, 12, 0, 0, 0, 0, -1))
for text, want in (("in einer halben stunde", {"minutes": 30}), ("um halb sieben", {"time": "18:30", "tomorrow": False}),
                   ("morgen um sieben", {"time": "07:00", "tomorrow": True}), ("in zwanzig minuten", {"minutes": 20}),
                   ("um 18 uhr 30", {"time": "18:30", "tomorrow": False}), ("ruf mich an", None)):
    assert plain.when(text, noon) == want, (text, plain.when(text, noon))
for text in ("Jarvis, ruf mich bitte jetzt auf Discord an.", "kannst du mich jetzt über Discord anrufen", "ich will dass du mich anrufst",
             "ruf mich auf meinem Handy an", "ruf jetzt mich an", "ruf mich mal kurz über discord an", "call me on discord please"):
    say(text); assert ran == [("call_me", {})], (text, ran)
say("ruf mich in 10 minuten auf discord an"); assert ran == [("call_me", {"minutes": 10})], ran
cake = {"reason": "Der Kuchen muss aus dem Ofen, Sir."}
assert not plain.fix_call(cake, "ruf mich jetzt an ich will was testen") and plain.fix_call(cake, "ruf mich an wegen dem kuchen") == cake
assert plain.fix_call({"reason": "Kommt ein Pferd in die Bar."}, "ruf mich an und erzähl mir einen witz")
for text in ("ruf mich jetzt nicht an", "warum rufst du mich nicht an", "hast du mich angerufen", "wenn der ofen fertig ist ruf mich an",
             "kannst du mich auch über discord anrufen", "ruf mama an"):
    assert not plain.rings(text), text
assert plain.clicks("klick mal auf den blauen Button") == "blauen Button" and not plain.clicks("klick nicht auf ok")
assert plain.reads("was siehst du gerade auf dem hauptmonitor") and not plain.reads("was ist die hauptstadt von peru")
print("brain: all fine")
