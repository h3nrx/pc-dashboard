<div align="center">

**English** · [Deutsch](README.de.md)

<img src="src-tauri/icons/icon.png" width="88" alt="PC Dashboard logo">

# PC Dashboard

**One calm window for everything on your Windows PC.**<br>
Live stats, screen clips, a crosshair and ping for games, volume per app, notes, to-dos, a calendar, AirPlay from your iPad, desktop widgets and an old phone as a remote.

[![Release](https://img.shields.io/github/v/release/h3nrx/pc-dashboard?style=flat-square&color=111&label=release)](https://github.com/h3nrx/pc-dashboard/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-111?style=flat-square)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows_10_·_11-111?style=flat-square&logo=windows&logoColor=white)](#install)
[![Tauri](https://img.shields.io/badge/Tauri_2-111?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-111?style=flat-square&logo=rust&logoColor=white)](#how-it-works)
[![Languages](https://img.shields.io/badge/English_·_Deutsch-111?style=flat-square)](#features)

[Features](#features) · [Install](#install) · [Updates](#updates) · [How it works](#how-it-works) · [Privacy](#privacy) · [License](#license) · [Changelog](CHANGELOG.md)

<br>

<img src=".github/assets/overview.jpg" alt="The overview with drive, Jarvis, CPU, memory and GPU" width="100%">

</div>

<br>

## Why

Task Manager, a clipping tool, a crosshair app, the volume mixer, sticky notes and a calendar: that's half a dozen programs for things you use every day. PC Dashboard puts them into **one small app** that starts with Windows, sits quietly in the tray and only does something when you ask. A single `.exe`, no installer, no account.

<br>

## Features

<table>
<tr>
<td width="50%" valign="top">

**📊 Overview**
- CPU, memory and GPU live, with small graphs
- Every drive with free and used space
- Uptime, and tiles for clips, clean-up and startup apps

**🎮 Gaming**
- Crosshair overlay: shape, color, size, thickness, gap, opacity, center dot, outline
- On and off with a hotkey (`Ctrl + Shift + X`), in borderless and windowed games
- Ping to any server, with average, jitter and packet loss

**🎬 Clips**
- Save the last seconds (up to 10 minutes) with `F9`
- Long recordings with `F10`, main screen with sound, optional microphone
- Uses the graphics card (NVIDIA, AMD or Intel), CPU only as a last resort
- Simple editor: trim, split, delete or mute parts, undo

**🔊 Sound**
- What's playing (Spotify or anything else Windows knows), with cover and controls
- A volume slider and mute for every app

</td>
<td width="50%" valign="top">

**🧹 Storage and startup**
- Find junk: old temp files, crash dumps, old installers, always to the Recycle Bin
- The biggest folders on `C:`
- Sort the Downloads folder by type, with undo, or automatically
- See and switch what starts with Windows

**🗓️ Notes, to-dos and calendar**
- Sticky notes on top of everything, with checklists and a click-through mode for games
- To-dos with due dates and reminders
- Calendar with day, week, month and year views
- Two-way sync with the Apple Calendar through iCloud

**📱 AirPlay**
- Mirror an iPad or iPhone to this PC, with sound
- Turns with the iPad, fullscreen, always on top, up to 4K
- A new device enters a 4-digit code once

**📲 Deck**
- An old phone or tablet as a remote: scan a QR code, enter your password, done
- Save clips, live ping of your game, volume per app, to-dos, lock and sleep
- Swipe between pages, runs in full screen from the home screen, only in your home network
- Open the Deck in a browser on Steam Deck. Landscape mode puts cards side by side. Use `Page Up` and `Page Down` to switch pages and `↑`, `↓` and `Enter` to use the controls. You can map these keys to the controller in Steam Input.
- Open Steam Library, Big Picture, File Explorer and Task Manager on the PC, check free drive space and update PC Dashboard

**🎙️ Jarvis (optional)**
- Voice assistant: hold a key or mouse button and talk
- Opens apps and websites, controls media, volume and windows

**🖥️ Desktop widgets**
- A clock and live PC values right on the wallpaper, below all windows
- Drag them anywhere, three sizes, optional dark card

**✨ Everywhere**
- Four looks (Chrome, Christmas, Rain, Forest) or your own picture, a sidebar that shrinks to icons, hide any tab, all in one **Customize** tab
- English and German

</td>
</tr>
</table>

<br>

<div align="center">
<img src=".github/assets/gaming.jpg" alt="Crosshair and ping" width="49%">
<img src=".github/assets/sound.jpg" alt="Now playing and volume per app" width="49%">
</div>

<br>

## Install

**You need:** Windows 10 or 11 (64-bit). Clips and AirPlay download a recorder once (about 37 MB), the rest works right away.

1. Download **`PC-Dashboard.exe`** from the [latest release](https://github.com/h3nrx/pc-dashboard/releases/latest).
2. Put it in a folder of its own, for example `Documents\PC Dashboard`, and start it. Updates replace the file in that folder.
3. The `.exe` isn't signed, so Windows SmartScreen may warn on the first start: **More info → Run anyway**.

Settings, notes and the calendar are stored in `%LOCALAPPDATA%\pc-dashboard`. Clips go to `Videos\PC Dashboard Clips` unless you pick another folder.

> [!TIP]
> Under **Settings** you can let the app start with Windows, start in the background and keep running in the tray when you close it.

<details>
<summary><b>Clips and the recorder</b></summary>

<br>

The first time you switch clipping on, the app downloads [ffmpeg](https://github.com/GyanD/codexffmpeg) (GPL) from GitHub and checks it against a fixed SHA-256 checksum. AirPlay uses the same recorder to show the picture and play the sound.

- The video encoder is picked once with a quick test: NVIDIA, AMD or Intel first, the CPU only if none of them works.
- After three failures in ten minutes clipping turns itself off and tells you why.
- On Windows 10 version 2004 and newer the clip sound isn't recorded into your clips.

</details>

<details>
<summary><b>Apple Calendar</b></summary>

<br>

1. On [account.apple.com](https://account.apple.com) open **Sign-In and Security → App-Specific Passwords** and create one (two-factor authentication has to be on).
2. In the app, open **Calendar** and enter your Apple ID and that password.

The password is encrypted by Windows (DPAPI) for your Windows account only. Repeating events from the iPhone are shown, but can only be changed on the iPhone.

</details>

<details>
<summary><b>Jarvis</b></summary>

<br>

Jarvis needs [Python](https://www.python.org/downloads/) and your own API keys:

- **[Groq](https://console.groq.com/keys)** for understanding and answering (required)
- **[ElevenLabs](https://elevenlabs.io/app/settings/api-keys)** for the voice (optional, without it Jarvis answers in text)

Click the Jarvis card on the overview to enter the keys and pick a talk key. The keys are stored only on your PC. Jarvis can only use a fixed list of actions, like opening apps, typing, media keys or locking the PC. It can't run commands.

</details>

<details>
<summary><b>AirPlay</b></summary>

<br>

Switch AirPlay on, then on the iPad or iPhone: **Control Center → Screen Mirroring** → pick this PC. Both have to be in the same Wi-Fi, and Windows asks once to allow the app in the firewall. AirPlay stays off, and the PC stays invisible in the network, until you switch it on.

</details>

<br>

<div align="center">
<img src=".github/assets/calendar.jpg" alt="Calendar with Apple Calendar sync" width="100%">
<sub>The calendar, synced both ways with the Apple Calendar.</sub>
</div>

<br>

## Updates

The app looks for a new version once an hour and shows a dot next to **Settings**. Open **Settings → Updates** and click **Install**.

1. The new version is downloaded from this repository's GitHub releases.
2. Size and SHA-256 checksum are checked against what GitHub lists for the file.
3. The running app is swapped for the new one and restarts. If that fails, the old version is put back.

<br>

<div align="center">
<img src=".github/assets/clips.jpg" alt="Clips" width="49%">
<img src=".github/assets/todos.jpg" alt="To-dos" width="49%">
</div>

<br>

## How it works

```mermaid
flowchart LR
  ui[Window · HTML, CSS, JS] <-->|Tauri commands| core[Core · Rust]
  core --> win[Windows APIs<br>stats, audio, media, hotkeys]
  core --> rec[ffmpeg<br>clips + AirPlay picture]
  core --> ov[Overlays<br>crosshair, notes, reminders]
  core --> ap[AirPlay receiver<br>mDNS, RTSP, FairPlay]
  core <-->|CalDAV| icloud[(iCloud)]
  core --> jarvis[Jarvis · Python]
  jarvis <--> apis[(Groq · ElevenLabs)]
```

- Built with **[Tauri 2](https://tauri.app)**: a small Rust core and a web front end, one static `.exe` without extra runtimes.
- Stats, volume, media and hotkeys come straight from the Windows APIs. The GPU is read with `nvidia-smi` or the same counters Task Manager uses.
- The AirPlay receiver is written in Rust and follows [UxPlay](https://github.com/FDH2/UxPlay). Only the FairPlay part is C (`src-tauri/playfair`).

<details>
<summary><b>Folder layout</b></summary>

<br>

```
ui/                 the window: index.html, style.css, app.js, features.js, plan.js, i18n.js
src-tauri/
  src/              Rust core
    clips.rs        clipping, recording, editor
    overlay.rs      crosshair and sticky notes
    plan/           to-dos, calendar, reminders, iCloud (CalDAV)
    airplay/        AirPlay receiver
    deck.rs         Deck: the remote page for a phone or tablet
  deck/             the Deck page itself
    update.rs       in-app updates and the recorder download
  jarvis/           voice assistant (Python), unpacked at runtime
  playfair/         FairPlay decryption (GPL-3.0)
CHANGELOG.md        what changed in every version
```

</details>

<details>
<summary><b>Build it yourself</b></summary>

<br>

You need [Rust](https://rustup.rs) with the MSVC toolchain and the Visual Studio Build Tools (C++).

```powershell
cd src-tauri
cargo build --release
```

The app ends up in `src-tauri\target\release\pc-dashboard.exe`.

</details>

<br>

## Privacy

- No account, no telemetry. The app only goes online for updates, the recorder download, ping, iCloud (if you connect it) and Jarvis (if you set it up).
- Clean-up always moves files to the Recycle Bin, nothing is deleted for good.
- Passwords and API keys stay on your PC.
- The Deck only runs while you switch it on: a small page in your home network, behind your password. Nothing goes over the internet.

<br>

## License

[GPL-3.0](LICENSE). The AirPlay mirroring uses the FairPlay code from [UxPlay](https://github.com/FDH2/UxPlay) / RPiPlay / shairplay, which is GPL-3.0 as well.

All backgrounds are CC0: [Christmas](https://www.rawpixel.com/image/5965452/photo-image-christmas-public-domain-nature), [Rain](https://pxhere.com/en/photo/948854), [Forest](https://pxhere.com/en/photo/100653).
