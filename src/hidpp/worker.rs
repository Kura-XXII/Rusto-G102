use crate::config::{RgbConfig, RgbEffectKind};
use crate::devices::catalog::{lookup_g102_by_pid, KnownDevice, LOGITECH_VID};
use crate::hidpp::features::{
    DeviceCapabilities, RgbEngineKind, FEAT_ADJUSTABLE_DPI, FEAT_ADJUSTABLE_REPORT_RATE,
    FEAT_COLOR_LED_EFFECTS, FEAT_DEVICE_INFO, FEAT_DEVICE_NAME, FEAT_FEATURE_SET,
    FEAT_MOUSE_BUTTON_SPY, FEAT_ONBOARD_PROFILES, FEAT_RGB_EFFECTS,
};
use crate::hidpp::protocol::{
    apply_rgb_8070, apply_rgb_8071_g102, clear_rgb_8070, decode_button_spy_event,
    discover_rgb_8071_effects, ensure_onboard_mode, enumerate_features, get_feature_index,
    probe_rgb_8070, read_current_dpi, read_device_name, read_dpi_range, read_firmware_version,
    read_polling_rate, read_supported_polling_rates, release_rgb_8071, set_button_spy, set_dpi,
    set_polling_rate,
};
use crate::hidpp::{DIRECT_DEVICE_INDEX, LONG_REPORT_LEN};
use crate::system::ghub::{close_ghub_gracefully, is_ghub_running, GhubCloseOutcome};
use crate::system::logger::{log_error, log_info, log_warn};
use crate::system::notify::{notify_dpi_changed, show_notification};
use crossbeam_channel::{Receiver, Sender};
use hidapi::{HidApi, HidDevice};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct WorkerPrefs {
    pub dpi_speeds: Vec<u16>,
    pub active_dpi: u16,
    pub polling_rate_hz: u16,
    pub notifications_enabled: bool,
    pub ghub_auto_close: bool,
    pub rgb: RgbConfig,
}

#[derive(Debug, Clone)]
pub struct IncompatibleMouseInfo {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub is_logitech: bool,
}

