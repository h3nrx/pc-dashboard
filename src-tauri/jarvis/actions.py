"""Hands for Jarvis - the things he is allowed to do on this PC.

Everything here runs through Windows' own user32 API (no pip install needed) and
only ever does one of the named actions below. There is deliberately no
"run any command" tool: the model picks from this list, it cannot invent new
powers, and nothing here deletes or overwrites files.

Add a tool:  write the function, then describe it in TOOLS at the bottom.
"""
import ctypes
import difflib
import glob
import json
import os
import re
import subprocess
import time
import time as clock
import urllib.parse
import webbrowser
from ctypes import wintypes

import call
import config
import eyes
import later
import plain
import texts

# What the tools report back - the model reads it and the dashboard shows it,
# so it follows the language chosen in setup.
MSG = texts.pick(texts.TOOL, config.LANG)


def t(key, **kw):
    return MSG[key].format(**kw)


user32 = ctypes.WinDLL("user32", use_last_error=True)
try:    # so cursor coordinates match what you see on a scaled display
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(2)
except Exception:
    pass

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


# ------------------------------------------------------------ input plumbing
class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG),
                ("mouseData", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("extra", ctypes.POINTER(ctypes.c_ulong))]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD),
                ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD),
                ("extra", ctypes.POINTER(ctypes.c_ulong))]


class _UNION(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _UNION)]


KEYUP, UNICODE = 0x0002, 0x0004
M_LEFT = (0x0002, 0x0004)
M_RIGHT = (0x0008, 0x0010)
M_MIDDLE = (0x0020, 0x0040)
M_WHEEL = 0x0800

VK = {
    "ctrl": 0x11, "control": 0x11, "strg": 0x11, "alt": 0x12, "shift": 0x10,
    "win": 0x5B, "windows": 0x5B,
    "enter": 0x0D, "return": 0x0D, "tab": 0x09, "esc": 0x1B, "escape": 0x1B,
    "space": 0x20, "backspace": 0x08, "delete": 0x2E, "entf": 0x2E,
    "up": 0x26, "down": 0x28, "left": 0x25, "right": 0x27,
    "home": 0x24, "end": 0x23, "pageup": 0x21, "pagedown": 0x22,
    "volup": 0xAF, "voldown": 0xAE, "mute": 0xAD,
    "playpause": 0xB3, "next": 0xB0, "prev": 0xB1, "stop": 0xB2,
    "printscreen": 0x2C, "druck": 0x2C, "insert": 0x2D, "einfg": 0x2D, "del": 0x2E, "capslock": 0x14,
    "umschalt": 0x10, "eingabe": 0x0D, "eingabetaste": 0x0D, "tabulator": 0x09, "pos1": 0x24, "ende": 0x23,
    "hoch": 0x26, "runter": 0x28, "links": 0x25, "rechts": 0x27, "pfeilhoch": 0x26, "pfeilrunter": 0x28,
    "pfeillinks": 0x25, "pfeilrechts": 0x27, "arrowup": 0x26, "arrowdown": 0x28, "arrowleft": 0x25,
    "arrowright": 0x27, "bildauf": 0x21, "bildab": 0x22, "leertaste": 0x20, "spacebar": 0x20,
    "windowstaste": 0x5B, "cmd": 0x5B, "ruecktaste": 0x08, "plus": 0xBB, "minus": 0xBD, "-": 0xBD,
    ",": 0xBC, ".": 0xBE,
}
for _i in range(10):
    VK[str(_i)] = 0x30 + _i
for _i in range(26):
    VK[chr(97 + _i)] = 0x41 + _i
for _i in range(1, 13):
    VK[f"f{_i}"] = 0x6F + _i


def _send(*inputs):
    arr = (INPUT * len(inputs))(*inputs)
    user32.SendInput(len(inputs), ctypes.byref(arr), ctypes.sizeof(INPUT))


def _key(vk, up=False):
    return INPUT(type=1, u=_UNION(ki=KEYBDINPUT(wVk=vk, dwFlags=KEYUP if up else 0)))


def _char(ch, up=False):
    return INPUT(type=1, u=_UNION(ki=KEYBDINPUT(
        wScan=ord(ch), dwFlags=UNICODE | (KEYUP if up else 0))))


