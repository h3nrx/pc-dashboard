"""python src-tauri/tests/test_spoken.py - are times and numbers written the way one says them?"""
import os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jarvis"))
sys.dont_write_bytecode = True
from spoken import spoken

for lang, said, want in (
    ("de", "Es ist 18:05 Uhr.", "Es ist achtzehn Uhr fünf."),
    ("de", "Es ist 11:43.", "Es ist elf Uhr dreiundvierzig."),
    ("de", "Um 01:00 Uhr", "Um ein Uhr"), ("de", "Um 1:21 Uhr", "Um ein Uhr einundzwanzig"),
    ("de", "00:07 Uhr", "null Uhr sieben"), ("de", "um 18 Uhr, Sir", "um achtzehn Uhr, Sir"),
    ("de", "um 18 Uhr 30", "um achtzehn Uhr dreißig"), ("de", "18.30 Uhr", "achtzehn Uhr dreißig"),
    ("de", "Um 8 Uhr 20 Minuten warten", "Um acht Uhr 20 Minuten warten"),
    ("de", "von 9:15 bis 10:00 Uhr", "von neun Uhr fünfzehn bis zehn Uhr"),
    ("de", "am 26.12. um 11:38", "am sechsundzwanzigsten Dezember um elf Uhr achtunddreißig"),
    ("de", "Heute ist der 1.3.2027.", "Heute ist der erste März 2027."), ("de", "am 7.7.", "am siebten Juli"),
    ("de", "14.2 GB von 31,8 GB frei", "14,2 Gigabyte von 31,8 Gigabyte frei"),
    ("de", "CPU 23% bei 51°C und 4.7 GHz", "CPU 23 Prozent bei 51 Grad und 4,7 Gigahertz"),
    ("de", "Das Format 16:9 und 2:1", "Das Format 16:9 und 2:1"), ("de", "Version 1.2.0", "Version 1.2.0"),
    ("de", "1:23:45", "1:23:45"), ("de", "99.99.", "99.99."), ("de", "192.168.1.10", "192.168.1.10"),
    ("de", "Das macht 3.500 Euro", "Das macht 3.500 Euro"), ("de", "Ich habe **alles** erledigt.", "Ich habe alles erledigt."),
    ("en", "It is 18:05.", "It is six oh five p m."), ("en", "at 9:00", "at nine o'clock"),
    ("en", "at 7:30 pm", "at seven thirty p m"), ("en", "12:15", "twelve fifteen"), ("en", "00:00", "midnight"),
    ("en", "2026-12-25", "December twenty-fifth 2026"), ("en", "71% full, 14.2 GB", "71 percent full, 14.2 gigabytes"),
):
    got = spoken(said, lang)
    assert got == want, (said, got, want)
print("spoken: all fine")
