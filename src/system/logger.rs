use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const LOG_FILE_NAME: &str = "rusto_g102.log";

pub fn log_path() -> PathBuf {
    if let Some(cfg_path) = crate::config::AppConfig::config_path() {
        if let Some(dir) = cfg_path.parent() {
            let _ = fs::create_dir_all(dir);
            return dir.join(LOG_FILE_NAME);
        }
    }
    PathBuf::from(LOG_FILE_NAME)
}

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
        .open(log_path())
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

#[allow(dead_code)]
pub fn log_debug(msg: &str) {
    log_line("DEBUG", msg);
}
