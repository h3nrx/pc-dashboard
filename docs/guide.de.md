# PC Dashboard · Handbuch

[Projektübersicht](../README.de.md) · [English](guide.md) · [Changelog](../CHANGELOG.md)

## Funktionen

### Übersicht

- CPU, Arbeitsspeicher und Grafikkarte live, mit kleinen Verläufen
- Jedes Laufwerk mit freiem und belegtem Platz
- Laufzeit und Kacheln für Clips, Aufräumen und Autostart

### Gaming

- Fadenkreuz-Overlay: Form, Farbe, Größe, Dicke, Abstand, Deckkraft, Mittelpunkt, Umrandung
- An und aus per Hotkey (`Strg + Umschalt + X`), in randlosen und Fenster-Spielen
- Ping zu jedem Server, mit Durchschnitt, Jitter und Paketverlust

### Clips

- Die letzten Sekunden speichern (bis zu 10 Minuten) mit `F9`
- Lange Aufnahmen mit `F10`, Hauptbildschirm mit Ton, Mikrofon optional
- Nutzt die Grafikkarte (NVIDIA, AMD oder Intel), die CPU nur als letzte Wahl
- Einfacher Editor: kürzen, teilen, Teile löschen oder stumm schalten, rückgängig
- Dein Mikrofon nachträglich aus einem fertigen Clip entfernen (bei Clips mit Mikrofon, die ab dieser Version aufgenommen wurden)

### Sound

- Was gerade läuft (Spotify oder alles, was Windows kennt), mit Cover und Steuerung
- Lautstärkeregler und Stummschalten für jede App

### Speicher und Autostart

- Müll finden: alte Temp-Dateien, Absturzberichte, alte Installer, immer in den Papierkorb
- Die größten Ordner auf `C:`
- Den Downloads-Ordner nach Typ sortieren, mit Rückgängig, oder automatisch
- Sehen und umschalten, was mit Windows startet

### Notizen, To-dos und Kalender

- Haftnotizen über allem, mit Checklisten und Durchklick-Modus für Spiele
- To-dos mit Fälligkeit und Erinnerung
- Kalender mit Tag-, Wochen-, Monats- und Jahresansicht
- Sync in beide Richtungen mit dem Apple-Kalender über iCloud

### AirPlay

- iPad oder iPhone auf diesen PC spiegeln, mit Ton
- Dreht sich mit dem iPad, Vollbild, immer im Vordergrund, bis 4K
- Ein neues Gerät gibt einmal einen 4-stelligen Code ein

### Deck

- Ein altes Handy oder Tablet als Fernbedienung: QR-Code scannen, Passwort eingeben, fertig
- Clips speichern, Live-Ping deines Spiels, Lautstärke pro App, To-dos, Sperren und Energie sparen
- Zwischen Seiten wischen, läuft vom Home-Bildschirm im Vollbild, nur in deinem Heimnetz
- Auf dem Steam Deck im Browser öffnen. Im Querformat stehen die Karten nebeneinander. Mit `Bild ↑` und `Bild ↓` wechselst du die Seite, mit `↑`, `↓` und `Enter` bedienst du die Aktionen. In Steam Input kannst du diese Tasten auf den Controller legen.
- Steam-Bibliothek, Big Picture, Datei-Explorer und Task-Manager auf dem PC öffnen, freien Speicher prüfen und PC Dashboard aktualisieren

### Jarvis (optional)

- Sprachassistent: Taste oder Maustaste halten und sprechen
- Läuft kostenlos auf deinem PC oder online mit deinen eigenen Keys
- Ruft dich über Discord an, wenn du es sagst, oder bei Terminen und To-dos
- Öffnet Apps und Websites, steuert Medien, Lautstärke und Fenster
- Sieht den Bildschirm: „klick auf Speichern“, „was steht in der Meldung?“ (mit dem Gehirn auf deinem PC, das Bild verlässt ihn nie)
- Teilt im Anruf deinen Bildschirm mit dir

### Desktop-Widgets

- Eine Uhr und PC-Werte live direkt auf dem Hintergrund, unter allen Fenstern
- Frei verschiebbar, drei Größen, dunkle Karte optional

### Überall

- Vier Looks (Chrome, Weihnachten, Regen, Wald) oder dein eigenes Bild, eine Seitenleiste, die sich auf Symbole verkleinert, jeder Tab ausblendbar, alles im Tab **Anpassen**
- Jede Fenstergröße, auch auf einem Hochkant-Monitor. Strg und Mausrad machen alles größer oder kleiner (60 bis 160 %), Strg+0 setzt es zurück
- Englisch und Deutsch

## Installation

**Du brauchst:** Windows 10 oder 11 (64-Bit). Clips und AirPlay laden einmal einen Rekorder herunter (rund 37 MB), alles andere geht sofort.

