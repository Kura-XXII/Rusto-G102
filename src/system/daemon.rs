use crate::config::AppConfig;
use crate::hidpp::worker::{HardwareEvent, HardwareWorkerHandle, WorkerPrefs};
use crate::system::logger::log_info;
use crate::system::tray::TrayAction;
use crossbeam_channel::{Receiver, Sender};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const INSTANCE_ADDR: &str = "127.0.0.1:47102";

/// Uses `current_exe()` directly so AppImage handoffs reuse the existing FUSE mount
/// instead of spawning a new stacked AppImage wrapper process every time.
fn spawn_or_exec(args: &[&str]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Replace current process in-place: zero duplicate PID, zero leftover AppImage mounts!
        let _ = Command::new(&exe).args(args).exec();
        // Fallback only if exec() unexpectedly fails
        let _ = Command::new(&exe).args(args).spawn();
    }
    #[cfg(windows)]
    {
        let _ = Command::new(&exe).args(args).spawn();
    }
}

/// Runs Rusto G102 in ultra-light headless daemon mode (~6 MB RAM, zero GPU/UI).
pub fn run_headless(wait_for_handoff: bool, notify_on_startup: bool) {
    let deadline = Instant::now() + if wait_for_handoff {
        Duration::from_secs(8)
    } else {
        Duration::ZERO
    };

    let listener = loop {
        match TcpListener::bind(INSTANCE_ADDR) {
            Ok(l) => {
                let _ = l.set_nonblocking(true);
                break l;
            }
            Err(e) => {
                if wait_for_handoff && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(20));
                    continue;
                }
                log_info(&format!("Daemon failed to bind {INSTANCE_ADDR}: {e}"));
                return;
            }
        }
    };

    log_info("=== Starting Rusto G102 Headless Daemon (~6 MB mode, no GPU/UI) ===");

    let mut cfg = AppConfig::load();
    let prefs = WorkerPrefs {
        dpi_speeds: cfg.dpi_speeds.clone(),
        active_dpi: cfg.active_dpi,
        polling_rate_hz: cfg.polling_rate_hz,
        notifications_enabled: cfg.notifications_enabled,
        ghub_auto_close: cfg.ghub_auto_close,
        rgb: cfg.rgb.clone(),
    };
    let worker = HardwareWorkerHandle::spawn(prefs, true, notify_on_startup);

    #[cfg(windows)]
    crate::system::tray::apply_windows_menu_theme(cfg.theme);

    let (tray_tx, tray_rx): (Sender<TrayAction>, Receiver<TrayAction>) =
        crossbeam_channel::unbounded();
    let stop_tray = Arc::new(AtomicBool::new(false));
    let _tray_guard = start_headless_tray(tray_tx, Arc::clone(&stop_tray));
    if _tray_guard.is_none() {
        log_info("Warning: headless system tray could not be created.");
    }

    let mut exit_action: Option<Option<&'static str>> = None;

    while exit_action.is_none() {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
                let mut buf = [0u8; 32];
                if let Ok(n) = stream.read(&mut buf) {
                    let msg = String::from_utf8_lossy(&buf[..n]);
                    if msg.starts_with("SHOW") {
                        exit_action = Some(Some("dashboard"));
                        break;
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => {}
        }

        while let Ok(action) = tray_rx.try_recv() {
            match action {
                TrayAction::ShowWindow | TrayAction::OpenDashboard => {
                    exit_action = Some(Some("dashboard"));
                    break;
                }
                TrayAction::OpenDeviceTuning => {
                    exit_action = Some(Some("tuning"));
                    break;
                }
                TrayAction::OpenSettings => {
                    exit_action = Some(Some("settings"));
                    break;
                }
                TrayAction::ExitApp => {
                    exit_action = Some(None);
                    break;
                }
            }
        }

        // Windows: the tray icon lives on this thread and needs its messages dispatched.
        #[cfg(windows)]
        pump_windows_messages();

        // Persist DPI changes made with the mouse button while the window is closed.
        while let Ok(event) = worker.rx.try_recv() {
            if let HardwareEvent::DpiApplied { dpi } = event {
                cfg.active_dpi = dpi;
                let _ = cfg.save();
            }
        }
        thread::sleep(Duration::from_millis(80));
    }

    stop_tray.store(true, Ordering::Relaxed);
    drop(listener);

    match exit_action {
        Some(Some(page)) => {
            log_info(&format!("Daemon handing off to UI window (page={page})"));
            worker.handoff_shutdown();
            drop(_tray_guard);
            let page_arg = format!("--page={page}");
            spawn_or_exec(&["--ui", "--restarting", &page_arg]);
        }
        _ => {
            log_info("Daemon exiting completely.");
            worker.release_and_shutdown();
        }
    }
}

