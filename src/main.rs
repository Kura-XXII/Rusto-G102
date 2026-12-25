#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod devices;
mod hidpp;
mod system;
mod ui;

use eframe::egui;
use tracing_subscriber::EnvFilter;

fn main() -> eframe::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("rusto_g102=debug,info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    let args: Vec<String> = std::env::args().collect();
    let is_restarting = args.iter().any(|a| a == "--restarting");
    let is_startup_login = args.iter().any(|a| a == "--startup");
    let run_daemon = args.iter().any(|a| a == "--daemon" || a == "--startup");
    if run_daemon {
        crate::system::daemon::run_headless(is_restarting, is_startup_login);
        return Ok(());
    }
    let start_hidden = false;
    let Some(instance_guard) = crate::system::single_instance::acquire(is_restarting) else {
        crate::system::logger::log_line("INFO", "Another instance of Rusto G102 is already running; focusing existing window.");
        return Ok(());
    };
    crate::system::logger::log_line("INFO", "=== Starting Rusto G102 (Pure Rust) ===");

    let initial_cfg = config::AppConfig::load();
    let icon_data = image::load_from_memory(include_bytes!("../assets/rusto_g102_logo.png"))
        .ok()
        .map(|img| {
            let rgba = img
                .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            let (width, height) = rgba.dimensions();
            egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            }
        });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Rusto G102")
        .with_inner_size([initial_cfg.window_width, initial_cfg.window_height])
        .with_decorations(false)
        .with_visible(!start_hidden)
        .with_active(!start_hidden)
        .with_min_inner_size([860.0, 580.0])
        .with_app_id("com.rustog102.app");
    if start_hidden {
        viewport = viewport.with_position([-10000.0, -10000.0]);
    }
    if let Some(icon) = icon_data {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rusto G102",
        options,
        Box::new(move |cc| {
            let show_flag = instance_guard.start_listener(cc.egui_ctx.clone());
            Ok(Box::new(app::LogitechG102HubApp::new(cc, show_flag, start_hidden)))
        }),
    )
}