#[derive(Debug, Clone)]
pub enum HardwareCommand {
    SetDpi { dpi: u16, from_button: bool },
    SetPollingRate(u16),
    ApplyRgb(RgbConfig),
    UpdatePrefs(WorkerPrefs),
    CheckGhubNow,
    SafeReset { default_dpi: u16 },
    ReleaseAndShutdown,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum HardwareEvent {
    Connected(DeviceCapabilities),
    IncompatibleMouse(IncompatibleMouseInfo),
    Disconnected,
    DpiApplied { dpi: u16 },
    PollingRateApplied(u16),
    RgbApplied(String),
    GhubStatus { running: bool, note: Option<String> },
    Error(String),
    StatusNote(String),
}

struct ActiveConnection {
    device: HidDevice,
    caps: DeviceCapabilities,
    rgb_8071_effects: HashMap<u16, u8>,
    host_mode_active: bool,
    rgb_sw_control_active: bool,
    last_sent_rgb: Option<RgbConfig>,
    last_button_mask: u16,
    spy_idx: Option<u8>,
}

pub struct HardwareWorkerHandle {
    pub tx: Sender<HardwareCommand>,
    pub rx: Receiver<HardwareEvent>,
    pub window_hidden: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl HardwareWorkerHandle {
    pub fn spawn(initial_prefs: WorkerPrefs, start_hidden: bool, notify_on_startup: bool) -> Self {
        let (cmd_tx, cmd_rx) = crossbeam_channel::unbounded();
        let (evt_tx, evt_rx) = crossbeam_channel::unbounded();
        let window_hidden = Arc::new(AtomicBool::new(start_hidden));
        let hidden_clone = Arc::clone(&window_hidden);

        let join = thread::Builder::new()
            .name("g102-hidpp-worker".into())
            .spawn(move || worker_loop(cmd_rx, evt_tx, initial_prefs, hidden_clone, notify_on_startup))
            .expect("failed to spawn G102 HID++ worker thread");

        Self {
            tx: cmd_tx,
            rx: evt_rx,
            window_hidden,
            join: Some(join),
        }
    }

    /// Releases RGB/Host Mode back to mouse onboard defaults without erasing saved user settings.
    pub fn release_and_shutdown(mut self) {
        let _ = self.tx.send(HardwareCommand::ReleaseAndShutdown);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }

    /// Cleanly stops the worker for UI<->Daemon handoff WITHOUT resetting RGB/Host Mode to onboard defaults.
    pub fn handoff_shutdown(mut self) {
        let _ = self.tx.send(HardwareCommand::Shutdown);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn next_dpi_speed(speeds: &[u16], current: u16) -> u16 {
    if speeds.is_empty() {
        return current;
    }
    if let Some(pos) = speeds.iter().position(|&d| d == current) {
        speeds[(pos + 1) % speeds.len()]
    } else {
        speeds
            .iter()
            .copied()
            .find(|&d| d > current)
            .unwrap_or(speeds[0])
    }
}

fn ensure_host_mode(conn: &mut ActiveConnection, force: bool) {
    if conn.host_mode_active && !force {
        return;
    }
    if let Some(&onboard_idx) = conn.caps.feature_indices.get(&FEAT_ONBOARD_PROFILES) {
        match ensure_onboard_mode(&conn.device, conn.caps.device_index, onboard_idx, true) {
            Ok(()) => conn.host_mode_active = true,
            Err(err) => {
                conn.host_mode_active = false;
                log_warn(&format!("ensure_host_mode failed: {err}"));
            }
        }
    }
}

fn restore_onboard_defaults(conn: &mut ActiveConnection) {
    if let Some(spy) = conn.spy_idx {
        let _ = set_button_spy(&conn.device, conn.caps.device_index, spy, false);
    }
    if let Some(&rgb_idx) = conn.caps.feature_indices.get(&FEAT_COLOR_LED_EFFECTS) {
        let _ = clear_rgb_8070(
            &conn.device,
            conn.caps.device_index,
            rgb_idx,
            &conn.caps.rgb_zones,
        );
    }
    if let Some(&rgb_idx) = conn.caps.feature_indices.get(&FEAT_RGB_EFFECTS) {
        let _ = release_rgb_8071(&conn.device, conn.caps.device_index, rgb_idx);
    }
    if let Some(&onboard_idx) = conn.caps.feature_indices.get(&FEAT_ONBOARD_PROFILES) {
        let _ = ensure_onboard_mode(&conn.device, conn.caps.device_index, onboard_idx, false);
        conn.host_mode_active = false;
        conn.rgb_sw_control_active = false;
        conn.last_sent_rgb = None;
    }
}

fn apply_rgb_for_conn(conn: &mut ActiveConnection, cfg: &RgbConfig) -> Result<String, String> {
    // Skip identical RGB payloads so we never waste USB bandwidth.
    if conn.last_sent_rgb.as_ref() == Some(cfg) {
        return Ok(format!("G102 RGB applied: {} ({})", cfg.effect.label(), cfg.hex()));
    }

    ensure_host_mode(conn, false);

    let send_once = |c: &mut ActiveConnection| -> Result<String, String> {
        match c.caps.rgb_engine {
            RgbEngineKind::RgbEffects8071 => {
                if let Some(&rgb_idx) = c.caps.feature_indices.get(&FEAT_RGB_EFFECTS) {
                    let need_claim = !c.rgb_sw_control_active;
                    let res = apply_rgb_8071_g102(
                        &c.device,
                        c.caps.device_index,
                        rgb_idx,
                        &c.rgb_8071_effects,
                        cfg,
                        need_claim,
                    )
                    .map_err(|e| format!("G102 RGB failed (0x8071): {e}"));
                    if res.is_ok() {
                        c.rgb_sw_control_active = true;
                        c.last_sent_rgb = Some(cfg.clone());
                    }
                    res
                } else {
                    Err("0x8071 feature index missing.".into())
                }
            }
            RgbEngineKind::ColorLedEffects8070 => {
                if let Some(&rgb_idx) = c.caps.feature_indices.get(&FEAT_COLOR_LED_EFFECTS) {
                    let res = apply_rgb_8070(&c.device, c.caps.device_index, rgb_idx, cfg)
                        .map(|()| format!("G102 RGB applied ({})", cfg.hex()))
                        .map_err(|e| format!("RGB apply failed (0x8070): {e}"));
                    if res.is_ok() {
                        c.last_sent_rgb = Some(cfg.clone());
                    }
                    res
                } else {
                    Err("0x8070 feature index missing.".into())
                }
            }
            RgbEngineKind::None => Err("G102 RGB feature not found.".into()),
        }
    };

    match send_once(conn) {
        Ok(msg) => Ok(msg),
        Err(first_err) => {
            log_warn(&format!(
                "RGB write failed ({first_err}), cooling down 100 ms & resetting Host Mode + SW control"
            ));
            conn.rgb_sw_control_active = false;
            thread::sleep(Duration::from_millis(100));
            ensure_host_mode(conn, true);
            send_once(conn)
        }
    }
}

fn run_ghub_check(
    close: bool,
    notifications_enabled: bool,
    warned: &mut bool,
    evt_tx: &Sender<HardwareEvent>,
) {
    if !is_ghub_running() {
        *warned = false;
        let _ = evt_tx.send(HardwareEvent::GhubStatus {
            running: false,
            note: None,
        });
        return;
    }

    if !close {
        let _ = evt_tx.send(HardwareEvent::GhubStatus {
            running: true,
            note: None,
        });
        return;
    }

    match close_ghub_gracefully() {
        GhubCloseOutcome::GracefullyClosed => {
            *warned = false;
            let msg = "Logitech G HUB was closed to prevent configuration conflicts.".to_string();
            log_info(&msg);
            if notifications_enabled {
                show_notification("G HUB Closed", &msg);
            }
            let _ = evt_tx.send(HardwareEvent::GhubStatus {
                running: false,
                note: Some(msg),
            });
        }
        GhubCloseOutcome::CouldNotClose(reason) => {
            // Warn once, not on every periodic check.
            let first = !*warned;
            *warned = true;
            if first {
                log_warn(&reason);
                if notifications_enabled {
                    show_notification("G HUB Conflict Warning", &reason);
                }
            }
            let _ = evt_tx.send(HardwareEvent::GhubStatus {
                running: true,
                note: Some(reason),
            });
        }
        GhubCloseOutcome::NotRunning => {
            let _ = evt_tx.send(HardwareEvent::GhubStatus {
                running: false,
                note: None,
            });
        }
    }
}

fn worker_loop(
    cmd_rx: Receiver<HardwareCommand>,
    evt_tx: Sender<HardwareEvent>,
    mut prefs: WorkerPrefs,
    window_hidden: Arc<AtomicBool>,
    mut notify_startup_dpi: bool,
) {
    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            let msg = format!("Failed to initialize HID subsystem: {e}");
            log_error(&msg);
            let _ = evt_tx.send(HardwareEvent::Error(msg));
            return;
        }
    };

    let mut active: Option<ActiveConnection> = None;
    let mut ghub_warned = false;
    let mut last_ping = Instant::now();
    let mut last_incompat: Option<(u16, u16)> = None;
    let mut last_scan = Instant::now() - Duration::from_secs(10);
    let mut last_ghub_check = Instant::now() - Duration::from_secs(30);
    let scan_interval = Duration::from_secs(2);
    let ghub_interval = Duration::from_secs(8);
    let mut read_buf = [0u8; LONG_REPORT_LEN];

    let mut pending_rgb: Option<RgbConfig> = None;
    let mut last_rgb_write = Instant::now() - Duration::from_secs(1);
    let rgb_min_interval = Duration::from_millis(110);

    let mut pending_dpi: Option<(u16, bool)> = None;
    let mut last_dpi_write = Instant::now() - Duration::from_secs(1);
    let dpi_min_interval = Duration::from_millis(45);

    loop {
        if last_ghub_check.elapsed() >= ghub_interval {
            last_ghub_check = Instant::now();
            run_ghub_check(prefs.ghub_auto_close, prefs.notifications_enabled, &mut ghub_warned, &evt_tx);
        }

        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                HardwareCommand::ReleaseAndShutdown => {
                    log_info("Releasing G102 to onboard defaults before exiting");
                    if let Some(mut conn) = active.take() {
                        restore_onboard_defaults(&mut conn);
                    }
                    return;
                }
                HardwareCommand::Shutdown => {
                    log_info("Worker shutting down");
                    if let Some(conn) = active.take() {
                        if let Some(spy) = conn.spy_idx {
                            let _ =
                                set_button_spy(&conn.device, conn.caps.device_index, spy, false);
                        }
                    }
                    return;
                }
                HardwareCommand::UpdatePrefs(new_prefs) => {
                    prefs = new_prefs;
                }
                HardwareCommand::CheckGhubNow => {
                    last_ghub_check = Instant::now();
                    // Manual button: always try to close, and always report.
                    ghub_warned = false;
                    run_ghub_check(true, prefs.notifications_enabled, &mut ghub_warned, &evt_tx);
                }
                HardwareCommand::SetDpi { dpi, from_button } => {
                    pending_dpi = Some((dpi, from_button));
                }
                HardwareCommand::SetPollingRate(hz) => {
                    prefs.polling_rate_hz = hz;
                    if let Some(conn) = active.as_mut() {
                        ensure_host_mode(conn, false);
                        if let Some(&rate_idx) =
                            conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_REPORT_RATE)
                        {
                            match set_polling_rate(&conn.device, conn.caps.device_index, rate_idx, hz)
                            {
                                Ok(()) => {
                                    conn.caps.current_polling_rate = Some(hz);
                                    let _ = evt_tx.send(HardwareEvent::PollingRateApplied(hz));
                                }
                                Err(e) => {
                                    let msg = format!("Failed to set polling rate to {hz} Hz: {e}");
                                    log_error(&msg);
                                    let _ = evt_tx.send(HardwareEvent::Error(msg));
                                }
                            }
                        }
                    }
                }
                HardwareCommand::ApplyRgb(cfg) => {
                    prefs.rgb = cfg.clone();
                    pending_rgb = Some(cfg);
                }
                HardwareCommand::SafeReset { default_dpi } => {
                    pending_rgb = None;
                    pending_dpi = None;
                    if let Some(conn) = active.as_mut() {
                        log_info("Running safe hardware reset");
                        restore_onboard_defaults(conn);
                        if let Some(&dpi_idx) = conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_DPI)
                        {
                            let safe_dpi =
                                default_dpi.clamp(conn.caps.min_dpi, conn.caps.max_dpi);
                            if set_dpi(&conn.device, conn.caps.device_index, dpi_idx, safe_dpi)
                                .is_ok()
                            {
                                conn.caps.current_dpi = Some(safe_dpi);
                                prefs.active_dpi = safe_dpi;
                                let _ = evt_tx.send(HardwareEvent::DpiApplied { dpi: safe_dpi });
                            }
                        }
                        ensure_host_mode(conn, true);
                        if let Some(&rate_idx) =
                            conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_REPORT_RATE)
                        {
                            let hz = prefs.polling_rate_hz;
                            if set_polling_rate(&conn.device, conn.caps.device_index, rate_idx, hz)
                                .is_ok()
                            {
                                conn.caps.current_polling_rate = Some(hz);
                                let _ = evt_tx.send(HardwareEvent::PollingRateApplied(hz));
                            }
                        }
                        if conn.caps.has_rgb_control {
                            pending_rgb = Some(prefs.rgb.clone());
                        }
                        if let Some(spy) = conn.spy_idx {
                            let _ = set_button_spy(&conn.device, conn.caps.device_index, spy, true);
                        }
                        let _ = evt_tx.send(HardwareEvent::StatusNote(
                            "Safe hardware reset completed.".into(),
                        ));
                    }
                }
            }
        }

        if let Some((dpi, from_button)) = pending_dpi {
            if from_button || last_dpi_write.elapsed() >= dpi_min_interval {
                pending_dpi = None;
                last_dpi_write = Instant::now();
                if let Some(conn) = active.as_mut() {
                    ensure_host_mode(conn, false);
                    if let Some(&dpi_idx) = conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_DPI) {
                        let clamped = dpi.clamp(conn.caps.min_dpi, conn.caps.max_dpi);
                        match set_dpi(&conn.device, conn.caps.device_index, dpi_idx, clamped) {
                            Ok(()) => {
                                conn.caps.current_dpi = Some(clamped);
                                prefs.active_dpi = clamped;
                                if from_button && prefs.notifications_enabled && window_hidden.load(Ordering::Relaxed) {
                                    notify_dpi_changed(clamped);
                                }
                                let _ = evt_tx.send(HardwareEvent::DpiApplied { dpi: clamped });
                            }
                            Err(e) => {
                                let msg = format!("Failed to set DPI to {clamped}: {e}");
                                log_error(&msg);
                                let _ = evt_tx.send(HardwareEvent::Error(msg));
                            }
                        }
                    }
                }
            }
        }

        if let Some(cfg) = pending_rgb.as_ref() {
            if last_rgb_write.elapsed() >= rgb_min_interval {
                let cfg_to_send = cfg.clone();
                pending_rgb = None;
                last_rgb_write = Instant::now();
                if let Some(conn) = active.as_mut() {
                    match apply_rgb_for_conn(conn, &cfg_to_send) {
                        Ok(msg) => {
                            let _ = evt_tx.send(HardwareEvent::RgbApplied(msg));
                        }
                        Err(err) => {
                            log_error(&err);
                            let _ = evt_tx.send(HardwareEvent::Error(err));
                        }
                    }
                }
            }
        }

        if let Some(conn) = active.as_mut() {
            if let Some(spy_idx) = conn.spy_idx {
                match conn.device.read_timeout(&mut read_buf, 20) {
                    Ok(n) if n > 0 => {
                        if let Some(mask) = decode_button_spy_event(&read_buf[..n], spy_idx) {
                            let newly_pressed = mask & !conn.last_button_mask;
                            conn.last_button_mask = mask;
                            if (newly_pressed & (1 << 5)) != 0 {
                                let target = next_dpi_speed(&prefs.dpi_speeds, prefs.active_dpi);
                                log_info(&format!("Physical DPI button pressed -> {target} DPI"));
                                ensure_host_mode(conn, false);
                                if let Some(&dpi_idx) =
                                    conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_DPI)
                                {
                                    let clamped =
                                        target.clamp(conn.caps.min_dpi, conn.caps.max_dpi);
                                    if set_dpi(&conn.device, conn.caps.device_index, dpi_idx, clamped)
                                        .is_ok()
                                    {
                                        conn.caps.current_dpi = Some(clamped);
                                        prefs.active_dpi = clamped;
                                        if prefs.notifications_enabled && window_hidden.load(Ordering::Relaxed) {
                                            notify_dpi_changed(clamped);
                                        }
                                        let _ = evt_tx
                                            .send(HardwareEvent::DpiApplied { dpi: clamped });
                                    }
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {
                        log_info("G102 disconnected");
                        active = None;
                        let _ = evt_tx.send(HardwareEvent::Disconnected);
                    }
                }
            } else {
                thread::sleep(Duration::from_millis(50));
                // No button spy: ping the mouse to detect unplugging.
                if last_ping.elapsed() >= scan_interval {
                    last_ping = Instant::now();
                    if get_feature_index(&conn.device, conn.caps.device_index, FEAT_FEATURE_SET)
                        .is_err()
                    {
                        log_info("G102 disconnected");
                        active = None;
                        let _ = evt_tx.send(HardwareEvent::Disconnected);
                    }
                }
            }
        } else {
            thread::sleep(Duration::from_millis(120));
        }

        // Automatically reapply saved RGB + DPI + Polling Rate whenever a G102 connects!
        if active.is_none() && last_scan.elapsed() >= scan_interval {
            last_scan = Instant::now();
            match scan_devices(&mut api) {
                ScanResult::Connected(mut conn) => {
                    last_incompat = None;
                    log_info(&format!(
                        "Connected compatible G102: {} (PID 0x{:04X})",
                        conn.caps.model_name, conn.caps.pid
                    ));
                    ensure_host_mode(&mut conn, false);
                    if let Some(&dpi_idx) = conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_DPI) {
                        let clamped = prefs
                            .active_dpi
                            .clamp(conn.caps.min_dpi, conn.caps.max_dpi);
                        if set_dpi(&conn.device, conn.caps.device_index, dpi_idx, clamped).is_ok() {
                            conn.caps.current_dpi = Some(clamped);
                        }
                    }
                    if let Some(&rate_idx) =
                        conn.caps.feature_indices.get(&FEAT_ADJUSTABLE_REPORT_RATE)
                    {
                        if set_polling_rate(
                            &conn.device,
                            conn.caps.device_index,
                            rate_idx,
                            prefs.polling_rate_hz,
                        )
                        .is_ok()
                        {
                            conn.caps.current_polling_rate = Some(prefs.polling_rate_hz);
                        }
                    }
                    if conn.caps.has_rgb_control {
                        match apply_rgb_for_conn(&mut conn, &prefs.rgb) {
                            Ok(msg) => {
                                let _ = evt_tx.send(HardwareEvent::RgbApplied(msg));
                            }
                            Err(err) => {
                                log_error(&err);
                                let _ = evt_tx.send(HardwareEvent::Error(err));
                            }
                        }
                    }
                    let _ = evt_tx.send(HardwareEvent::Connected(conn.caps.clone()));
                        if cfg!(windows) && notify_startup_dpi && prefs.notifications_enabled {
                            notify_startup_dpi = false;
                            let dpi_val = conn.caps.current_dpi.unwrap_or(prefs.active_dpi);
                            notify_dpi_changed(dpi_val);
                        }
                    active = Some(conn);
                }
                ScanResult::Incompatible(info) => {
                    let key = (info.vid, info.pid);
                    if last_incompat != Some(key) {
                        last_incompat = Some(key);
                        log_warn(&format!(
                            "Incompatible mouse detected: {} (VID 0x{:04X}, PID 0x{:04X})",
                            info.name, info.vid, info.pid
                        ));
                        let _ = evt_tx.send(HardwareEvent::IncompatibleMouse(info));
                    }
                }
                ScanResult::None => {
                    if last_incompat.is_some() {
                        last_incompat = None;
                        let _ = evt_tx.send(HardwareEvent::Disconnected);
                    }
                }
            }
        }
    }
}

