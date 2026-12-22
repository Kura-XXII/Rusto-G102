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

    crate::system::logger::log_line("INFO", "=== Starting Rusto G102 (Pure Rust) ===");

    let initial_cfg = config::AppConfig::load();
    let icon_data = image::load_from_memory(include_bytes!("../assets/rusto_g102_logo.png"))
        .ok()
        .map(|img| {
            let rgba = img.to_rgba8();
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
        .with_decorations(!initial_cfg.custom_title_bar)
        .with_min_inner_size([860.0, 580.0])
        .with_app_id("com.rustog102.app");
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
        Box::new(|cc| Ok(Box::new(app::LogitechG102HubApp::new(cc)))),
    )
}
