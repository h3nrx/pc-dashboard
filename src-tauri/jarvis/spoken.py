"""Writes a text the way it is said: "18:05 Uhr" -> "achtzehn Uhr fünf".

A voice reads digits, colons and units one by one and stumbles over them. Only what
is spoken goes through here, the dashboard still shows the original."""
import re

_DE = ("null eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf dreizehn vierzehn fünfzehn "
       "sechzehn siebzehn achtzehn neunzehn").split()
_DE10 = "- - zwanzig dreißig vierzig fünfzig".split()
_EN = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen "
       "sixteen seventeen eighteen nineteen").split()
_EN10 = "- - twenty thirty forty fifty".split()
_MONTHS = {"de": "Januar Februar März April Mai Juni Juli August September Oktober November Dezember".split(),
           "en": "January February March April May June July August September October November December".split()}
_EN_DAY = {1: "first", 2: "second", 3: "third", 5: "fifth", 8: "eighth", 9: "ninth", 12: "twelfth", 20: "twentieth",
           30: "thirtieth"}
_UNITS = {"de": {"°C": "Grad", "°": "Grad", "%": "Prozent", "GB": "Gigabyte", "MB": "Megabyte", "TB": "Terabyte",
                 "KB": "Kilobyte", "GHz": "Gigahertz", "MHz": "Megahertz", "Hz": "Hertz", "FPS": "Bilder pro Sekunde",
                 "fps": "Bilder pro Sekunde", "km/h": "Kilometer pro Stunde", "km": "Kilometer", "€": "Euro"},
          "en": {"°C": "degrees", "°": "degrees", "%": "percent", "GB": "gigabytes", "MB": "megabytes",
                 "TB": "terabytes", "KB": "kilobytes", "GHz": "gigahertz", "MHz": "megahertz", "Hz": "hertz",
                 "FPS": "frames per second", "fps": "frames per second", "km/h": "kilometers per hour",
                 "km": "kilometers", "€": "euros"}}
_TIME = r"(?<![\d:.,])([01]?\d|2[0-4]):([0-5]\d)(?![\d:]|[.,]\d)"


def _de(n):
    if n < 20:
        return _DE[n]
    one, ten = n % 10, _DE10[n // 10]
    return ("ein" if one == 1 else _DE[one]) + "und" + ten if one else ten


def _en(n):
    return _EN[n] if n < 20 else _EN10[n // 10] + ("-" + _EN[n % 10] if n % 10 else "")


def _clock_de(m):
    h, mins = int(m[1]), int(m[2])
    return ("ein" if h == 1 else _de(h)) + " Uhr" + (" " + _de(mins) if mins else "")


def _clock_en(m):
    h, mins, half = int(m[1]), int(m[2]), (m[3] or "").lower().replace(".", "")
    if half:
        half = " a m" if half == "am" else " p m"
    if not mins:
        if h in (0, 24):
            return "midnight"
        return _en(h % 12 or 12) + (half or (" o'clock" if h <= 12 else " p m"))
    return _en(h if h <= 12 and h else h % 12 or 12) + (" oh " if mins < 10 else " ") + _en(mins) + \
        (half or (" p m" if h > 12 else ""))


def _day_de(m):
    d, mon = int(m[2]), int(m[3])
    if not (1 <= d <= 31 and 1 <= mon <= 12):
        return m[0]
    word = {1: "erste", 3: "dritte", 7: "siebte", 8: "achte"}.get(d) or _de(d) + ("te" if d < 20 else "ste")
    # "am fünften", but "heute ist der fünfte"
    return m[1] + word + ("n" if m[1].strip().lower() in ("am", "den", "dem", "vom", "zum", "bis", "ab", "seit") else "") \
        + " " + _MONTHS["de"][mon - 1] + (" " + m[4] if m[4] else "")


def _day_en(m):
    d, mon = int(m[3]), int(m[2])
    if not (1 <= d <= 31 and 1 <= mon <= 12):
        return m[0]
    ten = "" if d < 21 or d == 30 else _EN10[d // 10] + "-"
    k = d % 10 if ten else d
    return f"{_MONTHS['en'][mon - 1]} {ten}{_EN_DAY.get(k) or _en(k) + 'th'} {m[1]}"


def spoken(text, lang):
    lang = "de" if lang == "de" else "en"
    if lang == "de":
        # also "um 18 Uhr", "18:05 Uhr" and "18.05 Uhr", which German writes too
        text = re.sub(r"(?<![\d:.,])([01]?\d|2[0-4])\.([0-5]\d)(?=\s*Uhr\b)", r"\1:\2", text)
        text = re.sub(_TIME + r"(?:\s*Uhr\b)?", _clock_de, text)
        text = re.sub(r"(?<![\d:.,])([01]?\d|2[0-4]) Uhr(?: ([0-5]?\d)\b(?! ?(?:Minuten|Sekunden|Stunden|%|Grad|Prozent)))?",
                      lambda m: _clock_de({1: m[1], 2: m[2] or 0}), text)
        text = re.sub(r"(\b[A-Za-zäöü]+ |^|)(?<![\d.,])\b(\d{1,2})\.(\d{1,2})\.(\d{4})?(?!\d)", _day_de, text)
        text = re.sub(r"(?<![\d.])(\d+)\.(\d{1,2})(?![\d.]|\.\d)", r"\1,\2", text)          # 14.2 -> 14,2
    else:
        text = re.sub(_TIME + r"(?:\s*([ap]\.?m\b\.?))?", _clock_en, text, flags=re.I)
        text = re.sub(r"\b(\d{4})-(\d\d)-(\d\d)\b", _day_en, text)
    for unit, word in _UNITS[lang].items():
        text = re.sub(r"(?<=\d)\s*" + re.escape(unit) + r"(?![A-Za-z/])", " " + word, text)
    return re.sub(r"[*_`#]+", "", text)