enum ScanResult {
    Connected(ActiveConnection),
    Incompatible(IncompatibleMouseInfo),
    None,
}

fn scan_devices(api: &mut HidApi) -> ScanResult {
    if api.refresh_devices().is_err() {
        return ScanResult::None;
    }

    let mut g102_candidates = Vec::new();
    let mut incompat_logitech: Option<IncompatibleMouseInfo> = None;
    let mut incompat_other: Option<IncompatibleMouseInfo> = None;

    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let up = info.usage_page();
        let usage = info.usage();

        if vid == LOGITECH_VID {
            let is_g203 = info
                .product_string()
                .map(|s| s.to_ascii_uppercase().contains("G203"))
                .unwrap_or(false);
            if !is_g203 {
                if let Some(catalog) = lookup_g102_by_pid(pid) {
                    if up == 0xFF00 {
                        g102_candidates.push((info, catalog));
                    }
                    continue;
                }
            }
            if up == 0x0001 && usage == 0x0002 {
                let name = info
                    .product_string()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Logitech Mouse")
                    .to_string();
                incompat_logitech = Some(IncompatibleMouseInfo {
                    name,
                    vid,
                    pid,
                    is_logitech: true,
                });
            }
        } else if up == 0x0001 && usage == 0x0002 {
            let name = info
                .product_string()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("USB HID Mouse")
                .to_string();
            let upper = name.to_ascii_uppercase();
            if vid == 0x06CB || vid == 0x04F3 || upper.contains("SYNA") || upper.contains("TOUCHPAD") {
                continue;
            }
            if incompat_other.is_none() {
                incompat_other = Some(IncompatibleMouseInfo {
                    name,
                    vid,
                    pid,
                    is_logitech: false,
                });
            }
        }
    }

    g102_candidates.sort_by_key(|(info, _)| (info.usage() != 0x0002, info.interface_number()));

    for (info, catalog) in g102_candidates {
        let Ok(dev) = api.open_path(info.path()) else {
            continue;
        };

        if let Some((caps, effects_map)) =
            probe_capabilities(&dev, info.product_id(), DIRECT_DEVICE_INDEX, catalog)
        {
            let spy_idx = caps.feature_indices.get(&FEAT_MOUSE_BUTTON_SPY).copied();
            if let Some(idx) = spy_idx {
                let _ = set_button_spy(&dev, caps.device_index, idx, true);
            }
            return ScanResult::Connected(ActiveConnection {
                device: dev,
                caps,
                rgb_8071_effects: effects_map,
                host_mode_active: false,
                rgb_sw_control_active: false,
                last_sent_rgb: None,
                last_button_mask: 0,
                spy_idx,
            });
        }
    }

    if let Some(bad) = incompat_logitech.or(incompat_other) {
        ScanResult::Incompatible(bad)
    } else {
        ScanResult::None
    }
}

