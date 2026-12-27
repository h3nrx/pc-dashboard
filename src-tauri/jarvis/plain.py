"""What plain code understands better than a small model: the shortest commands, times and numbers,
and whether the user asked for something at all. Everything not completely clear is left to the model."""
import re
import time

import eyes
from eyes import _fold as fold

# -------------------------------------------------------- numbers and times
_ONES = {w: n for n, ws in enumerate((
    "null zero", "ein eine einen einer eins one", "zwei zwo two", "drei three", "vier four", "fuenf five", "sechs six",
    "sieben seven", "acht eight", "neun nine", "zehn ten", "elf eleven", "zwoelf twelve", "dreizehn thirteen",
    "vierzehn fourteen", "fuenfzehn fifteen", "sechzehn sixteen", "siebzehn seventeen", "achtzehn eighteen",
    "neunzehn nineteen")) for w in ws.split()}
_TENS = {w: n * 10 for n, ws in enumerate((
    "zwanzig twenty", "dreissig thirty", "vierzig forty", "fuenfzig fifty", "sechzig sixty", "siebzig seventy",
    "achtzig eighty", "neunzig ninety"), 2) for w in ws.split()}


def number(text):
    """ "20", "zwanzig", "fuenfundvierzig", "2,5", "anderthalb" -> float, or None."""
    w = fold(text).strip()
    if re.fullmatch(r"[-+]?\d+([.,]\d+)?", w):
        return float(w.replace(",", "."))
    if w in ("anderthalb", "eineinhalb"):
        return 1.5
    if w in ("halb", "halbe", "halben", "half"):
        return 0.5
    if w in ("hundert", "einhundert", "hundred"):
        return 100.0
    if w.endswith("einhalb") and w[:-7] in _ONES:
        return _ONES[w[:-7]] + 0.5
    if w in _ONES or w in _TENS:
        return float(_ONES.get(w, _TENS.get(w, 0)))
    m = re.fullmatch(r"(\w+?)und(\w+)|(\w+)[- ](\w+)", w)
    if m:
        one, ten = (m[1], m[2]) if m[1] else (m[4], m[3])
        if one in _ONES and _ONES[one] < 10 and ten in _TENS:
            return float(_TENS[ten] + _ONES[one])
    return None


_DAYS = ("montag|monday", "dienstag|tuesday", "mittwoch|wednesday", "donnerstag|thursday", "freitag|friday",
         "samstag|sonnabend|saturday", "sonntag|sunday")
_N = r"(\d+(?:[.,]\d+)?|[a-z]+)"


