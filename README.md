&lt;p align=&quot;center&quot;&gt;
  &lt;strong&gt;by KuraXXI&lt;/strong&gt;
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;img src=&quot;assets/rusto_g102_logo.png&quot; alt=&quot;Rusto G102&quot; width=&quot;116&quot; height=&quot;116&quot; /&gt;
&lt;/p&gt;

&lt;h1 align=&quot;center&quot;&gt;Rusto G102&lt;/h1&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;strong&gt;Logitech G102 LIGHTSYNC control; a lightweight, open-source alternative to G HUB, rebuilt in pure Rust.&lt;/strong&gt;&lt;br /&gt;
  RGB lighting, DPI presets, polling rate, physical DPI button notifications, and auto-updates&lt;br /&gt;
  in a fast native desktop app written entirely in Rust. Lightweight, offline-first, and yours.
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;img src=&quot;https://img.shields.io/badge/100%25-Rust-orange?style=flat-square&amp;logo=rust&amp;logoColor=white&quot; alt=&quot;100% Rust&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/Windows%20%C2%B7%20Linux-native-0078D4?style=flat-square&quot; alt=&quot;Windows &amp; Linux native&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/license-MIT-555555?style=flat-square&quot; alt=&quot;MIT License&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/status-0.1.0--beta.1-E5A00D?style=flat-square&quot; alt=&quot;Status beta&quot; /&gt;
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;a href=&quot;https://github.com/Kura-XXII/rusto-g102/releases&quot;&gt;Releases&lt;/a&gt; ·
  &lt;a href=&quot;https://github.com/Kura-XXII/rusto-g102/issues&quot;&gt;Report a Bug&lt;/a&gt; ·
  &lt;a href=&quot;https://github.com/Kura-XXII/rusto-g102&quot;&gt;GitHub&lt;/a&gt;
&lt;/p&gt;

---

## Features

- **LIGHTSYNC RGB Control (`0x8071`)** — Off, Static Color, Breathing, Color Cycle, and Color Wave with custom HEX code, R/G/B inputs, brightness, and speed period.
- **DPI Tuning (`0x2201`)** — Up to 6 custom DPI presets with modal editor, default DPI selector, live slider, and automatic sync when pressing the physical DPI button (`0x8110`).
- **Polling Rate (`0x8060`)** — Hardware-accurate 125 / 250 / 500 / 1000 Hz switching.
- **Device Dashboard** — Real-time connection status, firmware version, USB VID/PID, sensor range, response time, and detected HID++ capabilities.
- **Modern Fluent UI** — Dark Mode & Light Mode, interface scaling (`75% / 100% / 125% / 150%`), custom mouse preview color (Black / White / Blue), optional frameless title bar (`Experimental`), smooth animations, and persistent window size.
- **System Integration** — System tray (Windows & Linux) with quick navigation (`Dashboard`, `Device Tuning`, `Settings`), desktop DPI notifications when minimized to tray, Logitech G HUB conflict detection, and Start with Windows.
- **Auto-Updater** — Checks GitHub Releases automatically on startup (stable or pre-release channel) with live download progress bar and automatic restart.

## Supported Hardware

- **Logitech G102 LIGHTSYNC** (`0x046D:0xC092`, `0x046D:0xC093`)

*(Other mice and touchpads are safely ignored and marked as incompatible.)*

## Build from Source

Requires [Rust](https://www.google.com/search?q=https%3A%2F%2Frustup.rs%2F).

```bash
git clone https://github.com/Kura-XXII/rusto-g102.git
cd rusto-g102
cargo run --release
```

On **Linux (Ubuntu / Mint)**, install system dependencies if needed:

```bash
sudo apt install libudev-dev libhidapi-dev libgtk-3-dev libayatana-appindicator3-dev
```

## Packaging

- **Debian / Ubuntu / Linux Mint (`.deb`)**:
  ```bash
  cargo install cargo-deb
  cargo deb
  ```
- **Windows (`.exe`, cross-compiled from Linux)**:
  ```bash
  sudo apt install gcc-mingw-w64-x86-64
  rustup target add x86_64-pc-windows-gnu
  cargo build --release --target x86_64-pc-windows-gnu
  ```
- **AppImage (Linux)**: Build the release binary into `AppDir/`, include `AppRun`, `rusto_g102.desktop`, and `assets/rusto_g102_logo.png`, then run `ARCH=x86_64 ./appimagetool-x86_64.AppImage --appimage-extract-and-run AppDir Rusto-G102-x86_64.AppImage`.

## Configuration & Logs

- **Linux**: `~/.config/logitechg102hub/config.json`
- **Windows**: `%APPDATA%\LogitechG102Hub\LogitechG102Hub\config\config.json`
- **Log file**: `logitech_g102_hub.log` (created in the working directory)

## Disclaimer

> **Rusto G102** is an unofficial open-source project and is not affiliated with or endorsed by Logitech. Logitech, G HUB, LIGHTSYNC, and G102 are trademarks of their respective owners.
