<div align="center">

[English](README.md) · **Deutsch**

<img src="src-tauri/icons/icon.png" width="88" alt="PC Dashboard Logo">

# PC Dashboard

**Ein ruhiges Fenster für alles auf deinem Windows-PC.**<br>
Live-Werte, Bildschirm-Clips, Fadenkreuz und Ping für Spiele, Lautstärke pro App, Notizen, To-dos, ein Kalender, AirPlay vom iPad, Desktop-Widgets und ein altes Handy als Fernbedienung.

[![Release](https://img.shields.io/github/v/release/h3nrx/pc-dashboard?style=flat-square&color=111&label=release)](https://github.com/h3nrx/pc-dashboard/releases/latest)
[![Lizenz](https://img.shields.io/badge/Lizenz-GPL--3.0-111?style=flat-square)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows_10_·_11-111?style=flat-square&logo=windows&logoColor=white)](#installation)
[![Tauri](https://img.shields.io/badge/Tauri_2-111?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-111?style=flat-square&logo=rust&logoColor=white)](#so-funktionierts)
[![Sprachen](https://img.shields.io/badge/English_·_Deutsch-111?style=flat-square)](#funktionen)

[Funktionen](#funktionen) · [Installation](#installation) · [Updates](#updates) · [So funktioniert's](#so-funktionierts) · [Privatsphäre](#privatsphäre) · [Lizenz](#lizenz) · [Changelog](CHANGELOG.md)

<br>

<img src=".github/assets/overview.jpg" alt="Die Übersicht mit Laufwerk, Jarvis, CPU, Arbeitsspeicher und Grafikkarte" width="100%">

</div>

<br>

## Warum

Task-Manager, ein Clip-Programm, eine Fadenkreuz-App, der Lautstärkemixer, Haftnotizen und ein Kalender: Das sind ein halbes Dutzend Programme für Dinge, die man jeden Tag braucht. PC Dashboard packt sie in **eine kleine App**, die mit Windows startet, still im Infobereich wartet und nur etwas tut, wenn du es willst. Eine einzige `.exe`, kein Installer, kein Konto.

<br>

## Funktionen

<table>
<tr>
<td width="50%" valign="top">

**📊 Übersicht**
- CPU, Arbeitsspeicher und Grafikkarte live, mit kleinen Verläufen
- Jedes Laufwerk mit freiem und belegtem Platz
- Laufzeit und Kacheln für Clips, Aufräumen und Autostart

**🎮 Gaming**
- Fadenkreuz-Overlay: Form, Farbe, Größe, Dicke, Abstand, Deckkraft, Mittelpunkt, Umrandung
- An und aus per Hotkey (`Strg + Umschalt + X`), in randlosen und Fenster-Spielen
- Ping zu jedem Server, mit Durchschnitt, Jitter und Paketverlust

**🎬 Clips**
- Die letzten Sekunden speichern (bis zu 10 Minuten) mit `F9`
- Lange Aufnahmen mit `F10`, Hauptbildschirm mit Ton, Mikrofon optional
- Nutzt die Grafikkarte (NVIDIA, AMD oder Intel), die CPU nur als letzte Wahl
- Einfacher Editor: kürzen, teilen, Teile löschen oder stumm schalten, rückgängig

**🔊 Sound**
- Was gerade läuft (Spotify oder alles, was Windows kennt), mit Cover und Steuerung
- Lautstärkeregler und Stummschalten für jede App

</td>
<td width="50%" valign="top">

**🧹 Speicher und Autostart**
- Müll finden: alte Temp-Dateien, Absturzberichte, alte Installer, immer in den Papierkorb
- Die größten Ordner auf `C:`
- Den Downloads-Ordner nach Typ sortieren, mit Rückgängig, oder automatisch
- Sehen und umschalten, was mit Windows startet

**🗓️ Notizen, To-dos und Kalender**
- Haftnotizen über allem, mit Checklisten und Durchklick-Modus für Spiele
- To-dos mit Fälligkeit und Erinnerung
- Kalender mit Tag-, Wochen-, Monats- und Jahresansicht
- Sync in beide Richtungen mit dem Apple-Kalender über iCloud

**📱 AirPlay**
- iPad oder iPhone auf diesen PC spiegeln, mit Ton
- Dreht sich mit dem iPad, Vollbild, immer im Vordergrund, bis 4K
- Ein neues Gerät gibt einmal einen 4-stelligen Code ein

**📲 Deck**
- Ein altes Handy oder Tablet als Fernbedienung: QR-Code scannen, Passwort eingeben, fertig
- Clips speichern, Live-Ping deines Spiels, Lautstärke pro App, To-dos, Sperren und Energie sparen
- Zwischen Seiten wischen, läuft vom Home-Bildschirm im Vollbild, nur in deinem Heimnetz
- Auf dem Steam Deck im Browser öffnen. Im Querformat stehen die Karten nebeneinander. Mit `Bild ↑` und `Bild ↓` wechselst du die Seite, mit `↑`, `↓` und `Enter` bedienst du die Aktionen. In Steam Input kannst du diese Tasten auf den Controller legen.
- Steam-Bibliothek, Big Picture, Datei-Explorer und Task-Manager auf dem PC öffnen, freien Speicher prüfen und PC Dashboard aktualisieren

**🎙️ Jarvis (optional)**
- Sprachassistent: Taste oder Maustaste halten und sprechen
- Öffnet Apps und Websites, steuert Medien, Lautstärke und Fenster

**🖥️ Desktop-Widgets**
- Eine Uhr und PC-Werte live direkt auf dem Hintergrund, unter allen Fenstern
- Frei verschiebbar, drei Größen, dunkle Karte optional

**✨ Überall**
- Vier Looks (Chrome, Weihnachten, Regen, Wald) oder dein eigenes Bild, eine Seitenleiste, die sich auf Symbole verkleinert, jeder Tab ausblendbar, alles im Tab **Anpassen**
- Englisch und Deutsch

</td>
</tr>
</table>

<br>

<div align="center">
<img src=".github/assets/gaming.jpg" alt="Fadenkreuz und Ping" width="49%">
<img src=".github/assets/sound.jpg" alt="Wiedergabe und Lautstärke pro App" width="49%">
</div>

<br>

## Installation

**Du brauchst:** Windows 10 oder 11 (64-Bit). Clips und AirPlay laden einmal einen Rekorder herunter (rund 37 MB), alles andere geht sofort.

1. Lade **`PC-Dashboard.exe`** aus dem [neuesten Release](https://github.com/h3nrx/pc-dashboard/releases/latest) herunter.
2. Leg sie in einen eigenen Ordner, zum Beispiel `Dokumente\PC Dashboard`, und starte sie. Updates ersetzen die Datei in diesem Ordner.
3. Die `.exe` ist nicht signiert, deshalb warnt Windows SmartScreen beim ersten Start eventuell: **Weitere Informationen → Trotzdem ausführen**.

Einstellungen, Notizen und Kalender liegen in `%LOCALAPPDATA%\pc-dashboard`. Clips landen in `Videos\PC Dashboard Clips`, außer du wählst einen anderen Ordner.

> [!TIP]
> Unter **Einstellungen** kannst du die App mit Windows starten, im Hintergrund starten und beim Schließen im Infobereich weiterlaufen lassen.

<details>
<summary><b>Clips und der Rekorder</b></summary>

<br>

Wenn du Clips zum ersten Mal einschaltest, lädt die App [ffmpeg](https://github.com/GyanD/codexffmpeg) (GPL) von GitHub und prüft es gegen eine feste SHA-256-Prüfsumme. AirPlay nutzt denselben Rekorder für Bild und Ton.

- Der Video-Encoder wird einmal mit einem kurzen Test gewählt: zuerst NVIDIA, AMD oder Intel, die CPU nur, wenn keine davon funktioniert.
- Nach drei Fehlern in zehn Minuten schaltet sich Clippen selbst ab und sagt dir, warum.
- Ab Windows 10 Version 2004 landet der Clip-Ton nicht mit in deinen Clips.

</details>

<details>
<summary><b>Apple-Kalender</b></summary>

<br>

1. Auf [account.apple.com](https://account.apple.com) unter **Anmeldung und Sicherheit → Anwendungsspezifische Passwörter** eins erstellen (Zwei-Faktor-Authentifizierung muss an sein).
2. In der App **Kalender** öffnen und Apple-ID und dieses Passwort eintragen.

Das Passwort wird von Windows verschlüsselt (DPAPI), nur für dein Windows-Konto. Wiederholte Termine vom iPhone werden angezeigt, lassen sich aber nur am iPhone ändern.

</details>

<details>
<summary><b>Jarvis</b></summary>

<br>

Jarvis braucht [Python](https://www.python.org/downloads/) und deine eigenen API-Schlüssel:

- **[Groq](https://console.groq.com/keys)** zum Verstehen und Antworten (nötig)
- **[ElevenLabs](https://elevenlabs.io/app/settings/api-keys)** für die Stimme (optional, ohne antwortet Jarvis als Text)

Klick auf die Jarvis-Karte in der Übersicht, um die Schlüssel einzutragen und eine Sprechtaste zu wählen. Die Schlüssel bleiben nur auf deinem PC. Jarvis kann nur eine feste Liste von Aktionen nutzen, etwa Apps öffnen, tippen, Medientasten oder den PC sperren. Befehle ausführen kann es nicht.

</details>

<details>
<summary><b>AirPlay</b></summary>

<br>

AirPlay einschalten, dann am iPad oder iPhone: **Kontrollzentrum → Bildschirmsynchronisierung** → diesen PC wählen. Beide müssen im selben WLAN sein, und Windows fragt einmal, ob die App durch die Firewall darf. Solange AirPlay aus ist, ist der PC im Netzwerk auch nicht sichtbar.

</details>

<br>

<div align="center">
<img src=".github/assets/calendar.jpg" alt="Kalender mit Apple-Kalender-Sync" width="100%">
<sub>Der Kalender, in beide Richtungen mit dem Apple-Kalender verbunden.</sub>
</div>

<br>

## Updates

Die App sucht einmal pro Stunde nach einer neuen Version und zeigt dann einen Punkt neben **Einstellungen**. Öffne **Einstellungen → Updates** und klick auf **Installieren**.

1. Die neue Version wird aus den GitHub-Releases dieses Repos geladen.
2. Größe und SHA-256-Prüfsumme werden mit dem verglichen, was GitHub für die Datei angibt.
3. Die laufende App wird gegen die neue getauscht und startet neu. Klappt das nicht, kommt die alte Version zurück.

<br>

<div align="center">
<img src=".github/assets/clips.jpg" alt="Clips" width="49%">
<img src=".github/assets/todos.jpg" alt="To-dos" width="49%">
</div>

<br>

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
  jarvis <--> apis[(Groq · ElevenLabs)]
```

- Gebaut mit **[Tauri 2](https://tauri.app)**: ein kleiner Rust-Kern und eine Web-Oberfläche, eine statische `.exe` ohne zusätzliche Laufzeitumgebungen.
- Werte, Lautstärke, Medien und Hotkeys kommen direkt aus den Windows-APIs. Die Grafikkarte wird über `nvidia-smi` oder dieselben Zähler wie im Task-Manager gelesen.
- Der AirPlay-Empfänger ist in Rust geschrieben und orientiert sich an [UxPlay](https://github.com/FDH2/UxPlay). Nur der FairPlay-Teil ist C (`src-tauri/playfair`).

<details>
<summary><b>Ordneraufbau</b></summary>

<br>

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
<summary><b>Selbst bauen</b></summary>

<br>

Du brauchst [Rust](https://rustup.rs) mit der MSVC-Toolchain und die Visual Studio Build Tools (C++).

```powershell
cd src-tauri
cargo build --release
```

Die App liegt danach unter `src-tauri\target\release\pc-dashboard.exe`.

</details>

<br>

## Privatsphäre

- Kein Konto, keine Telemetrie. Online geht die App nur für Updates, den Rekorder-Download, Ping, iCloud (wenn du es verbindest) und Jarvis (wenn du es einrichtest).
- Aufräumen verschiebt Dateien immer in den Papierkorb, nichts wird endgültig gelöscht.
- Passwörter und API-Schlüssel bleiben auf deinem PC.
- Das Deck läuft nur, solange du es einschaltest: eine kleine Seite in deinem Heimnetz, hinter deinem Passwort. Nichts geht übers Internet.

<br>

## Lizenz

[GPL-3.0](LICENSE). Die AirPlay-Spiegelung nutzt den FairPlay-Code aus [UxPlay](https://github.com/FDH2/UxPlay) / RPiPlay / shairplay, der ebenfalls unter GPL-3.0 steht.

Alle Hintergründe sind CC0: [Weihnachten](https://www.rawpixel.com/image/5965452/photo-image-christmas-public-domain-nature), [Regen](https://pxhere.com/en/photo/948854), [Wald](https://pxhere.com/en/photo/100653).
