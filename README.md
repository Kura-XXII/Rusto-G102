<p align="center">
  <img src="https://raw.githubusercontent.com/Kura-XXII/Rusto-G102/main/assets/rusto_g102_logo.png" alt="Rusto G102 logo" width="112" />
</p>

<h1 align="center">Rusto G102</h1>

<p align="center">
  <strong>A lightweight desktop app for controlling the Logitech G102 LIGHTSYNC.</strong><br />
  Adjust RGB lighting, DPI and polling rate without needing Logitech G HUB.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-100%25-orange?style=flat-square&logo=rust&logoColor=white" alt="Written in Rust" />
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-0078D4?style=flat-square" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/license-MIT-555555?style=flat-square" alt="MIT license" />
  <img src="https://img.shields.io/badge/version-0.1.0--beta.1-E5A00D?style=flat-square" alt="Version 0.1.0 beta 1" />
</p>

<p align="center">Created by <strong>KuraXXI</strong></p>

<p align="center">
  <a href="https://github.com/Kura-XXII/Rusto-G102/releases">Download</a> ·
  <a href="https://github.com/Kura-XXII/Rusto-G102/issues">Report an issue</a> ·
  <a href="https://github.com/Kura-XXII/Rusto-G102">Source code</a>
</p>

---

## About

Rusto G102 is an open-source desktop application made for the Logitech G102 LIGHTSYNC mouse. It gives you quick access to the mouse settings you use most, with a simple interface and no need to keep G HUB running.

The app is written in Rust and is available for Windows and Linux. It communicates with the mouse through the HID++ protocol.

> **Note:** This project is currently in beta. Some features may not work as expected, and bugs are possible. Feedback and bug reports are welcome.

## Features

- **Device dashboard** — Check whether your mouse is connected, view its firmware and USB details, and see the detected hardware features.
- **RGB lighting** — Turn the lighting off or choose Static Color, Breathing, Color Cycle or Color Wave. Adjust the color, brightness and effect speed, with a live preview.
- **DPI settings** — Create and manage up to six DPI presets. Set a default preset and keep the app's selection in sync when you use the mouse's physical DPI button.
- **Polling rate** — Choose between 125, 250, 500 and 1000 Hz.
- **Appearance** — Switch between dark and light themes, adjust the app scale, and choose the mouse color shown in the interface.
- **System tray** — Keep the app running in the background and open its main sections from the tray menu.
- **DPI notifications** — On supported systems, get a desktop notification when you press the physical DPI button while the app is minimized to the tray.
- **G HUB detection** — On Windows, the app can detect Logitech G HUB and close it to help avoid conflicts while changing mouse settings.
- **Reset mouse settings** — Restore the default mouse lighting, DPI presets and polling rate without resetting your app preferences.
- **Automatic updates** — Check GitHub Releases for updates and install available versions from the app. You can choose whether to receive pre-release versions.

## Supported mouse models

| Mouse | USB Vendor ID | USB Product ID | Support |
| --- | --- | --- | --- |
| Logitech G102 LIGHTSYNC | `046D` | `C092` | Supported |
| Logitech G102 LIGHTSYNC | `046D` | `C093` | Supported |

Other mice may be detected, but they are not supported for configuration. Laptop touchpads are ignored. Mouse controls are unavailable when a supported G102 is not connected.

## Requirements

- A supported Logitech G102 LIGHTSYNC mouse.
- Windows or Linux.
- For building from source: the Rust toolchain and the system dependencies listed below.

## Run from source

Install Rust with [rustup](https://rustup.rs/), then clone the repository and run the app:

```bash
git clone https://github.com/Kura-XXII/Rusto-G102.git
cd Rusto-G102
cargo run --release
```

### Linux dependencies

On Ubuntu, Debian or Linux Mint, install the required system packages:

```bash
sudo apt update
sudo apt install libudev-dev libhidapi-dev libgtk-3-dev libayatana-appindicator3-dev
```

### Linux USB permissions

If the app cannot access your G102, you may need to add a udev rule. The following rules cover both supported product IDs:

```bash
sudo tee /etc/udev/rules.d/99-rusto-g102.rules > /dev/null <<'UDEV_RULES'
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c092", MODE="0660", TAG+="uaccess"
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c093", MODE="0660", TAG+="uaccess"
UDEV_RULES
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and reconnect the mouse after applying the rule. If access still fails, check your distribution's udev and user-session permissions.

## Build packages

### Debian, Ubuntu and Linux Mint

Install `cargo-deb` and build the package:

```bash
cargo install cargo-deb
cargo deb
```

### Windows executable from Linux

To cross-compile a Windows build from a Debian-based Linux system:

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

### AppImage

To create an AppImage, prepare an `AppDir` containing the release binary, `AppRun`, `rusto_g102.desktop` and `assets/rusto_g102_logo.png`. Then run `appimagetool`:

```bash
ARCH=x86_64 ./appimagetool-x86_64.AppImage --appimage-extract-and-run AppDir Rusto-G102-x86_64.AppImage
```

## Configuration and logs

Rusto G102 stores its settings in the following locations:

| Platform | Configuration file |
| --- | --- |
| Linux | `~/.config/logitechg102hub/config.json` |
| Windows | `%APPDATA%\LogitechG102Hub\LogitechG102Hub\config\config.json` |

The log file is named `logitech_g102_hub.log` and is created in the app's working directory.

## HID++ features used

The app uses these HID++ feature IDs to communicate with the mouse:

| Feature ID | Feature | Purpose |
| --- | --- | --- |
| `0x8100` | OnboardProfiles | Switches to host mode while the app controls the mouse, then restores onboard mode when the app exits. |
| `0x8071` | RGBEffects | Detects available lighting effects and controls RGB lighting. |
| `0x2201` | AdjustableDPI | Reads the sensor's DPI range and step, and changes the active DPI. |
| `0x8060` | AdjustableReportRate | Reads and changes the polling rate. |
| `0x8110` | MouseButtonSpy | Detects presses of the physical DPI button. |

## Built with

- [Rust](https://www.rust-lang.org/)
- [egui / eframe](https://github.com/emilk/egui) for the user interface
- [hidapi](https://github.com/libusb/hidapi) for mouse communication
- [tray-icon](https://github.com/tauri-apps/tray-icon) for the system tray
- [serde](https://serde.rs/) for configuration data
- [ureq](https://github.com/algesten/ureq) for update checks and downloads

## Contributing and bug reports

Found a bug or have an idea? Open an issue on the [GitHub Issues page](https://github.com/Kura-XXII/Rusto-G102/issues). When reporting a bug, include your operating system, mouse model and a short description of what happened. Do not share personal information or sensitive files in an issue.

## Credits and disclaimer

Made by **KuraXXI**.

Rusto G102 is an independent, unofficial project. It is not affiliated with, sponsored by or endorsed by Logitech. Logitech, G HUB, LIGHTSYNC and G102 are trademarks of their respective owners.

This project is provided under the [MIT License](LICENSE).
