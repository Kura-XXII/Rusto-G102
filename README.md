<p align="center">
  <strong>by KuraXXI</strong>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/Kura-XXII/Rusto-G102/main/assets/rusto_g102_logo.png" alt="Rusto G102" width="116" height="116" />
</p>

<h1 align="center">Rusto G102</h1>

<p align="center">
  <strong>Logitech G102 LIGHTSYNC control; a lightweight, open-source alternative to G HUB, rebuilt in pure Rust.</strong><br />
  RGB lighting, DPI presets, polling rate, physical DPI button notifications, and auto-updates<br />
  in a fast native desktop app written entirely in Rust. Lightweight, offline-first, and yours.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/100%25-Rust-orange?style=flat-square&logo=rust&logoColor=white" alt="100% Rust" />
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux-native-0078D4?style=flat-square" alt="Windows & Linux native" />
  <img src="https://img.shields.io/badge/license-MIT-555555?style=flat-square" alt="MIT License" />
  <img src="https://img.shields.io/badge/status-0.1.0--beta.1-E5A00D?style=flat-square" alt="Status beta" />
</p>

<p align="center">
  <a href="https://github.com/Kura-XXII/Rusto-G102/releases">Releases</a> ·
  <a href="https://github.com/Kura-XXII/Rusto-G102/issues">Report a Bug</a> ·
  <a href="https://github.com/Kura-XXII/Rusto-G102">GitHub</a>
</p>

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

Requires [Rust](https://rustup.rs/).

```bash
git clone [https://github.com/Kura-XXII/Rusto-G102.git](https://github.com/Kura-XXII/Rusto-G102.git)
cd Rusto-G102
cargo run --release