fn probe_capabilities(
    dev: &HidDevice,
    pid: u16,
    device_index: u8,
    catalog: &KnownDevice,
) -> Option<(DeviceCapabilities, HashMap<u16, u8>)> {
    let feature_set_idx = get_feature_index(dev, device_index, FEAT_FEATURE_SET)
        .ok()
        .flatten()?;

    let enumerated = enumerate_features(dev, device_index, feature_set_idx).ok()?;
    let mut feature_indices = HashMap::new();
    let mut raw_features = Vec::with_capacity(enumerated.len());
    for (idx, feat_id) in enumerated {
        feature_indices.insert(feat_id, idx);
        raw_features.push(feat_id);
    }

    let model_name = feature_indices
        .get(&FEAT_DEVICE_NAME)
        .and_then(|&idx| read_device_name(dev, device_index, idx).ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| catalog.name.to_string());

    let firmware_version = feature_indices
        .get(&FEAT_DEVICE_INFO)
        .and_then(|&idx| read_firmware_version(dev, device_index, idx).ok());

    let mut min_dpi = catalog.default_min_dpi;
    let mut max_dpi = catalog.default_max_dpi;
    let mut dpi_step = 50u16;
    let mut current_dpi = None;
    let has_dpi_control = feature_indices.contains_key(&FEAT_ADJUSTABLE_DPI);

    if let Some(&dpi_idx) = feature_indices.get(&FEAT_ADJUSTABLE_DPI) {
        if let Ok((lo, hi, step)) = read_dpi_range(dev, device_index, dpi_idx) {
            min_dpi = lo;
            max_dpi = hi;
            dpi_step = step;
        }
        current_dpi = read_current_dpi(dev, device_index, dpi_idx).ok();
    }

    let mut supported_polling_rates = vec![125, 250, 500, 1000];
    let mut current_polling_rate = None;
    let has_report_rate = feature_indices.contains_key(&FEAT_ADJUSTABLE_REPORT_RATE);
    if let Some(&rate_idx) = feature_indices.get(&FEAT_ADJUSTABLE_REPORT_RATE) {
        supported_polling_rates = read_supported_polling_rates(dev, device_index, rate_idx);
        current_polling_rate = read_polling_rate(dev, device_index, rate_idx).ok();
    }

    let mut rgb_engine = RgbEngineKind::None;
    let mut rgb_zones = Vec::new();
    let mut supported_rgb_effects = Vec::new();
    let mut rgb_8071_effects = HashMap::new();

    if let Some(&rgb_idx) = feature_indices.get(&FEAT_RGB_EFFECTS) {
        rgb_engine = RgbEngineKind::RgbEffects8071;
        supported_rgb_effects = vec![
            RgbEffectKind::Off,
            RgbEffectKind::Static,
            RgbEffectKind::Breathing,
            RgbEffectKind::ColorCycle,
            RgbEffectKind::ColorWave,
        ];
        if let Ok((_clusters, map)) = discover_rgb_8071_effects(dev, device_index, rgb_idx) {
            rgb_8071_effects = map;
        }
    } else if let Some(&rgb_idx) = feature_indices.get(&FEAT_COLOR_LED_EFFECTS) {
        if let Ok((zones, effects)) = probe_rgb_8070(dev, device_index, rgb_idx) {
            if !zones.is_empty() {
                rgb_engine = RgbEngineKind::ColorLedEffects8070;
                rgb_zones = zones;
                supported_rgb_effects = effects;
            }
        }
    }

    let caps = DeviceCapabilities {
        model_name,
        pid,
        device_index,
        firmware_version,
        has_dpi_control,
        min_dpi,
        max_dpi,
        dpi_step,
        current_dpi,
        has_rgb_control: rgb_engine != RgbEngineKind::None,
        rgb_engine,
        rgb_zones,
        supported_rgb_effects,
        has_button_spy: feature_indices.contains_key(&FEAT_MOUSE_BUTTON_SPY),
        has_onboard_profiles: feature_indices.contains_key(&FEAT_ONBOARD_PROFILES),
        has_report_rate,
        supported_polling_rates,
        current_polling_rate,
        button_count: catalog.default_buttons,
        raw_features,
        feature_indices,
    };

    Some((caps, rgb_8071_effects))
}