def when(text, now=None):
    """The one time somebody names: {"minutes": 30}, or {"time": "18:30", "tomorrow": bool}. None if there is no
    time in it, more than one, or something unusual."""
    s = " " + re.sub(r"[^\w:.,]+", " ", fold(text)) + " "
    s = re.sub(r"[.,](?=\s)", "", s)
    found = []

    def take(pattern, value):
        nonlocal s
        m = re.search(pattern, s)
        while m:
            v = value(m)
            if v is None:
                return
            found.append(v)
            s = s[:m.start()] + " # " + s[m.end():]
            m = re.search(pattern, s)

    def after(hours=0.0, mins=0.0):
        return None if hours is None or mins is None else {"minutes": round(hours * 60 + mins, 2)}
    take(r" (?:in|nach) (?:einer |ner |ne |an |a )?(?:halben|halbe|halbn|half)(?: an| a)? ?(?:stunde|hour) ", lambda m: after(0.5))
    take(r" in (?:einer |ner |ne |a )?drei ?viertel ?stunden? ", lambda m: after(0.75))
    take(r" in (?:einer |ner |ne |a )?(?:viertel ?stunde|quarter(?: of an)? hour) ", lambda m: after(0.25))
    take(r" in " + _N + r" (?:stunden?|std|hours?) (?:und |and )?" + _N + r" (?:minuten?|min|minutes?) ",
         lambda m: after(number(m[1]), number(m[2])))
    take(r" in (?:ner|an) (?:stunde|hour) ", lambda m: after(1))
    take(r" in " + _N + r" ?(?:stunden?|std|hours?|h) ", lambda m: after(number(m[1])))
    take(r" in (?:ner|a) minute ", lambda m: after(0, 1))
    take(r" in " + _N + r" ?(?:minuten?|min|minutes?|mins) ", lambda m: after(0, number(m[1])))

    tomorrow = bool(re.search(r" (morgen|tomorrow) (?!s )", s))
    early = bool(re.search(r" (morgens|frueh|vormittags?|weck\w*|wake|morning) |\d ?a ?m ", s))
    late = bool(re.search(r" (abends?|nachmittags?|mittags?|nachts?|pm|evening|afternoon|tonight) ", s))
    t = time.localtime(now)
    day = next((n for n, d in enumerate(_DAYS) if re.search(rf" ({d}) ", s)), None)
    if " uebermorgen " in s:
        day = (t.tm_wday + 2) % 7

    def clock(h, m=0, exact=False):
        if h is None or m is None or h != int(h) or m != int(m):
            return None
        total = int(h) * 60 + int(m)
        if not (0 <= total < 24 * 60 and 0 <= m < 60 or total == 24 * 60):
            return None
        total %= 24 * 60
        if not exact and 60 <= total < 13 * 60 and not early:           # "um acht": the next time it is eight
            half = total % 720
            if late:
                total = half + (720 if half >= 180 else 0)
            elif tomorrow or day is not None:
                total = half + (720 if half < 300 else 0)               # "am Freitag um drei" is not at night
            elif total <= t.tm_hour * 60 + t.tm_min < half + 720:
                total = half + 720
        if day is not None:                     # a day of the week: counted from now
            ahead = (day - t.tm_wday) % 7 * 1440 + total - t.tm_hour * 60 - t.tm_min
            return {"minutes": float(ahead if ahead > 0 else ahead + 7 * 1440)}
        return {"time": f"{total // 60:02}:{total % 60:02}", "tomorrow": tomorrow}
    at = r" (?:um |gegen |at |ab )?"

    def past(m, way):
        n = 15 if m[1] in ("viertel", "quarter") else number(m[1])
        h = number(m[3])
        if n is None or h is None:
            return None
        base = h * 60 - (30 if m[2] else 0)
        total = (base + way * n) % (24 * 60)
        return clock(total // 60, total % 60)
    take(at + r"(?:a )?(\w+) (?:minuten )?(?:nach|past) (halb )?(\w+)(?: uhr)? ", lambda m: past(m, 1))
    take(at + r"(?:a )?(\w+) (?:minuten )?(?:vor|to) (halb )?(\w+)(?: uhr)? ", lambda m: past(m, -1))
    take(at + r"halb " + _N + r"(?: uhr)? ", lambda m: number(m[1]) and clock((number(m[1]) - 1) % 24, 30))
    take(at + r"([01]?\d|2[0-4])[:.]([0-5]\d)(?: uhr)? ", lambda m: clock(int(m[1]), int(m[2]), len(m[1]) > 1))
    take(at + _N + r" uhr (\d{1,2}|[a-z]*(?:zehn|zwanzig|dreissig|vierzig|fuenfzig|fuenf)) ",
         lambda m: clock(number(m[1]), number(m[2])))
    take(r" at (\w+) (thirty|fifteen|twenty|ten|forty|fifty|forty five) ", lambda m: clock(number(m[1]), number(m[2])))
    take(at + _N + r" (?:uhr|o clock) ", lambda m: clock(number(m[1])))
    take(r" (?:um|at) " + _N + r" ", lambda m: clock(number(m[1])))
    if len(found) != 1:
        return None
    return found[0]


_TIMEY = re.compile(r"\d|minut|stund|uhr|\bum\b|halb|viertel|sekund|morgen|abend|mittag|nacht|spaeter|gleich|bald|\bin\b|"
                    r"hour|tomorrow|later|soon|o clock|\bat\b|wenn|when|nachher|heute|tonight")
# Words that only say "ring me". What is left is what the call is about.
_CALLISH = re.compile(r"^(ruf\w*|anruf\w*|an|ahn|call\w*|ring\w*|klingel\w*|weck\w*|wake|telefon\w*|handy|phone|up|me|mich|mir|"
                      r"meinem|mein|auf|dem|bei|durch|hoch|erinner\w*|remind|bescheid|sag|sagen|meld\w*|dich|kannst|koenntest|"
                      r"wuerdest|can|could|you|uhr|minuten?|stunden?|std|min|hours?|minutes?|in|um|at|gegen|nach|vor|past|to|"
                      r"halb\w*|half|viertel\w*|quarter|dreiviertel\w*|morgen\w*|frueh|abends?|nachmittags?|mittags?|heute|"
                      r"tomorrow|tonight|morning|evening|spaeter|gleich|bald|sofort|nachher|later|soon|now|jetzt|the|a|an|"
                      r"und|and|noch|ein|einer|ner|ne|einmal|nochmal|wieder|again|discord|ueber|via|on|my|o|clock|am|pm|"
                      r"diskord|endlich|man|mann|right|zu|ich|will|moechte|dass|das|es|ist|soll|sollst|wollte|would|like|want|i)$")
_FILL = set("jarvis hey ey ej hallo hi bitte mal ma doch kurz eben einfach ok okay ja jo aeh aehm hm also so halt ne du sir "
            "alter bruder digga please just well uh um gerade schnell".split())


def words(text):
    return re.findall(r"[a-z0-9]+", fold(text))


def about(text):
    """Did the user say what the call is about?"""
    return any(not _CALLISH.match(w) and w not in _FILL and number(w) is None for w in words(text))


_TELL = re.compile(r"erinner|remind|weck|wake|erzaehl|witz|joke|geschicht|story|\bsag|tell|bescheid|\bles|vorles|sing")


def _made_up(reason, text):
    """A reason that has no word in common with what was said, and nobody asked him to think of something."""
    said = [w[:5] for w in words(text) if len(w) > 3 and not _CALLISH.match(w)]
    return not _TELL.search(fold(text)) and not any(s in fold(reason) for s in said)


def fix_call(args, text):
    """The time comes from the user's own words, and a reason only if there was one."""
    args = dict(args)
    said = when(text)
    if said or not _TIMEY.search(fold(text)):
        for k in ("minutes", "time", "tomorrow"):
            args.pop(k, None)
        args.update({k: v for k, v in (said or {}).items() if v})
    if not about(text) or _made_up(args.get("reason") or "", text):
        args.pop("reason", None)
    return args


def fix_volume(args, text):
    """A model likes to say one step, which nobody hears."""
    args, s = dict(args), fold(text)
    if not any(number(w) is not None and w not in ("ein", "eine", "einen", "one") for w in words(text)):
        args.pop("steps", None)
        args.pop("percent", None)
        if re.search(r"bisschen|bissl|etwas|wenig|tick|stueck|\bbit\b|little|slightly", s):
            args["steps"] = 2
        elif re.search(r"\b(viel|deutlich|richtig|much|lot|way)\b", s):
            args["steps"] = 10
    return args


_SCREENISH = r"(?:monitor|bildschirm|bild schirm|screen|display)\w*"
_TALLISH = r"(?:hochkant\w*|hoch kant\w*|portrait|hauptmonitor|hauptbildschirm|haupt \w+)"


def _screen_words(text, sharing):
    s = " ".join(re.findall(r"[a-z0-9']+", fold(text)))
    m = re.search(rf"(?:\S+ ){{0,3}}(?:{_SCREENISH}|{_TALLISH})(?: (?:rechts|links|oben|unten|eins|zwei|one|two|\d))?", s)
    said = s if sharing else m[0] if m else ""
    return said, [k for yes, ks in eyes._clauses(said)[0] for k in ks] if said else []


def fix_screen(args, text, sharing=False, before="", last=None):
    """Which screen is meant stands in the user's own words, a small model mixes them up."""
    said, kinds = _screen_words(text, sharing)
    seen = None
    if not kinds and eyes._clauses(text) == ([(True, ["other"])], []):          # just "nein, den anderen"
        said, kinds = text, ["other"]
    try:
        if kinds == ["other"]:                  # not the one from a moment ago
            was = (last or {}).get("screen") or (_screen_words(before, False)[1] and _screen_words(before, False)[0])
            seen = eyes.choose(was)[1] if was else None
        if not kinds or kinds == ["other"] and not seen:
            return args
        return {**args, "screen": str(eyes.choose(said, seen)[0])}
    except ValueError:
        return args


_READS = re.compile(rf"^(?:was|what|what's|whats|lies|read|guck\w*|schau\w*|sieh|look|kannst du (?:lesen|sehen)).*\b(?:{_SCREENISH}|{_TALLISH}|"
                    r"fehlermeldung|fehler|error)\b|^(?:lies|read) .*\b(?:nachricht|message|text|mail|chat|seite|page)")


def reads(text):
    """A question about what is to be seen, which nobody can answer without looking."""
    return bool(_READS.search(" ".join(w for w in re.findall(r"[a-z0-9']+", fold(text)) if w not in _FILL)))


def clicks(text):
    """What to click on when the whole sentence is just that, else None."""
    m = re.fullmatch(r"\W*(?:(?:jarvis|bitte|mal|jetzt|und|dann)\W+)*(?:klick\w*|click)\s+(?:(?:bitte|mal|jetzt)\s+)*(?:auf|on)\s+(.{2,40}?)[.!\s]*", text, re.I)
    if not m or re.search(rf"\b(?:und|dann|and|then|{_SCREENISH}|{_TALLISH})\b", fold(m[1])):
        return None
    return re.sub(r"^(?:den|die|das|the)\s+", "", m[1], flags=re.I)


def several(text):
    """Does it sound like two orders in one sentence?"""
    return bool(re.search(r"\w+ \w+.* (?:und|dann|and|then) (?:dann |then )?\w+ \w+", fold(text)))


# -------------------------------------------------------- was it asked for?
_NOT = r"\b(nicht|nich|net|kein\w*|nie|niemals|not|dont|don t|never)\b"
_ASKED = {
    "lock_pc": r"sperr|\block",
    "close_window": r"schl(ie|o|i)|\bzu\b|zumach|\bweg|beend|\baus\b|ausmach|clos|kill|quit|exit|\braus\b",
    "minimize_all": r"desktop|minimi|klein|fenster|alle|window|weg|schreibtisch|show",
    "call_me": r"ruf|call|ring|klingel|weck|wake|erinner|remind|bescheid|meld|telefon|sag|handy|phone|tell",
    "hang_up": r"leg|tschue|tschau|ciao|bye|bis (dann|spaeter|morgen|bald|gleich|nachher)|hoer|ende|fertig|wars|war s|"
               r"war es|hang|schluss|nacht|nichts|nix|danke|reicht|gut|haus? rein|servus|later|beend|alles|thats all",
    "cancel_calls": r"loesch|nicht|nich|abbrech|brich|absag|sag|cancel|streich|weg|stop|vergiss|kein|brauch|entfern|delete|"
                    r"remove|zurueck|doch",
}
_KEYS = {"win+l": "lock_pc", "alt+f4": "close_window", "ctrl+w": "close_window", "strg+w": "close_window",
         "win+d": "minimize_all", "win+m": "minimize_all"}


def asked(tool, args, text, before=""):
    """Some things only happen when the user's own words ask for them, whatever the model thinks and
    whatever is written on the screen."""
    if tool == "press_keys":
        tool = _KEYS.get(str(args.get("keys", "")).lower().replace(" ", "").replace("windows", "win"), tool)
    s = " ".join(words(text))
    if tool in ("volume", "media") and re.search(_NOT + r" (?:so |noch )?(?:lauter|leiser|louder|quieter|stumm|pausier|weiter|skip)", s):
        return False
    if tool not in _ASKED:
        return True
    if tool in ("lock_pc", "hang_up") and re.search(_NOT, s) and re.search(_ASKED["lock_pc"] + r"|leg|hang", s):
        return False
    if re.search(_ASKED[tool], s):
        return True
    # "ja", "nochmal", "mach das": it was named one sentence earlier
    return bool(re.match(r"(ja|jo|jep|yes|genau|doch|ok|okay|nochmal|noch|mach|bitte|und|das|den|nein|ne)\b", s)
                and len(s.split()) <= 6 and re.search(_ASKED[tool], " ".join(words(before))))


# --------------------------------------------------------- the short commands
_IT = r"(?:es |das |die musik |musik |den ton |ton |den sound |die lautstaerke |it |that |the music |the volume )?"
_BIT = r"(?:noch )?(?:(?:ein |nen |a )?(?:bisschen|bissl|wenig|bit|little)|etwas|viel|much|noch)?"
_SONG = r"(?:lied|song|titel|track|musikstueck)"
_CAN = r"(?:(?:kannst|koenntest|can|could you) )?"
_QUICK = [(re.compile(rx), tool, args) for rx, tool, args in (
    (_CAN + r"(?:mach |stell |dreh |make )?" + _IT + r"(?:" + _BIT + r" )?(?:lauter|louder)(?: machen| stellen| drehen)?",
     "volume", {"action": "up"}),
    (_CAN + r"(?:mach |stell |dreh |make )?" + _IT + r"(?:" + _BIT + r" )?(?:leiser|quieter)(?: machen| stellen| drehen)?",
     "volume", {"action": "down"}),
    (r"turn (?:it|the volume|the music) up(?: a bit| a little)?", "volume", {"action": "up"}),
    (r"turn (?:it|the volume|the music) down(?: a bit| a little)?", "volume", {"action": "down"}),
    (r"(?:mach |schalt )?(?:den )?ton aus|(?:mach |schalt )?stumm(?: schalten)?|mute", "volume", {"action": "mute"}),
    (r"pause|pausier(?:e|en)?|(?:pausier|pausiere|pause) (?:die |the )?(?:musik|music)|(?:die )?musik (?:pause|pausieren)",
     "media", {"action": "playpause"}),
    (r"(?:mach |spiel )?(?:das |den |der )?(?:naechste[rsn]?|next) " + _SONG + r"|skip(?: (?:das|den|this|the))?(?: " + _SONG + ")?|"
     r"ueberspringen", "media", {"action": "next"}),
    (r"(?:mach |spiel )?(?:das |den |der )?(?:vorherige[rsn]?|previous) " + _SONG, "media", {"action": "prev"}),
    (r"scroll(?:e)? (?:" + _BIT + r" |weiter )?(?:runter|nach unten|down)", "mouse_scroll", {"amount": -5}),
    (r"scroll(?:e)? (?:" + _BIT + r" |weiter )?(?:hoch|rauf|nach oben|up)", "mouse_scroll", {"amount": 5}),
)]
_CLICK = re.compile(r"(doppel ?|rechts ?|double |right )?(?:klick|klicke|click)")
_CALL = re.compile(r"(?:ruf|rufe|ruff) mich (?:jetzt |sofort |gleich jetzt )?(?:an|ahn)|call me(?: now)?")
_CAN_CALL = re.compile(r"(?:kannst|koenntest) (?:du )?mich (?:auch |eigentlich |ueberhaupt )*(?:anrufen|an rufen)|can you call me")
_BYE = re.compile(r"(?:leg|lege) (?:jetzt )?auf|(?:du )?kannst (?:jetzt )?auflegen|auflegen|hang up|(?:und |dann |danke |vielen dank |das wars |das war s |das war es )*(?:tschuess|tschuss|tschau|"
                  r"ciao|bye|bye bye|goodbye|auf wiederhoeren|bis dann|bis spaeter|bis bald)")
_CLOCK = re.compile(r"(?:sag )?(?:mir )?(?:wie ?spaet (?:ist|haben wir) (?:es|wir)?|wie ?spaet (?:es ist|ist es|haben wir)|"
                    r"wie ?viel uhr (?:ist es|haben wir|es ist)|what time is it)")
_AGAIN = re.compile(r"(?:das |und )?(?:noch ?mal|noch einmal|again)(?: das)?")
REPEAT = ("volume", "media", "mouse_scroll", "press_keys", "mouse_click")


_RING = re.compile(r"\bruf\w* (?:\w+ ){0,2}mich\b.*\b(?:an|ahn)\b|\bmich\b.*\ban ?(?:zu ?)?ruf\w*|\b(?:call|ring|phone) me\b|"
                   r"\bklingel\w* (?:\w+ )?(?:mich|bei mir|durch)\b|\bruf\w* (?:\w+ )?(?:bei mir|durch)\b")
_TALK = re.compile(r"\b(?:hast|hat|hatte\w*|haben|habe|warum|wieso|weshalb|wann|wie|wenn|falls|sobald|angerufen|wuerde\w*|musst|"
                   r"why|when|how|if|did|have|called)\b")


def rings(text):
    """Does the user want to be called? Said outright, not asked about and not refused."""
    s = " ".join(words(text))
    if not _RING.search(s) or _TALK.search(s) or re.search(_NOT, s):
        return False
    return not re.search(r"\b(kannst|koenntest|can|could)\b", s) or bool(
        re.search(r"\b(jetzt|sofort|bitte|mal|kurz|gleich|now|please)\b", s) or when(text))


def quick(text, in_call=False, can_call=False, last=None):
    """(tool, args) for an unmistakable short command, ("clock", {}) or ("cancall", {}) for two questions, else None.
    The whole sentence has to fit, so one "nicht" is enough to leave it to the model."""
    if len(text) > 80:
        return None
    every = [w for w in words(text)]
    raw = " ".join(every)
    s = " ".join(w for w in every if w not in _FILL)
    s = re.sub(r"^(und |and )?(jetzt |dann |now |then )?", "", s)
    for rx, tool, args in _QUICK:
        if rx.fullmatch(s):
            return tool, fix_volume(args, text) if tool == "volume" else dict(args)
    if _CLOCK.fullmatch(s):
        return "clock", {}
    m = _CLICK.fullmatch(s)
    if m:
        kind = (m[1] or "").strip()
        return "mouse_click", {"double": True} if kind in ("doppel", "double") else {"button": "right"} if kind else {}
    if can_call and not in_call:
        if _CALL.fullmatch(s):
            return "call_me", {}
        if _CAN_CALL.fullmatch(raw.replace("jarvis ", "")):
            return "cancall", {}
        # "auf Discord", "auf dem Handy", "in zehn Minuten": all fine, only a reason is for the model to put into words
        if rings(text) and not about(text) and (when(text) or not _TIMEY.search(fold(text))):
            return "call_me", fix_call({}, text)
    if in_call and _BYE.fullmatch(s):
        return "hang_up", {}
    if last and last == ("media", {"action": "next"}) and re.fullmatch(r"(?:nein |ne |nee )?(?:wieder |go )?(?:zurueck|back)", s):
        return "media", {"action": "prev"}
    if last and _AGAIN.fullmatch(s) and last[0] in REPEAT:
        return last[0], dict(last[1])
    return None
