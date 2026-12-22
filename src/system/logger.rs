use std::fs::OpenOptions;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

pub const LOG_FILE_NAME: &str = "logitech_g102_hub.log";

pub fn log_line(level: &str, msg: &str) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let formatted = format!("[{secs}] [{level}] {msg}");

    match level {
        "ERROR" => tracing::error!("{msg}"),
        "WARN" => tracing::warn!("{msg}"),
        "DEBUG" => tracing::debug!("{msg}"),
        _ => tracing::info!("{msg}"),
    }

    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(LOG_FILE_NAME)
    {
        let _ = writeln!(file, "{formatted}");
    }
}

pub fn log_info(msg: &str) {
    log_line("INFO", msg);
}

pub fn log_warn(msg: &str) {
    log_line("WARN", msg);
}

pub fn log_error(msg: &str) {
    log_line("ERROR", msg);
}

pub fn log_debug(msg: &str) {
    log_line("DEBUG", msg);
}
