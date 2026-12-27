# PC Dashboard · Guide

[Project overview](../README.md) · [Deutsch](guide.de.md) · [Changelog](../CHANGELOG.md)

## Features

### Overview

- CPU, memory and GPU live, with small graphs
- Every drive with free and used space
- Uptime, and tiles for clips, clean-up and startup apps

### Gaming

- Crosshair overlay: shape, color, size, thickness, gap, opacity, center dot, outline
- On and off with a hotkey (`Ctrl + Shift + X`), in borderless and windowed games
- Ping to any server, with average, jitter and packet loss

### Clips

- Save the last seconds (up to 10 minutes) with `F9`
- Long recordings with `F10`, main screen with sound, optional microphone
- Uses the graphics card (NVIDIA, AMD or Intel), CPU only as a last resort
- Simple editor: trim, split, delete or mute parts, undo
- Remove your microphone from a finished clip (clips recorded with the microphone on, from this version on)

### Sound

- What's playing (Spotify or anything else Windows knows), with cover and controls
- A volume slider and mute for every app

### Storage and startup

- Find junk: old temp files, crash dumps, old installers, always to the Recycle Bin
- The biggest folders on `C:`
- Sort the Downloads folder by type, with undo, or automatically
- See and switch what starts with Windows

### Notes, to-dos and calendar

- Sticky notes on top of everything, with checklists and a click-through mode for games
- To-dos with due dates and reminders
- Calendar with day, week, month and year views
- Two-way sync with the Apple Calendar through iCloud

### AirPlay

- Mirror an iPad or iPhone to this PC, with sound
- Turns with the iPad, fullscreen, always on top, up to 4K
- A new device enters a 4-digit code once

### Deck

- An old phone or tablet as a remote: scan a QR code, enter your password, done
- Save clips, live ping of your game, volume per app, to-dos, lock and sleep
- Swipe between pages, runs in full screen from the home screen, only in your home network
- Open the Deck in a browser on Steam Deck. Landscape mode puts cards side by side. Use `Page Up` and `Page Down` to switch pages and `↑`, `↓` and `Enter` to use the controls. You can map these keys to the controller in Steam Input.
- Open Steam Library, Big Picture, File Explorer and Task Manager on the PC, check free drive space and update PC Dashboard

### Jarvis (optional)

- Voice assistant: hold a key or mouse button and talk
- Runs on your PC for free, or online with your own keys
- Rings you on Discord when you ask for it, or for events and to-dos
- Opens apps and websites, controls media, volume and windows
- Sees the screen: "click on Save", "what does this message say?" (with the brain on your PC, the picture never leaves it)
- Shares your screen with you during a call

### Desktop widgets

- A clock and live PC values right on the wallpaper, below all windows
- Drag them anywhere, three sizes, optional dark card

### Everywhere

- Four looks (Chrome, Christmas, Rain, Forest) or your own picture, a sidebar that shrinks to icons, hide any tab, all in one **Customize** tab
- Any window size, also on an upright screen. Ctrl and the mouse wheel make everything larger or smaller (60 to 160 %), Ctrl+0 goes back
- English and German

## Install

**You need:** Windows 10 or 11 (64-bit). Clips and AirPlay download a recorder once (about 37 MB), the rest works right away.