#[cfg(windows)]
fn pump_windows_messages() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    };
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Hands off from the GUI process to the headless daemon (replaces process in-place on Unix!).
pub fn spawn_daemon_handoff() {
    spawn_or_exec(&["--daemon", "--restarting"]);
}

#[allow(dead_code)]
pub fn signal_show() {
    if let Ok(mut stream) = TcpStream::connect(INSTANCE_ADDR) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
        let _ = stream.write_all(b"SHOW\n");
        let _ = stream.flush();
    }
}

#[cfg(target_os = "linux")]
fn start_headless_tray(tx: Sender<TrayAction>, stop: Arc<AtomicBool>) -> Option<()> {
    use tray_icon::menu::MenuEvent;
    use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
    let _ = thread::Builder::new()
        .name("rusto-daemon-tray-linux".into())
        .spawn(move || {
            if gtk::init().is_err() {
                return;
            }
            let Some(tray) = crate::system::tray::AppTray::try_create() else {
                return;
            };
            let show_id = tray.show_id().clone();
            let dashboard_id = tray.dashboard_id().clone();
            let tuning_id = tray.tuning_id().clone();
            let settings_id = tray.settings_id().clone();
            let exit_id = tray.exit_id().clone();

            let _source = gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
                if stop.load(Ordering::Relaxed) {
                    gtk::main_quit();
                    return gtk::glib::ControlFlow::Break;
                }
                if let Ok(event) = MenuEvent::receiver().try_recv() {
                    let act = if event.id == show_id {
                        Some(TrayAction::ShowWindow)
                    } else if event.id == dashboard_id {
                        Some(TrayAction::OpenDashboard)
                    } else if event.id == tuning_id {
                        Some(TrayAction::OpenDeviceTuning)
                    } else if event.id == settings_id {
                        Some(TrayAction::OpenSettings)
                    } else if event.id == exit_id {
                        Some(TrayAction::ExitApp)
                    } else {
                        None
                    };
                    if let Some(a) = act {
                        let _ = tx.send(a);
                    }
                }
                if let Ok(event) = TrayIconEvent::receiver().try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let _ = tx.send(TrayAction::ShowWindow);
                    }
                }
                gtk::glib::ControlFlow::Continue
            });
            let _keep_alive = tray;
            gtk::main();
        });
    Some(())
}

#[cfg(windows)]
fn start_headless_tray(
    tx: Sender<TrayAction>,
    stop: Arc<AtomicBool>,
) -> Option<crate::system::tray::AppTray> {
    use tray_icon::menu::MenuEvent;
    use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
    let tray = crate::system::tray::AppTray::try_create()?;
    let show_id = tray.show_id().clone();
    let dashboard_id = tray.dashboard_id().clone();
    let tuning_id = tray.tuning_id().clone();
    let settings_id = tray.settings_id().clone();
    let exit_id = tray.exit_id().clone();

    let _ = thread::Builder::new()
        .name("rusto-daemon-tray-win".into())
        .spawn(move || loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if let Ok(event) = MenuEvent::receiver().try_recv() {
                let act = if event.id == show_id {
                    Some(TrayAction::ShowWindow)
                } else if event.id == dashboard_id {
                    Some(TrayAction::OpenDashboard)
                } else if event.id == tuning_id {
                    Some(TrayAction::OpenDeviceTuning)
                } else if event.id == settings_id {
                    Some(TrayAction::OpenSettings)
                } else if event.id == exit_id {
                    Some(TrayAction::ExitApp)
                } else {
                    None
                };
                if let Some(a) = act {
                    let _ = tx.send(a);
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let _ = tx.send(TrayAction::ShowWindow);
                }
            }
            thread::sleep(Duration::from_millis(80));
        });
    Some(tray)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn start_headless_tray(_tx: Sender<TrayAction>, _stop: Arc<AtomicBool>) -> Option<()> {
    None
}
