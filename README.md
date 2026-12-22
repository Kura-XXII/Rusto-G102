# Logitech Mouse Control (Pure Rust)

A lightweight, native Windows 10/11 gaming mouse controller written **100% in Rust** using `eframe`/`egui` and direct **HID++ 2.0** communication over `hidapi`.

## Why this architecture?
- **Pure Rust only**: UI, hardware protocol, background worker, tray icon, startup registry entry, Windows toast notifications, and G HUB conflict detection are all implemented in Rust via Cargo.
- **No G HUB dependency**: Communicates directly with Logitech mice and LIGHTSPEED/Unifying receivers (USB VID `0x046D`) using documented HID++ 2.0 features.
- **Honest hardware reporting**: The app queries each connected device's actual HID++ feature table (`0x0000` Root + `0x0001` FeatureSet) and only enables controls that the hardware genuinely reports. No simulated devices or fake RGB/DPI confirmations.
- **Low overhead**: Optimized release profile (`opt-level = "s"`, `lto = true`, `strip = true`) with a sleeping background worker thread when minimized to the system tray.

## Build on Windows 10 / 11

### Prerequisites
1. Install Rust via [rustup.rs](https://rustup.rs/) (MSVC toolchain recommended).
2. Install Visual Studio Build Tools with the **Desktop development with C++** workload (required by `hidapi` / Windows SDK linking).

### Build & Run
```powershell
cargo build --release
.\target\release\logitech_mouse_control.exe
```

To run the protocol and configuration unit tests:
```powershell
cargo test
```

## Supported HID++ 2.0 Features
| Feature ID | Name | Usage in this app |
|---|---|---|
| `0x0000` | Root | Resolves 16-bit feature IDs to per-device runtime indices |
| `0x0001` | FeatureSet | Enumerates all features supported by the connected mouse |
| `0x0003` | DeviceInformation / FirmwareInfo | Reads firmware version, entity count, and model ID |
| `0x0005` | DeviceName | Reads the exact hardware model name |
| `0x1000` / `0x1004` | BatteryStatus / UnifiedBattery | Reads battery percentage when wireless |
| `0x1B04` | SpecialKeysMSEButtons | Enumerates programmable controls on compatible mice |
| `0x2201` | AdjustableDPI | Reads sensor DPI range/steps, reads & writes active DPI |
| `0x8060` | AdjustableReportRate | Reads polling rate capability (read-only indicator) |
| `0x8070` | ColorLEDEffects | Enumerates RGB zones & effects, applies Static/Breathing/Color Cycle/Off, clears zone effect on safe reset |
| `0x8071` | RGBEffects | Modern cluster RGB engine (Static/Breathing/Color Cycle/Wave/Off) |
| `0x8100` | OnboardProfiles | Detects onboard profile support (firmware is never flashed or overwritten) |
| `0x8110` | MouseButtonSpy | Receives live button press bitmasks for DPI-switching assignments |

## Technical Notes & Known Hardware Limitations
- **Model-specific feature support**: Not every Logitech gaming mouse exposes every feature. For example:
  - **G PRO X SUPERLIGHT / SUPERLIGHT 2**: No RGB LEDs (no `0x8070`/`0x8071`). The RGB page clearly informs you that lighting is unsupported instead of showing dead controls.
  - **G305 / G304**: Wireless HERO sensor with `0x2201` DPI control, no RGB.
  - **G502 HERO / G502 LIGHTSPEED / G203 / G102 / G403 / G703 / G903**: Full DPI + RGB zone support (`0x8070` or `0x8071` depending on generation).
- **Button remapping without firmware flashing**:
  - This app intercepts supported button events via `0x8110` (`MouseButtonSpy`) to trigger immediate DPI changes and notifications while running in the background.
  - It **does not** flash or permanently overwrite onboard firmware/macros. Users who store onboard profiles via G HUB keep their firmware intact.
- **Logitech G HUB Conflict Detection**:
  - On Windows, the app checks running processes for `lghub.exe`, `lghub_system_tray.exe`, and `lghub_agent.exe`.
  - It sends a polite `WM_CLOSE` message to G HUB windows rather than force-terminating processes or touching Logitech kernel drivers/services. If G HUB ignores the close request, the user receives a notification.
- **Reset Settings**:
  - Restores app preferences, custom DPI stages, button assignments, and RGB config to defaults, and sends safe documented HID++ resets (`0x8070` `clear_effect_settings` + default DPI) when supported.
  - Onboard hardware profiles, macro tables, and firmware cannot and will not be reset automatically.
- **Close button behavior**:
  - Clicking the window's **X** button always hides the window and keeps the app running in the system tray. Use **Settings -> Exit Application** or the tray icon's **Exit** menu item to fully terminate the application and its background worker thread.
- **Cross-platform compilation note**:
  - On non-Windows targets (e.g. Linux dev machines), Windows-only APIs (`winreg`, `winrt-notification`, `WM_CLOSE` window enumeration) compile cleanly via `#[cfg(windows)]` fallbacks so the codebase stays checkable everywhere.

## Project Structure
- `src/main.rs` — Logging, startup, `eframe` window configuration
- `src/app.rs` — Main GUI loop, sidebar navigation, theme switching, close-to-tray handling, background channel updates
- `src/config.rs` — JSON configuration persistence and safe defaults
- `src/devices/catalog.rs` — Logitech USB PID / WPID metadata database
- `src/hidpp/` — HID++ framing, feature constants, typed encoders/decoders, background hardware worker thread
- `src/system/` — G HUB conflict detector, Windows toast notifications, Startup registry manager, system tray icon
- `src/ui/` — Theme definitions, custom reusable widgets, and the 5 pages (`Dashboard`, `RGB Lighting`, `DPI Settings`, `Button Configuration`, `Settings`)

---

> **Disclaimer:** Rusto G102 is an unofficial open-source project and is not affiliated with or endorsed by Logitech. Logitech and G102 are trademarks of their respective owners.
