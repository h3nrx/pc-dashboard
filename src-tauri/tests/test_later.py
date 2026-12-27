"""python src-tauri/tests/test_later.py - planned calls, no network, nothing of the user is touched."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
import actions, call, config, later

later.FILE = os.path.join(tempfile.mkdtemp(), "calls.json")
now = time.time()
assert not actions.run("call_me", {"minutes": 5, "reason": "x"})["ok"], "without a token nothing may be planned"
config.S.update(discord_token="00", discord_friend="1")
assert actions.run("call_me", {"minutes": 20, "reason": "Pizza ist fertig."})["ok"]
assert abs(later.all()[0]["at"] - now - 1200) < 3
for bad in ({"minutes": -1}, {"minutes": "bald"}, {"time": "25:00"}, {"time": "abc"}, {"minutes": float("nan")}, {"minutes": 1e12}):
    assert not actions.run("call_me", {"reason": "x", **bad})["ok"], bad
assert len(later.all()) == 1
for at_once in ({}, {"minutes": 0}, {"minutes": None, "time": ""}, {"time": time.strftime("%H:%M")}):
    later.clear(); assert actions.run("call_me", {"reason": "x", **at_once})["ok"]
    assert abs(later.all()[0]["at"] - time.time()) < 3, ("call me = now", at_once, later.all())
later.clear(); actions.run("call_me", {"minutes": 20, "reason": "Pizza ist fertig."})
soon, past = time.localtime(now + 3600), time.localtime(now - 3600)
actions.run("call_me", {"time": time.strftime("%H:%M", soon), "reason": "a"})
actions.run("call_me", {"time": time.strftime("%H:%M", past), "reason": "b"})
at = {c["reason"]: c["at"] - now for c in later.all()}
assert 3500 < at["a"] <= 3600 and 22 * 3600 < at["b"] < 24 * 3600, at          # past time means tomorrow
assert "Pizza" in actions.run("planned_calls", {})["result"]
assert later.due(now) == [] and len(later.all()) == 3
hit = later.due(now + 1201)
assert [c["reason"] for c in hit] == ["Pizza ist fertig."] and len(later.all()) == 2
assert later.due(now + 1201) == [], "must not ring twice"
assert later.due(now + 3600 + later.LATE + 60) == [] and len(later.all()) == 1, "too late: dropped"
assert actions.run("cancel_calls", {})["ok"] and later.all() == []
open(later.FILE, "w").write("{broken")
assert later.all() == []
assert len(actions.tools()) == len(actions.TOOLS)
call.status["state"] = "talking"
assert actions.tools()[-1]["function"]["name"] == "hang_up" and actions.run("hang_up", {})["ok"] and call._bye.is_set()
print("planned calls: all fine")
