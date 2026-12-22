const APP_RUN_KEY_NAME: &str = "LogitechG102Hub";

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
        let quoted = format!("\"{}\"", exe.display());
        key.set_value(APP_RUN_KEY_NAME, &quoted)
            .map_err(|e| format!("Could not write startup entry: {e}"))?;
    } else {
        let _ = key.delete_value(APP_RUN_KEY_NAME);
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    crate::system::logger::log_info(&format!(
        "Start with Windows toggled to {enabled} (Windows registry unavailable on this OS)"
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

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn is_start_with_windows_enabled() -> bool {
    false
}
