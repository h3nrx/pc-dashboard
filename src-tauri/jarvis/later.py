"""Calls the user asked for: "ring me in 20 minutes". Kept in a file, so they
survive a restart of Jarvis or the PC."""
import json
import os
import threading
import time

import call
import config

FILE = os.path.join(config.HERE, "calls.json")
LATE = 1800             # the PC was off: still ring up to half an hour later
_lock = threading.Lock()


def _read():
    try:
        with open(FILE, encoding="utf-8") as f:
            return [c for c in json.load(f) if isinstance(c.get("at"), (int, float)) and c.get("reason")]
    except (OSError, ValueError, AttributeError, TypeError):
        return []


def all():
    with _lock:
        return sorted(_read(), key=lambda c: c["at"])


def add(at, reason):
    with _lock:
        config._write(FILE, _read() + [{"at": int(at), "reason": reason}])


def clear():
    with _lock:
        n = len(_read())
        config._write(FILE, [])
        return n


def due(now):
    """Takes everything that is due out of the file. Too old ones are dropped."""
    with _lock:
        have = _read()
        hit = [c for c in have if c["at"] <= now]
        if hit:
            config._write(FILE, [c for c in have if c["at"] > now])
    return [c for c in hit if now - c["at"] <= LATE]


def watch(stats):
    while True:
        time.sleep(2)
        if call._busy.locked():
            continue                            # one call at a time, the next one waits
        hit = due(time.time())
        if hit:
            call.ring_soon(" ".join(c["reason"] for c in hit), stats())


def start(stats):
    threading.Thread(target=watch, args=(stats,), daemon=True).start()
