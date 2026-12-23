const APP_RUN_KEY_NAME: &str = "RustoG102";

#[cfg(windows)]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| format!("Could not open Windows Run registry key: {e}"))?;

    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not resolve executable path: {e}"))?;
        let quoted = format!("\"{}\" --startup", exe.display());
        key.set_value(APP_RUN_KEY_NAME, &quoted)
            .map_err(|e| format!("Could not write startup entry: {e}"))?;
    } else {
        let _ = key.delete_value(APP_RUN_KEY_NAME);
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> Result<std::path::PathBuf, String> {
    let base = directories::BaseDirs::new()
        .ok_or_else(|| "Could not determine user config directory.".to_string())?;
    Ok(base.config_dir().join("autostart").join("rusto_g102.desktop"))
}

#[cfg(target_os = "linux")]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    use std::fs;
    let path = linux_autostart_path()?;
    if enabled {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create autostart directory: {e}"))?;
        }
        // Prefer the real .AppImage path when launched from an AppImage mount.
        let exec_path = std::env::var("APPIMAGE")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().to_string()))
            .ok_or_else(|| "Could not resolve executable path.".to_string())?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Rusto G102\nExec=\"{exec_path}\" --startup\nHidden=false\nNoDisplay=false\nX-GNOME-Autostart-enabled=true\n"
        );
        fs::write(&path, content)
            .map_err(|e| format!("Could not write autostart entry: {e}"))?;
        crate::system::logger::log_info(&format!("Linux autostart enabled: {}", path.display()));
    } else if path.exists() {
        let _ = fs::remove_file(&path);
        crate::system::logger::log_info("Linux autostart disabled.");
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    crate::system::logger::log_info(&format!(
        "Start on login toggled to {enabled} (unsupported on this OS)"
    ));
    Ok(())
}

#[cfg(windows)]
#[allow(dead_code)]
pub fn is_start_with_windows_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .and_then(|key| key.get_value::<String, _>(APP_RUN_KEY_NAME))
        .is_ok()
}

#[cfg(target_os = "linux")]
#[allow(dead_code)]
pub fn is_start_with_windows_enabled() -> bool {
    linux_autostart_path().map(|p| p.exists()).unwrap_or(false)
}

#[cfg(not(any(windows, target_os = "linux")))]
#[allow(dead_code)]
pub fn is_start_with_windows_enabled() -> bool {
    false
}
