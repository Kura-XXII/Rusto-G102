#[cfg(windows)]
pub fn show_notification(title: &str, body: &str) {
    use winrt_notification::{Duration, Sound, Toast};

    let result = Toast::new(Toast::POWERSHELL_APP_ID)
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
