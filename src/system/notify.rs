#[cfg(windows)]
const WINDOWS_AUMID: &str = "KuraXXI.RustoG102";

/// Registers Rusto G102's AppUserModelID under HKCU (no admin required) so Windows 10/11
/// toast notifications display "Rusto G102" and its logo instead of "Windows PowerShell".
#[cfg(windows)]
fn ensure_windows_aumid() -> bool {
    use directories::BaseDirs;
    use std::fs;
    use std::sync::OnceLock;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    static REGISTERED: OnceLock<bool> = OnceLock::new();
    *REGISTERED.get_or_init(|| {
        let icon_path = BaseDirs::new().and_then(|dirs| {
            let dir = dirs.config_dir().join("Rusto G102");
            let _ = fs::create_dir_all(&dir);
            let p = dir.join("rusto_g102_logo.png");
            let bytes = include_bytes!("../../assets/rusto_g102_logo.png");
            let need_write = fs::read(&p).map(|b| b != bytes).unwrap_or(true);
            if need_write {
                fs::write(&p, bytes).ok()?;
            }
            Some(p)
        });

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key_path = format!(r"Software\Classes\AppUserModelId\{WINDOWS_AUMID}");
        let Ok((key, _)) = hkcu.create_subkey(&key_path) else {
            return false;
        };
        if key.set_value("DisplayName", &"Rusto G102").is_err() {
            return false;
        }
        let _ = key.set_value("IconBackgroundColor", &"00000000");
        if let Some(p) = icon_path {
            let _ = key.set_value("IconUri", &p.to_string_lossy().to_string());
        }
        true
    })
}

#[cfg(windows)]
pub fn show_notification(title: &str, body: &str) {
    use winrt_notification::{Duration, Sound, Toast};

    let app_id = if ensure_windows_aumid() {
        WINDOWS_AUMID
    } else {
        Toast::POWERSHELL_APP_ID
    };

    let result = Toast::new(app_id)
        .title(title)
        .text1(body)
        .sound(Some(Sound::Default))
        .duration(Duration::Short)
        .show();

    if let Err(err) = result {
        tracing::warn!("Windows toast notification failed: {err}");
    } else {
        tracing::info!("Toast shown: {title} — {body}");
    }
}

#[cfg(target_os = "linux")]
pub fn show_notification(title: &str, body: &str) {
    let result = notify_rust::Notification::new()
        .summary(title)
        .body(body)
        .appname("Rusto G102")
        .timeout(notify_rust::Timeout::Milliseconds(2500))
        .show();

    if let Err(err) = result {
        tracing::warn!("Linux notification failed: {err}");
    } else {
        tracing::info!("Notification shown: {title} — {body}");
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn show_notification(title: &str, body: &str) {
    tracing::info!("[Notification] {title} — {body}");
}

pub fn notify_dpi_changed(dpi: u16) {
    show_notification("DPI Changed", &format!("{dpi} DPI"));
}
