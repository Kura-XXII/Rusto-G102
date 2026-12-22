&lt;p align=&quot;center&quot;&gt;
  &lt;strong&gt;by KuraXXI&lt;/strong&gt;
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;img src=&quot;https://raw.githubusercontent.com/Kura-XXII/Rusto-G102/main/assets/rusto_g102_logo.png&quot; alt=&quot;Rusto G102&quot; width=&quot;116&quot; height=&quot;116&quot; /&gt;
&lt;/p&gt;

&lt;h1 align=&quot;center&quot;&gt;Rusto G102&lt;/h1&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;strong&gt;Logitech G102 LIGHTSYNC control; a lightweight, open-source alternative to G HUB, rebuilt in pure Rust.&lt;/strong&gt;&lt;br /&gt;
  RGB lighting, DPI presets, polling rate, physical DPI button notifications, system tray, and auto-updates&lt;br /&gt;
  in a fast native desktop app written entirely in Rust. Lightweight, offline-first, and yours.
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;img src=&quot;https://img.shields.io/badge/100%25-Rust-orange?style=flat-square&amp;logo=rust&amp;logoColor=white&quot; alt=&quot;100% Rust&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/Windows%20%C2%B7%20Linux-native-0078D4?style=flat-square&quot; alt=&quot;Windows &amp; Linux native&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/license-MIT-555555?style=flat-square&quot; alt=&quot;MIT License&quot; /&gt;
  &lt;img src=&quot;https://img.shields.io/badge/status-0.1.0--beta.1-E5A00D?style=flat-square&quot; alt=&quot;Status beta&quot; /&gt;
&lt;/p&gt;

&lt;p align=&quot;center&quot;&gt;
  &lt;a href=&quot;https://github.com/Kura-XXII/Rusto-G102/releases&quot;&gt;Releases&lt;/a&gt; ·
  &lt;a href=&quot;https://github.com/Kura-XXII/Rusto-G102/issues&quot;&gt;Report a Bug&lt;/a&gt; ·
  &lt;a href=&quot;https://github.com/Kura-XXII/Rusto-G102&quot;&gt;GitHub&lt;/a&gt;
&lt;/p&gt;

---

## Features

- **Dashboard & Hardware Telemetry** — Live status badges (*Connected*, *Disconnected*, *Incompatible Mouse*, *G HUB Detected*), firmware version, USB VID/PID, HID++ device index, sensor DPI range & step, min/max response time (`1 ms`–`8 ms`), max polling rate (`1000 Hz`), physical buttons count, and full list of detected HID++ features.
- **LIGHTSYNC RGB Control (`0x8071`)** — Toggle switch + **Off**, **Static Color**, **Breathing**, **Color Cycle**, and **Color Wave** with color picker, **Custom Color Code** (HEX), **R / G / B** sliders, **Brightness** (`1–100%`), and **Speed Period** (`1000–8000 ms`). Includes a real-time **Live Preview** with transparent G102 shell cutouts.
- **DPI Tuning (`0x2201`)** — Up to **6 custom DPI presets** (`DPI 1`–`DPI 6`), **+ Add DPI** modal dialog with live slider, **Set Default** / **Remove**, and automatic UI selection sync when pressing the physical DPI button (`0x8110`).
- **Polling Rate (`0x8060`)** — Hardware-accurate **125 / 250 / 500 / 1000 Hz** switching (USB Full-Speed integer millisecond limits: `8 / 4 / 2 / 1 ms`).
- **Modern Fluent 2 UI** — **Dark Mode & Light Mode**, **Scale** (`75% / 100% / 125% / 150%`), **Custom Mouse Color** (`Black / White / Blue`, locked when disconnected), optional frameless **Custom Title Bar** (*Experimental*, floating circular controls + edge resize), smooth hover/press/page animations, auto-hiding floating scrollbar, keyboard **Up/Down** scrolling, and persistent window size.
- **System Tray & Smart Notifications (Windows & Linux)** — Minimizes cleanly to the system tray with quick links (**Open Rusto G102**, **Dashboard**, **Device Tuning**, **Settings**, **Exit Application**). Desktop DPI notifications trigger **only** when pressing the physical DPI button while the app is minimized to the tray.
- **G HUB Conflict Detection & Safe Reset** — Detects and politely closes Logitech G HUB on Windows to prevent unstable settings. **Reset** clears only mouse customisations (restoring default *Color Cycle* RGB, `400/800/1600/3200` DPI, and `1000 Hz`), leaving all app preferences untouched. Includes an **Exit** confirmation dialog.
- **Auto-Updater** — Pure-Rust GitHub Releases updater (`ureq`) that checks automatically on startup, respects **Get pre-release updates** (beta vs. latest stable SemVer), prompts with a **Later / Download** modal, shows a live **progress bar & percentage** in **Settings → About**, and automatically replaces & restarts the app.