1. Lade **`PC-Dashboard.exe`** aus dem [neuesten Release](https://github.com/h3nrx/pc-dashboard/releases/latest) herunter.
2. Leg sie in einen eigenen Ordner, zum Beispiel `Dokumente\PC Dashboard`, und starte sie. Updates ersetzen die Datei in diesem Ordner.
3. Die `.exe` ist nicht signiert, deshalb warnt Windows SmartScreen beim ersten Start eventuell: **Weitere Informationen → Trotzdem ausführen**.

Einstellungen, Notizen und Kalender liegen in `%LOCALAPPDATA%\pc-dashboard`. Clips landen in `Videos\PC Dashboard Clips`, außer du wählst einen anderen Ordner.

> [!TIP]
> Unter **Einstellungen** kannst du die App mit Windows starten, im Hintergrund starten und beim Schließen im Infobereich weiterlaufen lassen.

<details>
<summary>Clips und der Rekorder</summary>

Wenn du Clips zum ersten Mal einschaltest, lädt die App [ffmpeg](https://github.com/GyanD/codexffmpeg) (GPL) von GitHub und prüft es gegen eine feste SHA-256-Prüfsumme. AirPlay nutzt denselben Rekorder für Bild und Ton.

- Der Video-Encoder wird einmal mit einem kurzen Test gewählt: zuerst NVIDIA, AMD oder Intel, die CPU nur, wenn keine davon funktioniert.
- Nach drei Fehlern in zehn Minuten schaltet sich Clippen selbst ab und sagt dir, warum.
- Ab Windows 10 Version 2004 landet der Clip-Ton nicht mit in deinen Clips.

</details>

<details>
<summary>Apple-Kalender</summary>

1. Auf [account.apple.com](https://account.apple.com) unter **Anmeldung und Sicherheit → Anwendungsspezifische Passwörter** eins erstellen (Zwei-Faktor-Authentifizierung muss an sein).
2. In der App **Kalender** öffnen und Apple-ID und dieses Passwort eintragen.

Das Passwort wird von Windows verschlüsselt (DPAPI), nur für dein Windows-Konto. Wiederholte Termine vom iPhone werden angezeigt, lassen sich aber nur am iPhone ändern.

</details>

<details>
<summary>Jarvis</summary>

Klick auf die Jarvis-Karte in der Übersicht, um ihn einzurichten. Er braucht [Python](https://www.python.org/downloads/), und zwar Version 3.12 bis 3.14 für die Teile, die auf deinem PC laufen. Jeder Teil kann auf deinem PC oder online laufen:

| Teil | Auf diesem PC | Online |
| --- | --- | --- |
| Gehirn | Qwen 4B mit Ollama, 5,2 GB, am besten mit einer Grafikkarte ab 6 GB | [Groq](https://console.groq.com/keys), braucht einen Key |
| Ohren | Whisper, 0,6 GB | Groq, gleicher Key |
| Stimme | Piper, 0,3 GB | [ElevenLabs](https://elevenlabs.io/app/settings/api-keys), braucht einen Key |

Was auf deinem PC läuft, ist kostenlos, hat kein Limit und schickt nichts raus. Es wird geladen, wenn du sprichst, und nach fünf ruhigen Minuten wieder entladen. Ohne Stimme antwortet Jarvis als Text. Jarvis kann nur eine feste Liste von Aktionen nutzen, etwa Apps öffnen, tippen, Medientasten oder den PC sperren. Befehle ausführen kann er nicht.

**Anrufe.** Jarvis kann dich über Discord anrufen. Sag „ruf mich in 20 Minuten an, die Pizza ist fertig“ oder schalte Anrufe für Termine und To-dos ein. Er sagt, warum er anruft, dann könnt ihr reden. Hebst du nicht ab, schreibt er dir. Dein PC muss dafür an sein.

> Discord erlaubt nicht, dass Programme einen normalen Account benutzen, und kann ihn jederzeit sperren. Nimm nur einen Account, der extra für Jarvis ist, nie deinen eigenen.

1. Mach einen zweiten Discord-Account für Jarvis und füge ihn als Freund hinzu.
2. Lade in „Jarvis einrichten“ die Discord-Anrufe herunter.
3. Melde dich mit Jarvis' Account in einem privaten Browserfenster auf discord.com/app an. Drück `F12`, öffne „Netzwerk“, klick auf irgendeinen Chat, wähl eine Anfrage namens „messages“ und kopiere den Wert von „authorization“ unter „Anfrage-Header“. Das ist der Token.
4. Füg ihn ein, klick auf „Verbinden“ und wähl dich aus. „Testanruf“ probiert es aus. Schließ das private Fenster, ohne dich abzumelden, sonst wird der Token ungültig.

Der Token ist so viel wert wie das Passwort. Schick ihn nie jemandem. Er wird verschlüsselt für deinen Windows-Benutzer gespeichert.

</details>

<details>
<summary>AirPlay</summary>

AirPlay einschalten, dann am iPad oder iPhone: **Kontrollzentrum → Bildschirmsynchronisierung** → diesen PC wählen. Beide müssen im selben WLAN sein, und Windows fragt einmal, ob die App durch die Firewall darf. Solange AirPlay aus ist, ist der PC im Netzwerk auch nicht sichtbar.

</details>

## Updates

Die App sucht einmal pro Stunde nach einer neuen Version und zeigt dann einen Punkt neben **Einstellungen**. Öffne **Einstellungen → Updates** und klick auf **Installieren**.

1. Die neue Version wird aus den GitHub-Releases dieses Repos geladen.
2. Größe und SHA-256-Prüfsumme werden mit dem verglichen, was GitHub für die Datei angibt.
3. Die laufende App wird gegen die neue getauscht und startet neu. Klappt das nicht, kommt die alte Version zurück.

## So funktioniert's

```mermaid
flowchart LR
  ui[Fenster · HTML, CSS, JS] <-->|Tauri-Befehle| core[Kern · Rust]
  core --> win[Windows-APIs<br>Werte, Audio, Medien, Hotkeys]
  core --> rec[ffmpeg<br>Clips + AirPlay-Bild]
  core --> ov[Overlays<br>Fadenkreuz, Notizen, Erinnerungen]
  core --> ap[AirPlay-Empfänger<br>mDNS, RTSP, FairPlay]
  core <-->|CalDAV| icloud[(iCloud)]
  core --> jarvis[Jarvis · Python]
  jarvis <--> apis[(Dieser PC · Groq · ElevenLabs · Discord)]
```

- Gebaut mit **[Tauri 2](https://tauri.app)**: ein kleiner Rust-Kern und eine Web-Oberfläche, eine statische `.exe` ohne zusätzliche Laufzeitumgebungen.
- Werte, Lautstärke, Medien und Hotkeys kommen direkt aus den Windows-APIs. Die Grafikkarte wird über `nvidia-smi` oder dieselben Zähler wie im Task-Manager gelesen.
- Der AirPlay-Empfänger ist in Rust geschrieben und orientiert sich an [UxPlay](https://github.com/FDH2/UxPlay). Nur der FairPlay-Teil ist C (`src-tauri/playfair`).

<details>
<summary>Ordneraufbau</summary>

```
ui/                 das Fenster: index.html, style.css, app.js, features.js, plan.js, i18n.js
src-tauri/
  src/              Rust-Kern
    clips.rs        Clips, Aufnahmen, Editor
    overlay.rs      Fadenkreuz und Haftnotizen
    plan/           To-dos, Kalender, Erinnerungen, iCloud (CalDAV)
    airplay/        AirPlay-Empfänger
    deck.rs         Deck: die Fernbedienungs-Seite fürs Handy oder Tablet
  deck/             die Deck-Seite selbst
    update.rs       Updates in der App und der Rekorder-Download
  jarvis/           Sprachassistent (Python), wird zur Laufzeit entpackt
  playfair/         FairPlay-Entschlüsselung (GPL-3.0)
CHANGELOG.md        was sich in jeder Version geändert hat
```

</details>

<details>
<summary>Selbst bauen</summary>

Du brauchst [Rust](https://rustup.rs) mit der MSVC-Toolchain und die Visual Studio Build Tools (C++).

```powershell
cd src-tauri
cargo build --release
```

Die App liegt danach unter `src-tauri\target\release\pc-dashboard.exe`.

</details>

## Privatsphäre

- Kein Konto, keine Telemetrie. Online geht die App nur für Updates, den Rekorder-Download, Ping, iCloud (wenn du es verbindest) und Jarvis (wenn du es einrichtest).
- Aufräumen verschiebt Dateien immer in den Papierkorb, nichts wird endgültig gelöscht.
- Mit den Teilen auf deinem PC verlässt nichts, was du Jarvis sagst, den PC. Anrufe laufen über Discord.
- Passwörter und API-Schlüssel bleiben auf deinem PC.
- Das Deck läuft nur, solange du es einschaltest: eine kleine Seite in deinem Heimnetz, hinter deinem Passwort. Nichts geht übers Internet.

## Lizenz

[GPL-3.0](../LICENSE). Die AirPlay-Spiegelung nutzt den FairPlay-Code aus [UxPlay](https://github.com/FDH2/UxPlay) / RPiPlay / shairplay, der ebenfalls unter GPL-3.0 steht.

Alle Hintergründe sind CC0: [Weihnachten](https://www.rawpixel.com/image/5965452/photo-image-christmas-public-domain-nature), [Regen](https://pxhere.com/en/photo/948854), [Wald](https://pxhere.com/en/photo/100653).

## Screenshots

- [Die Übersicht mit Laufwerk, Jarvis, CPU, Arbeitsspeicher und Grafikkarte](../.github/assets/overview.jpg)
- [Fadenkreuz und Ping](../.github/assets/gaming.jpg)
- [Wiedergabe und Lautstärke pro App](../.github/assets/sound.jpg)
- [Kalender mit Apple-Kalender-Sync](../.github/assets/calendar.jpg)
- [Clips](../.github/assets/clips.jpg)
- [To-dos](../.github/assets/todos.jpg)