1. Download **`PC-Dashboard.exe`** from the [latest release](https://github.com/h3nrx/pc-dashboard/releases/latest).
2. Put it in a folder of its own, for example `Documents\PC Dashboard`, and start it. Updates replace the file in that folder.
3. The `.exe` isn't signed, so Windows SmartScreen may warn on the first start: **More info → Run anyway**.

Settings, notes and the calendar are stored in `%LOCALAPPDATA%\pc-dashboard`. Clips go to `Videos\PC Dashboard Clips` unless you pick another folder.

> [!TIP]
> Under **Settings** you can let the app start with Windows, start in the background and keep running in the tray when you close it.

<details>
<summary>Clips and the recorder</summary>

The first time you switch clipping on, the app downloads [ffmpeg](https://github.com/GyanD/codexffmpeg) (GPL) from GitHub and checks it against a fixed SHA-256 checksum. AirPlay uses the same recorder to show the picture and play the sound.

- The video encoder is picked once with a quick test: NVIDIA, AMD or Intel first, the CPU only if none of them works.
- After three failures in ten minutes clipping turns itself off and tells you why.
- On Windows 10 version 2004 and newer the clip sound isn't recorded into your clips.

</details>

<details>
<summary>Apple Calendar</summary>

1. On [account.apple.com](https://account.apple.com) open **Sign-In and Security → App-Specific Passwords** and create one (two-factor authentication has to be on).
2. In the app, open **Calendar** and enter your Apple ID and that password.

The password is encrypted by Windows (DPAPI) for your Windows account only. Repeating events from the iPhone are shown, but can only be changed on the iPhone.

</details>

<details>
<summary>Jarvis</summary>

Click the Jarvis card on the overview to set him up. He needs [Python](https://www.python.org/downloads/), version 3.12 to 3.14 for the parts that run on your PC. Each part can run on your PC or online:

| Part | On this PC | Online |
| --- | --- | --- |
| Brain | Qwen 4B with Ollama, 5.2 GB, best with a graphics card with 6 GB or more | [Groq](https://console.groq.com/keys), needs a key |
| Ears | Whisper, 0.6 GB | Groq, same key |
| Voice | Piper, 0.3 GB | [ElevenLabs](https://elevenlabs.io/app/settings/api-keys), needs a key |

What runs on your PC is free, has no limits and sends nothing out. It loads when you talk and is unloaded after five minutes of quiet. Without a voice Jarvis answers in text. Jarvis can only use a fixed list of actions, like opening apps, typing, media keys or locking the PC. It can't run commands.

**Phone calls.** Jarvis can ring you on Discord. Say "call me in 20 minutes, the pizza is ready", or switch on calls for events and to-dos. He says why he is calling, then you can talk. If you don't pick up, he leaves a message. Your PC has to be on.

> Discord does not allow programs to use a normal account and can close it at any time. Only use an account made for Jarvis, never your own.

1. Make a second Discord account for Jarvis and add it as a friend.
2. In "Set up Jarvis", download the Discord calls.
3. Log in with Jarvis' account at discord.com/app in a private browser window. Press `F12`, open "Network", click on any chat, pick a request called "messages" and copy the value of "authorization" under "Request Headers". That is the token.
4. Paste it, click "Connect" and pick yourself. "Test call" tries it out. Close the private window without logging out, logging out makes the token invalid.

The token is as good as the password. Never send it to anyone. It is stored encrypted for your Windows user.

</details>

<details>
<summary>AirPlay</summary>

Switch AirPlay on, then on the iPad or iPhone: **Control Center → Screen Mirroring** → pick this PC. Both have to be in the same Wi-Fi, and Windows asks once to allow the app in the firewall. AirPlay stays off, and the PC stays invisible in the network, until you switch it on.

</details>

## Updates

The app looks for a new version once an hour and shows a dot next to **Settings**. Open **Settings → Updates** and click **Install**.

1. The new version is downloaded from this repository's GitHub releases.
2. Size and SHA-256 checksum are checked against what GitHub lists for the file.
3. The running app is swapped for the new one and restarts. If that fails, the old version is put back.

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
  jarvis <--> apis[(On this PC · Groq · ElevenLabs · Discord)]
```

- Built with **[Tauri 2](https://tauri.app)**: a small Rust core and a web front end, one static `.exe` without extra runtimes.
- Stats, volume, media and hotkeys come straight from the Windows APIs. The GPU is read with `nvidia-smi` or the same counters Task Manager uses.
- The AirPlay receiver is written in Rust and follows [UxPlay](https://github.com/FDH2/UxPlay). Only the FairPlay part is C (`src-tauri/playfair`).

<details>
<summary>Folder layout</summary>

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
<summary>Build it yourself</summary>

You need [Rust](https://rustup.rs) with the MSVC toolchain and the Visual Studio Build Tools (C++).

```powershell
cd src-tauri
cargo build --release
```

The app ends up in `src-tauri\target\release\pc-dashboard.exe`.

</details>

## Privacy

- No account, no telemetry. The app only goes online for updates, the recorder download, ping, iCloud (if you connect it) and Jarvis (if you set it up).
- Clean-up always moves files to the Recycle Bin, nothing is deleted for good.
- With the parts on your PC, nothing you say to Jarvis leaves it. Calls go through Discord.
- Passwords and API keys stay on your PC.
- The Deck only runs while you switch it on: a small page in your home network, behind your password. Nothing goes over the internet.

## License

[GPL-3.0](../LICENSE). The AirPlay mirroring uses the FairPlay code from [UxPlay](https://github.com/FDH2/UxPlay) / RPiPlay / shairplay, which is GPL-3.0 as well.

All backgrounds are CC0: [Christmas](https://www.rawpixel.com/image/5965452/photo-image-christmas-public-domain-nature), [Rain](https://pxhere.com/en/photo/948854), [Forest](https://pxhere.com/en/photo/100653).

## Screenshots

- [The overview with drive, Jarvis, CPU, memory and GPU](../.github/assets/overview.jpg)
- [Crosshair and ping](../.github/assets/gaming.jpg)
- [Now playing and volume per app](../.github/assets/sound.jpg)
- [Calendar with Apple Calendar sync](../.github/assets/calendar.jpg)
- [Clips](../.github/assets/clips.jpg)
- [To-dos](../.github/assets/todos.jpg)