def _tap(vk, times=1):
    for _ in range(max(1, min(times, 50))):
        _send(_key(vk), _key(vk, True))
        time.sleep(0.03)


# ------------------------------------------------------------------- screen
def screen_info():
    """Resolution and where the cursor sits - the model needs this to aim."""
    pt = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(pt))
    w, h = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
    return {"ok": True, "result": t("screen", w=w, h=h, x=pt.x, y=pt.y),
            "width": w, "height": h, "x": pt.x, "y": pt.y}


# -------------------------------------------------------------------- mouse
def mouse_move(x=None, y=None, dx=0, dy=0):
    """Absolute position with x/y, or a nudge from here with dx/dy."""
    pt = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(pt))
    tx = pt.x + int(dx or 0) if x is None else int(x)
    ty = pt.y + int(dy or 0) if y is None else int(y)
    left, top, w, h = (user32.GetSystemMetrics(n) for n in (76, 77, 78, 79))    # all screens together
    tx = max(left, min(tx, left + w - 1))
    ty = max(top, min(ty, top + h - 1))
    user32.SetCursorPos(tx, ty)
    return {"ok": True, "result": t("moved", x=tx, y=ty)}


def mouse_click(button="left", double=False):
    down, up = {"left": M_LEFT, "right": M_RIGHT, "middle": M_MIDDLE}.get(button, M_LEFT)
    mk = lambda f: INPUT(type=0, u=_UNION(mi=MOUSEINPUT(dwFlags=f)))
    for _ in range(2 if double else 1):
        _send(mk(down), mk(up))
        time.sleep(0.05)
    return {"ok": True, "result": t("dclick" if double else "click", b=button)}


def _which(screen):
    """An error text when nobody knows which screen is meant, else None."""
    try:
        eyes.choose(screen)
    except ValueError:
        return t("whichscreen", s=screen, have=" | ".join(eyes.layout()))


def click_on(what="", button="left", double=False, screen=None):
    """Look for it on the screen, then click it. Rather no click than a wrong one."""
    what = " ".join(str(what or "").split())[:120]
    if not what:
        return {"ok": False, "result": t("missing", n="click_on", a="what")}
    wrong = _which(screen)
    if wrong:
        return {"ok": False, "result": wrong}
    at, instead = eyes.find(what, screen or None)
    if not at:
        return {"ok": False, "result": t("unsure", w=what, i=instead) if instead else t("unseen", w=what)}
    user32.SetCursorPos(*at)
    time.sleep(0.08)                    # some programs only react once they saw the pointer arrive
    mouse_click(button, double)
    return {"ok": True, "result": t("clicked", w=what)}


def look_at_screen(question="", screen=None):
    if not eyes.ready():
        return {"ok": False, "result": t("noeyes")}
    wrong = _which(screen)
    if wrong:
        return {"ok": False, "result": wrong}
    seen = eyes.look(str(question or "What is on the screen?")[:300], screen or None)
    return {"ok": True, "result": t("seen", n=eyes.choose(screen)[0]) + seen}


def share_screen(on=True, screen=None):
    wrong = _which(screen) if on else None
    if wrong:
        return {"ok": False, "result": wrong}
    out = call.share_screen(on, screen or None)
    if on and out["ok"] and out.get("screen"):      # so he can say which one it is, not only a number
        out = {**out, "result": out["result"] + " " + eyes.layout()[out["screen"] - 1]}
    return out


def mouse_scroll(amount=3):
    notches = max(-20, min(int(amount), 20))
    _send(INPUT(type=0, u=_UNION(mi=MOUSEINPUT(mouseData=notches * 120, dwFlags=M_WHEEL))))
    return {"ok": True, "result": t("scrolled", n=notches)}


# ----------------------------------------------------------------- keyboard
def type_text(text=""):
    text = str(text)[:800]
    for ch in text:
        _send(_char(ch), _char(ch, True))
        time.sleep(0.004)
    return {"ok": True, "result": t("typed", n=len(text))}