## Supported Hardware

| Model | USB VID:PID | Status |
| :--- | :--- | :--- |
| **Logitech G102 LIGHTSYNC** | `0x046D:0xC092` | Supported |
| **Logitech G102 LIGHTSYNC** | `0x046D:0xC093` | Supported |

*(Laptop touchpads are ignored; other mice are safely detected and flagged as incompatible. Device Tuning, Reset, and Custom Mouse Color lock automatically when no G102 is connected.)*

## HID++ Protocol Coverage

| Feature ID | Name | Usage in Rusto G102 |
| :--- | :--- | :--- |
| `0x8100` | OnboardProfiles | Switches to volatile Host Mode (`0x02`) for live RGB/polling control; restores onboard mode on exit |
| `0x8071` | RGBEffects | Effect discovery, software-control prelude (`fn 5`), and live lighting (`fn 1`: Static, Breathing, Cycle, Wave) |
| `0x2201` | AdjustableDPI | Reads sensor range/step and active DPI; sets DPI live |
| `0x8060` | AdjustableReportRate | Reads supported rate bitmask and gets/sets 125 / 250 / 500 / 1000 Hz |
| `0x8110` | MouseButtonSpy | Listens for physical DPI button presses (`0x0020`) in the background |

## Build from Source

Requires [Rust](https://www.google.com/search?q=https%3A%2F%2Frustup.rs%2F).

```bash
git clone https://github.com/Kura-XXII/Rusto-G102.git
cd Rusto-G102
cargo run --release
```

On **Linux (Ubuntu / Mint)**, install system dependencies if needed:

```bash
sudo apt install libudev-dev libhidapi-dev libgtk-3-dev libayatana-appindicator3-dev
```

### Linux USB Permissions (`udev`)

If your G102 is not accessible without `sudo`, add a udev rule:

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c092", MODE="0666"' | sudo tee /etc/udev/rules.d/99-rusto-g102.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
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
- **AppImage (Linux)**: Build the release binary into `AppDir/`, include `AppRun`, `rusto_g102.desktop`, and `assets/rusto_g102_logo.png`, then run:
  ```bash
  ARCH=x86_64 ./appimagetool-x86_64.AppImage --appimage-extract-and-run AppDir Rusto-G102-x86_64.AppImage
  ```

## Configuration & Logs

- **Linux config**: `~/.config/logitechg102hub/config.json`
- **Windows config**: `%APPDATA%\LogitechG102Hub\LogitechG102Hub\config\config.json`
- **Log file**: `logitech_g102_hub.log` (created in the working directory)

## Credits & Disclaimer

Created by **KuraXXI**. Built with `eframe`/`egui`, `hidapi`, `tray-icon`, `notify-rust`, `winrt-notification`, `image`, `serde`, and `ureq`.

> **Rusto G102** is an unofficial open-source project and is not affiliated with or endorsed by Logitech. Logitech, G HUB, LIGHTSYNC, and G102 are trademarks of their respective owners.