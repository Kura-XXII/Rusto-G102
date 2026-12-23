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

Rusto G102 is an open-source desktop app for the Logitech G102 LIGHTSYNC. It lets you manage the mouse's RGB lighting, DPI presets and polling rate from one place, without keeping G HUB open.

The app is written in Rust and supports Windows and Linux. It communicates with the mouse through the HID++ protocol.

> **Beta notice:** Rusto G102 is still in beta. You may run into bugs or features that do not work as expected. If something goes wrong, please report it on the [GitHub Issues page](https://github.com/Kura-XXII/Rusto-G102/issues).

## Features

- **Device dashboard** — Check the connection status, firmware version, USB details and detected hardware features.
- **RGB lighting** — Turn the lighting off or choose Static Color, Breathing, Color Cycle or Color Wave. Set a custom color, brightness and effect speed, and preview your changes.
- **DPI settings** — Create and manage up to six DPI presets. Choose a default preset and keep the app in sync when you press the mouse's DPI button.
- **Polling rate** — Switch between 125, 250, 500 and 1000 Hz.
- **Appearance** — Use dark or light mode, change the app scale and choose the mouse color shown in the interface.
- **System tray** — Keep Rusto G102 in the background and open its main sections from the tray menu.
- **DPI notifications** — Get a desktop notification when you press the physical DPI button while the app is minimized to the tray.
- **G HUB detection** — On Windows, Rusto G102 can detect and close Logitech G HUB to help prevent conflicts when changing mouse settings.
- **Reset mouse settings** — Restore the default lighting, DPI presets and polling rate without changing your app preferences.
- **Automatic updates** — Check GitHub Releases for updates and install them from the app. You can choose whether to receive beta versions.

## Supported mouse models

| Mouse | USB Vendor ID | USB Product ID | Support |
| --- | --- | --- | --- |
| Logitech G102 LIGHTSYNC | `046D` | `C092` | Supported |
| Logitech G102 LIGHTSYNC | `046D` | `C093` | Supported |

Other mice may be detected, but they cannot be configured with this app. Laptop touchpads are ignored. Mouse controls stay unavailable when a supported G102 is not connected.

## Requirements

- A Logitech G102 LIGHTSYNC with one of the supported USB product IDs listed above.
- Windows or Linux.
- Rust and Git if you want to build the app from source.

---

## Run from source

The steps are grouped by operating system. Follow the section for the system you are using.

### Windows

1. Install [Rust](https://rustup.rs/).
2. Install [Git](https://git-scm.com/downloads) if it is not already installed.
3. Open PowerShell and run:

```powershell
git clone https://github.com/Kura-XXII/Rusto-G102.git
cd Rusto-G102
cargo run --release
```

### Linux

1. Install [Rust](https://rustup.rs/) and Git.
2. Install the required system packages. On Ubuntu, Debian or Linux Mint, run:

```bash
sudo apt update
sudo apt install libudev-dev libhidapi-dev libgtk-3-dev libayatana-appindicator3-dev
```

3. Clone the repository and run the app:

```bash
git clone https://github.com/Kura-XXII/Rusto-G102.git
cd Rusto-G102
cargo run --release
```

#### Linux USB permissions

If Rusto G102 cannot access your mouse, you may need to add a udev rule. This rule covers both supported G102 product IDs:

```bash
sudo tee /etc/udev/rules.d/99-rusto-g102.rules > /dev/null <<'UDEV_RULES'
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c092", MODE="0660", TAG+="uaccess"
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="046d", ATTRS{idProduct}=="c093", MODE="0660", TAG+="uaccess"
UDEV_RULES
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and reconnect the mouse after adding the rule.

---

## Build a release

Build the app on the operating system you want to use. No cross-compilation is needed.

### Windows — `.exe`

Install Rust, open PowerShell in the project folder and run:

```powershell
cargo build --release
```

The executable will be created here:

```text
target\release\rusto_g102.exe
```

### Linux — `.deb`

On Debian, Ubuntu or Linux Mint, install the packaging tool and build the package:

```bash
cargo install cargo-deb
cargo deb
```

The `.deb` package will be created in the `target/debian/` directory.

### Linux — AppImage

To create an AppImage, first prepare an `AppDir` folder containing:

- The compiled Rusto G102 binary.
- `AppRun`.
- `rusto_g102.desktop`.
- `assets/rusto_g102_logo.png`.

Then run `appimagetool` from the directory containing your `AppDir`:

```bash
ARCH=x86_64 ./appimagetool-x86_64.AppImage --appimage-extract-and-run AppDir Rusto-G102-x86_64.AppImage
```

---

## Configuration and logs

| Platform | Configuration file |
| --- | --- |
| Windows | `%APPDATA%\LogitechG102Hub\LogitechG102Hub\config\config.json` |
| Linux | `~/.config/logitechg102hub/config.json` |

The log file is named `logitech_g102_hub.log` and is created in the app's working directory.

## HID++ features used

Rusto G102 uses these HID++ feature IDs to communicate with the mouse:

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

Found a bug or have an idea? Open an issue on the [GitHub Issues page](https://github.com/Kura-XXII/Rusto-G102/issues). Include your operating system, mouse model and a short description of the problem. Do not post personal information or sensitive files.

## Credits and disclaimer

Made by **KuraXXI**.

Rusto G102 is an independent, unofficial project. It is not affiliated with, sponsored by or endorsed by Logitech. Logitech, G HUB, LIGHTSYNC and G102 are trademarks of their respective owners.

This project is provided under the [MIT License](LICENSE).