def press_keys(keys="", times=1):
    """A shortcut like 'win+e', 'alt+tab', 'ctrl+shift+esc' or just 'enter'."""
    parts = [p.strip().lower() for p in str(keys).replace(" ", "+").split("+") if p.strip()]
    wrong = [p for p in parts if p not in VK]
    if wrong or not parts:                      # half a shortcut can be a very different one
        return {"ok": False, "result": t("nokey", k="+".join(wrong) or keys)}
    codes = [VK[p] for p in parts]
    for _ in range(max(1, min(int(times or 1), 20))):
        _send(*[_key(c) for c in codes], *[_key(c, True) for c in reversed(codes)])
        time.sleep(0.03)
    return {"ok": True, "result": t("pressed", k="+".join(parts))}


def volume(action="up", steps=4, percent=None):
    if percent is not None:                     # all the way down and up again: a step is always 2 percent
        percent = max(0, min(int(percent), 100))
        _tap(0xAE, 50)
        _tap(0xAF, percent // 2) if percent > 1 else None
        return {"ok": True, "result": t("vol_set", n=percent)}
    vk = {"up": 0xAF, "down": 0xAE, "mute": 0xAD}.get(action, 0xAF)
    _tap(vk, 1 if action == "mute" else int(steps or 4))
    return {"ok": True,
            "result": t("vol_" + (action if action in ("up", "down", "mute") else "up"))}


def media(action="playpause"):
    vk = {"playpause": 0xB3, "next": 0xB0, "prev": 0xB1, "stop": 0xB2}.get(action, 0xB3)
    _tap(vk)
    return {"ok": True, "result": t("media", a=action)}


# --------------------------------------------------------------------- apps
BUILTIN = {
    "einstellungen": "ms-settings:", "settings": "ms-settings:",
    "taskmanager": "taskmgr", "task manager": "taskmgr",
    "rechner": "calc", "calculator": "calc", "taschenrechner": "calc",
    "explorer": "explorer", "dateien": "explorer", "papierkorb": "explorer shell:RecycleBinFolder",
    "editor": "notepad", "notepad": "notepad", "notizblock": "notepad",
    "paint": "mspaint", "systemsteuerung": "control", "control panel": "control",
    "bluetooth": "ms-settings:bluetooth", "wlan": "ms-settings:network-wifi",
    "sound": "ms-settings:sound", "lautstaerke": "ms-settings:sound",
    "kamera": "microsoft.windows.camera:", "terminal": "wt",
}
_index, _index_t = {}, 0.0


def app_index():
    """Name -> .lnk path for everything in both Start Menus, refreshed now and then."""
    global _index, _index_t
    if _index and time.time() - _index_t < 120:
        return _index
    found = {}
    for root in (os.path.join(os.environ.get("ProgramData", ""), "Microsoft", "Windows",
                              "Start Menu", "Programs"),
                 os.path.join(os.environ.get("APPDATA", ""), "Microsoft", "Windows",
                              "Start Menu", "Programs")):
        for p in glob.glob(os.path.join(root, "**", "*.lnk"), recursive=True):
            found.setdefault(os.path.splitext(os.path.basename(p))[0].lower(), p)
    _index, _index_t = found, time.time()
    return found


def list_apps(query=""):
    """What is installed - lets the model check before it guesses a name."""
    names = sorted(set(app_index()) | {k for k in BUILTIN if k in ("einstellungen", "rechner", "taschenrechner", "explorer", "editor")})
    q = str(query or "").lower().strip()
    if q:
        names = [n for n in names if q in n] or difflib.get_close_matches(q, names, 8, 0.5)
    return {"ok": True, "result": ", ".join(names[:40]) or t("nothing"),
            "count": len(names)}


def open_app(name=""):
    q = str(name or "").lower().strip()
    if not q:
        return {"ok": False, "result": t("noapp")}
    for key, cmd in BUILTIN.items():
        if q == key or len(q) > 3 and q in key:
            subprocess.Popen(cmd, shell=True, creationflags=NO_WINDOW)
            return {"ok": True, "result": t("opened", n=name)}
    idx = app_index()
    hit = (idx.get(q)
           or next((p for n, p in sorted(idx.items()) if n.startswith(q)), None)
           or next((p for n, p in sorted(idx.items()) if q in n), None))
    if not hit:
        close = difflib.get_close_matches(q, list(idx), 3, 0.55)
        hit = idx[close[0]] if close else None
        if not hit:
            return {"ok": False, "result": t("notinst", n=name)}
    os.startfile(hit)
    return {"ok": True, "result": t("started", n=os.path.splitext(os.path.basename(hit))[0])}


def open_website(url=""):
    u = str(url or "").strip()
    if not u:
        return {"ok": False, "result": t("nourl")}
    if not u.startswith(("http://", "https://")):
        u = "https://" + u
    webbrowser.open(u)
    return {"ok": True, "result": t("opened", n=u)}


# ------------------------------------------------------------------ windows
def _windows():
    out = []
    cb = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def each(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            n = user32.GetWindowTextLengthW(hwnd)
            if n:
                buf = ctypes.create_unicode_buffer(n + 1)
                user32.GetWindowTextW(hwnd, buf, n + 1)
                out.append((hwnd, buf.value))
        return True

    user32.EnumWindows(cb(each), 0)
    return out


def list_windows():
    titles = [wt for _, wt in _windows()]
    return {"ok": True, "result": " | ".join(titles[:20]) or t("nowin")}


def _program(hwnd):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return eyes._app(pid.value).lower()


def _find_window(title):
    """(handle, title) of the front-most window that fits: its title, its program, or nearly its title."""
    q = str(title or "").lower().strip()
    if not q:
        return None
    have = [(h, wt, _program(h)) for h, wt in _windows() if wt != "Program Manager"]
    same = {"editor": "notepad", "rechner": "calc", "taschenrechner": "calc", "explorer": "explorer", "notizblock": "notepad"}
    for fits in (lambda wt, app: q in wt.lower(),
                 lambda wt, app: app and (q in app or app in q.split() or same.get(q, "-") in app),     # Spotify shows the song as title
                 lambda wt, app: q in ("browser", "der browser") and app in ("chrome", "firefox", "msedge", "opera", "brave", "vivaldi"),
                 lambda wt, app: eyes.match(eyes._words(q)[0], eyes._words(wt)[0]) >= 0.7):
        for h, wt, app in have:
            if fits(wt, app):
                return h, wt
    return None


def focus_window(title=""):
    hit = _find_window(title)
    if not hit:
        return {"ok": False, "result": t("nosuchwin", t=title)}
    if user32.IsIconic(hit[0]):
        user32.ShowWindow(hit[0], 9)            # restore, but leave a maximised one alone
    user32.SetForegroundWindow(hit[0])
    time.sleep(0.1)
    if user32.GetForegroundWindow() != hit[0]:  # Windows does not let everyone do that, but always this way
        user32.ShowWindow(hit[0], 6)
        user32.ShowWindow(hit[0], 9)
        time.sleep(0.1)
        if user32.GetForegroundWindow() != hit[0]:
            return {"ok": False, "result": t("notfront", t=hit[1])}
    return {"ok": True, "result": t("focused", t=hit[1])}


def close_window(title=""):
    """Asks the window to close (WM_CLOSE) - it may still prompt to save."""
    if title:
        hit = _find_window(title)
        if not hit:
            return {"ok": False, "result": t("nosuchwin", t=title)}
    else:
        hwnd = user32.GetForegroundWindow()
        hit = hwnd, eyes._text(hwnd) or "?"
    user32.PostMessageW(hit[0], 0x0010, 0, 0)   # straight to that one, never to whatever is in front
    return {"ok": True, "result": t("closed", t=hit[1])}


def minimize_all():
    press_keys("win+d")
    return {"ok": True, "result": t("desktop")}


def lock_pc():
    ctypes.WinDLL("user32").LockWorkStation()
    return {"ok": True, "result": t("locked")}


# ------------------------------------------------------------- phone calls
def call_me(reason="", minutes=None, time=None, tomorrow=False):
    """Without a time: now."""
    if not call.ready():
        return {"ok": False, "result": t("nophone")}
    now = clock.time()
    try:
        if time:
            h, m = (int(x) for x in str(time).strip().split(":")[:2])
            day = clock.localtime(now)
            at = clock.mktime((day.tm_year, day.tm_mon, day.tm_mday, h, m, 0, 0, 0, -1))
            if not (0 <= h < 24 and 0 <= m < 60):
                raise ValueError
            if tomorrow and day.tm_hour >= 4:   # after midnight "morgen" still means this coming day
                at = clock.mktime((day.tm_year, day.tm_mon, day.tm_mday + 1, h, m, 0, 0, 0, -1))
            elif now - 120 < at <= now:           # the minute it is right now
                at = now
            elif at <= now:                     # that time has passed: tomorrow
                at = clock.mktime((day.tm_year, day.tm_mon, day.tm_mday + 1, h, m, 0, 0, 0, -1))
        else:
            wait = float(minutes or 0)
            if not 0 <= wait <= 60 * 24 * 7:
                raise ValueError
            at = now + wait * 60
    except (TypeError, ValueError, OverflowError):
        return {"ok": False, "result": t("badtime")}
    later.add(at, " ".join(str(reason or "").split())[:300] or t("noreason"))
    if at - now < 20:
        return {"ok": True, "result": t("callsnow")}
    then, today = clock.localtime(at), clock.localtime(now)
    day = "" if then[:3] == today[:3] else f"{then.tm_mday}.{then.tm_mon}. "
    return {"ok": True, "result": t("willcall", t=day + clock.strftime("%H:%M", then))}


def planned_calls():
    have = [clock.strftime("%d.%m. %H:%M ", clock.localtime(c["at"])) + c["reason"] for c in later.all()]
    return {"ok": True, "result": " | ".join(have) or t("nocalls")}


def cancel_calls():
    return {"ok": True, "result": t("uncalled", n=later.clear())}


# -------------------------------------------------------------- the catalog
def _t(name, desc, props=None, req=None):
    return {"type": "function", "function": {
        "name": name, "description": desc,
        "parameters": {"type": "object", "properties": props or {}, "required": req or []}}}


NUM = {"type": "number"}
STR = {"type": "string"}

BUTTON = {"type": "string", "enum": ["left", "right", "middle"]}
SCREEN = {"type": "string", "description": "only if the user says which screen: '1', '2', 'portrait', 'left' ..."}

# Descriptions stay English whatever the spoken language: the model reads them,
# the user never sees them, and one wording then serves both.
TOOLS = [
    _t("open_app", "Start a program that is installed here, e.g. Discord, Chrome, Settings, Calculator, Task Manager. "
                   "German: 'mach X auf', 'starte X', 'schmeiss X an'.", {"name": STR}, ["name"]),
    _t("open_website", "Open a website or search in the browser. To search on a site give its search address, "
                       "e.g. https://www.youtube.com/results?search_query=cats", {"url": STR}, ["url"]),
    _t("list_apps", "Which programs are installed. Only when asked, or when open_app did not find a name.", {"query": STR}),
    _t("focus_window", "Bring a window that is already open to the front ('wechsel zu X', 'hol X nach vorne').",
       {"title": STR}, ["title"]),
    _t("close_window", "Close a window or program ('mach X zu', 'schliess X'). 'mach das zu' = without a title: the active window.",
       {"title": {"type": "string", "description": "only the program or window the user named"}}),
    _t("minimize_all", "Minimise all windows and show the desktop. Never for closing."),
    _t("list_windows", "All open windows. Use it for 'what is open?'."),
    _t("look_at_screen", "Look at a screen and answer a question about its content: what it shows, what a message or an "
                         "error says, reading something out.", {"question": STR, "screen": SCREEN}, ["question"]),
    _t("click_on", "Click something the user names: a button, link, icon, tab, menu entry, folder or text field. It finds "
                   "the place itself, no looking or mouse moving first. Also before typing into a named field.",
       {"what": {"type": "string", "description": "the name in the user's own words, e.g. 'Abbrechen', 'rotes X'"},
        "button": BUTTON, "double": {"type": "boolean", "description": "true for a double click"}, "screen": SCREEN}, ["what"]),
    _t("mouse_click", "Click where the pointer already is, only when the user names nothing to click on.",
       {"button": BUTTON, "double": {"type": "boolean"}}),
    _t("mouse_move", "Move the pointer: x and y, or dx and dy from where it is. Only when the user wants the mouse moved.",
       {"x": NUM, "y": NUM, "dx": NUM, "dy": NUM}),
    _t("mouse_scroll", "Turn the scroll wheel: 5 is up, -5 is down.", {"amount": NUM}, ["amount"]),
    _t("type_text", "Type text with the keyboard ('schreib ...', 'tipp ...'): exactly the user's words, nothing added.",
       {"text": STR}, ["text"]),
    _t("press_keys", "Press a key or shortcut: enter, esc, alt+tab, ctrl+c (copy), ctrl+v (paste), ctrl+z (undo), ctrl+s (save), "
                     "ctrl+a (select all), ctrl+t (new tab), ctrl+w (close tab), f5 (reload), f11 (full screen), win+e ...",
       {"keys": STR, "times": NUM}, ["keys"]),
    _t("volume", "Change how loud the PC is. 'zu laut' = down, 'ich hoer nichts' = up.",
       {"action": {"type": "string", "enum": ["up", "down", "mute"]},
        "percent": {"type": "number", "description": "only for an exact value like 'auf 30 Prozent'"}}, ["action"]),
    _t("media", "Control music and videos: pause or play (playpause), next, prev, stop. Not for the volume.",
       {"action": {"type": "string", "enum": ["playpause", "next", "prev", "stop"]}}, ["action"]),
    _t("lock_pc", "Lock the PC. Only on a clear order like 'sperr den PC'."),
    _t("screen_info", "Screen resolution and mouse position. Only when asked for exactly that."),
    _t("call_me", "Ring the user's phone over Discord, now or later. Also for 'weck mich', 'erinner mich', 'sag mir um ... Bescheid'. "
                  "Now is the normal case and needs no minutes and no time.",
       {"minutes": {"type": "number", "description": "only for later: minutes from now"},
        "time": {"type": "string", "description": "only for later: clock time as HH:MM"},
        "tomorrow": {"type": "boolean", "description": "only with time, if the user says tomorrow"},
        "reason": {"type": "string", "description": "only if the user said what the call is about: the sentence you will say "
                   "on the phone, in the user's language, e.g. 'Die Pizza ist fertig.' If you are to tell something in the call "
                   "(a joke, a story), put the whole joke here. Otherwise leave it out, never make one up"}}),
    _t("planned_calls", "All planned phone calls."),
    _t("cancel_calls", "Delete all planned phone calls ('doch nicht anrufen', 'loesch die Anrufe')."),
]
SHARE = _t("share_screen", "During this phone call: show a screen of the PC on the user's phone, switch to another screen, or "
                           "stop. 'teil', 'zeig mir', 'stream' = on true, 'hoer auf zu teilen' = on false.",
           {"on": {"type": "boolean", "description": "false stops sharing"}, "screen": SCREEN}, ["on"])
HANG_UP = _t("hang_up", "End this phone call: 'leg auf', or the user says goodbye (tschuess, ciao, bis dann, das wars).")


def tools():
    """During a call there are two more: showing the screen and ending it."""
    return TOOLS + [SHARE, HANG_UP] if call.active() else TOOLS


RUN = {
    "screen_info": screen_info, "mouse_move": mouse_move, "mouse_click": mouse_click,
    "click_on": click_on, "look_at_screen": look_at_screen,
    "mouse_scroll": mouse_scroll, "type_text": type_text, "press_keys": press_keys,
    "volume": volume, "media": media, "open_app": open_app, "list_apps": list_apps,
    "open_website": open_website, "list_windows": list_windows,
    "focus_window": focus_window, "close_window": close_window,
    "minimize_all": minimize_all, "lock_pc": lock_pc,
    "call_me": call_me, "planned_calls": planned_calls, "cancel_calls": cancel_calls,
    "hang_up": call.hang_up, "share_screen": share_screen,
}

# ------------------------------------------------- what the model gets nearly right
_SPEC = {x["function"]["name"]: x["function"]["parameters"] for x in TOOLS + [SHARE, HANG_UP]}
_NAMES = {"click": "mouse_click", "type": "type_text", "write": "type_text", "press_key": "press_keys", "scroll": "mouse_scroll",
          "open": "open_app", "start_app": "open_app", "launch_app": "open_app", "search_web": "open_website",
          "screenshot": "look_at_screen", "look": "look_at_screen", "close_app": "close_window", "lock": "lock_pc",
          "stop_sharing": "share_screen", "end_call": "hang_up", "call_user": "call_me"}
_SAME = {"up": "lauter louder increase raise hoch higher", "down": "leiser quieter decrease lower runter reduce",
         "mute": "stumm off aus unmute silent", "playpause": "play pause resume toggle weiter play_pause play/pause",
         "next": "skip naechstes forward", "prev": "previous back zurueck vorheriges", "stop": "stopp halt",
         "left": "links", "right": "rechts", "middle": "mitte wheel"}
SITES = {"youtube": "youtube.com", "twitch": "twitch.tv", "netflix": "netflix.com", "amazon": "amazon.de", "google": "google.com",
         "gmail": "mail.google.com", "googlemail": "mail.google.com", "github": "github.com", "reddit": "reddit.com",
         "wikipedia": "de.wikipedia.org", "chatgpt": "chatgpt.com", "claude": "claude.ai", "instagram": "instagram.com",
         "tiktok": "tiktok.com", "twitter": "x.com", "ebay": "ebay.de", "kleinanzeigen": "kleinanzeigen.de",
         "facebook": "facebook.com", "googlemaps": "google.com/maps", "maps": "google.com/maps", "paypal": "paypal.com",
         "discord": "discord.com/app", "spotify": "open.spotify.com", "whatsapp": "web.whatsapp.com", "disneyplus": "disneyplus.com",
         "primevideo": "primevideo.com", "zdf": "zdf.de", "ard": "ardmediathek.de", "twitchtv": "twitch.tv"}
KNOWN = ("discord spotify chrome firefox steam youtube netflix twitch whatsapp outlook word excel powerpoint minecraft roblox "
         "teams telegram photoshop blender explorer einstellungen rechner editor paint").split()


def _site(text):
    """An address from whatever the model calls the site; anything else becomes a search."""
    u = str(text).strip()
    if re.match(r"https?://\S+\.\S", u, re.I):
        return u
    low = re.sub(r"^https?://", "", plain.fold(u)).replace(" punkt ", ".").replace(" dot ", ".").strip("/ ")
    site = SITES.get(re.sub(r"^www\.|\.(com|de|tv|net|org)$|[^a-z.]", "", low))
    if site:
        return "https://" + ("www." if site.count(".") == 1 and "/" not in site else "") + site
    if re.fullmatch(r"[\w-]+(\.[\w-]+)+(:\d+)?([/?#]\S*)?", low):
        return "https://" + re.sub(r"^https?://", "", u).replace(" ", "")
    return "https://www.google.com/search?q=" + urllib.parse.quote_plus(u)


def _app_name(name):
    """What the ear made of a program's name: 'diskort' -> 'discord'."""
    q = re.sub(r"^(der|die|das|den|the|mein|meine|meinen) |[ -](app|programm)$", "", plain.fold(name).strip())
    if re.search(r"\bbrowser\b", q):
        return next((n for n in ("google chrome", "firefox", "microsoft edge") if n in app_index()), "microsoft edge")
    have = list(app_index())
    if len(q) < 4 or q in BUILTIN or any(q in n for n in have):
        return q
    every = {w: w for w in KNOWN + list(BUILTIN)}
    every.update({w: w for n in have for w in n.split() if len(w) > 4})
    every.update({n: n for n in have})
    if any(w in q.split() for w in every if len(w) > 3):
        return q
    near = difflib.get_close_matches(q.replace(" ", ""), list(every), 1, 0.7)
    return every[near[0]] if near else q


def _fit(value, spec):
    """The value in the wanted type, or None when nothing sensible can be made of it."""
    kind = spec.get("type")
    if kind == "boolean":
        if isinstance(value, str):
            return {"true": True, "yes": True, "ja": True, "on": True, "an": True, "1": True, "false": False, "no": False,
                    "nein": False, "off": False, "aus": False, "0": False}.get(value.strip().lower())
        return bool(value)
    if kind == "number":
        if isinstance(value, bool):
            return None
        if isinstance(value, (int, float)):
            return value if value == value and abs(value) < 1e9 else None
        m = re.match(r"\s*([-+]?\d+(?:[.,]\d+)?)\s*(?:%|[a-zA-Z]+)?\s*$", str(value))
        return plain.number(m[1] if m else value)
    if isinstance(value, (list, tuple)):
        value = "+".join(str(v) for v in value)
    text = str(value).strip()
    if "enum" in spec:
        low = plain.fold(text)
        return next((e for e in spec["enum"] if low == e or low in _SAME.get(e, "").split()), None)
    return text


def takes(name):
    return _SPEC.get(name, {}).get("properties", {})


def repair(name, args):
    """(name, args, error text or None): what the model meant, before anything runs."""
    name = str(name or "").split(".")[-1].strip().lower().replace("-", "_").replace(" ", "_")
    if name not in RUN:
        close = difflib.get_close_matches(name, list(RUN), 1, 0.8)
        name = _NAMES.get(name) or (close[0] if close else name)
        if name not in RUN:
            return name, {}, t("notool", n=name, have=", ".join(x["function"]["name"] for x in tools()))
    if isinstance(args, str):
        try:
            args = json.loads(args or "{}")
        except ValueError:
            args = {"": args}
    args = dict(args) if isinstance(args, dict) else {}
    props, need = _SPEC[name]["properties"], _SPEC[name]["required"]
    out, odd = {}, []
    for k, v in args.items():
        if v is None or isinstance(v, str) and v.strip().lower() in ("", "null", "none"):
            continue
        if k not in props and not (name == "volume" and k == "steps"):       # steps come from plain.py
            close = difflib.get_close_matches(str(k).lower(), list(props), 1, 0.75)
            if not close or close[0] in args:
                odd.append(v)
                continue
            k = close[0]
        v2 = _fit(v, props.get(k, NUM))
        if v2 is None:
            if k in need or (name, k) in (("call_me", "minutes"), ("call_me", "time")):
                return name, args, t("badvalue", n=name, a=k, v=str(v)[:60],
                                     w=", ".join(props[k].get("enum", [])) or props[k]["type"])
            continue
        out[k] = v2
    lost = [k for k in need if k not in out]
    if len(lost) == 1 and len(odd) == 1:        # one value under a wrong name can only be the missing one
        v2 = _fit(odd[0], props[lost[0]])
        if v2 is not None:
            out[lost.pop()] = v2
    if name == "share_screen" and "on" in lost:
        out["on"] = True
        lost.remove("on")
    if name == "volume" and "percent" in out and "action" in lost:
        out["action"] = "up"
        lost.remove("action")
    if lost:
        return name, out, t("missing", n=name, a=", ".join(lost))
    if name == "call_me" and out.get("minutes") == 0:
        del out["minutes"]
    if name == "open_app":
        out["name"] = _app_name(out["name"])
        site = SITES.get(re.sub(r"[^a-z]", "", out["name"]))
        if re.search(r"\.(com|de|net|org|tv)\b", out["name"]) or \
                site and out["name"] not in KNOWN[:5] and not any(out["name"] in n for n in app_index()):
            name, out = "open_website", {"url": out["name"]}
    if name == "open_website":
        out["url"] = _site(out["url"])
    if name == "press_keys":
        k = plain.fold(out["keys"]).replace("strg", "ctrl").replace("control", "ctrl").replace(" + ", "+")
        k = re.sub(r"\b(page|pfeil|arrow|bild|print|caps|volume) (?=\w)", r"\1", k)
        out["keys"] = re.sub(r"\s+", "+", re.sub(r"\bwindows\b", "win", k).strip())
    return name, out, None


def run(name, args):
    """Call one tool by name. Never raises - the model gets the error as text."""
    name, args, wrong = repair(name, args)
    if wrong:
        return {"ok": False, "result": wrong}
    try:
        return RUN[name](**args)
    except Exception as e:
        return {"ok": False, "result": t("failed", n=name, e=e)}
