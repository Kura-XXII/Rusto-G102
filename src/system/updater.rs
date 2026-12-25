use crate::system::logger::{log_error, log_info, log_warn};
use crossbeam_channel::Sender;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::thread;

pub const GITHUB_OWNER: &str = "Kura-XXII";
pub const GITHUB_REPO: &str = "Rusto-G102";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    #[cfg(windows)]
    WindowsExe,
    #[cfg(target_os = "linux")]
    AppImage,
    #[cfg(target_os = "linux")]
    Deb,
    #[cfg(not(windows))]
    RawBinary,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub is_prerelease: bool,
    pub release_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub expected_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    CheckStarted { manual: bool },
    UpToDate { manual: bool },
    UpdateAvailable { info: UpdateInfo, manual: bool },
    CheckFailed { message: String, manual: bool },
    DownloadProgress { progress: f32, downloaded: u64, total: u64 },
    ReadyToRestart,
    DownloadFailed(String),
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<(String, u64)>,
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let cleaned = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let (core, pre_part) = match cleaned.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (cleaned, None),
    };
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let pre = pre_part.map(|p| {
        let mut parts = p.split('.');
        let label = parts.next().unwrap_or("").to_ascii_lowercase();
        let num = parts.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        (label, num)
    });
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

fn is_newer(remote_tag: &str, current_ver: &str) -> bool {
    let (Some(r), Some(c)) = (parse_semver(remote_tag), parse_semver(current_ver)) else {
        return false;
    };
    if (r.major, r.minor, r.patch) != (c.major, c.minor, c.patch) {
        return (r.major, r.minor, r.patch) > (c.major, c.minor, c.patch);
    }
    match (&r.pre, &c.pre) {
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (None, None) => false,
        (Some(rp), Some(cp)) => rp > cp,
    }
}

pub fn detect_install_kind() -> InstallKind {
    #[cfg(windows)]
    {
        InstallKind::WindowsExe
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var("APPIMAGE").map(|v| !v.is_empty()).unwrap_or(false) {
            return InstallKind::AppImage;
        }
        if let Ok(exe) = std::env::current_exe() {
            let s = exe.to_string_lossy();
            if s.starts_with("/usr/bin/") || s.starts_with("/usr/local/bin/") {
                return InstallKind::Deb;
            }
        }
        InstallKind::RawBinary
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        InstallKind::RawBinary
    }
}

fn pick_platform_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(windows)]
    {
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe") && (n.contains("rusto") || n.contains("g102"))
            })
            .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".exe")))
    }
    #[cfg(target_os = "linux")]
    {
        match detect_install_kind() {
            InstallKind::AppImage => assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage")),
            InstallKind::Deb => assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".deb")),
            InstallKind::RawBinary => assets
                .iter()
                .find(|a| {
                    let n = a.name.to_ascii_lowercase();
                    (n.contains("linux") || n.contains("rusto_g102") || n.contains("rusto-g102"))
                        && !n.ends_with(".exe")
                        && !n.ends_with(".zip")
                        && !n.ends_with(".deb")
                        && !n.ends_with(".appimage")
                        && !n.ends_with(".sha256")
                })
                .or_else(|| {
                    assets
                        .iter()
                        .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
                }),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        assets.first()
    }
}

pub fn spawn_update_check(
    current_version: &'static str,
    include_prerelease: bool,
    manual: bool,
    tx: Sender<UpdateEvent>,
) {
    let _ = tx.send(UpdateEvent::CheckStarted { manual });
    let _ = thread::Builder::new()
        .name("rusto-update-check".into())
        .spawn(move || {
            let user_agent = format!("RustoG102/{current_version}");
            let result = if include_prerelease {
                let url = format!(
                    "https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases?per_page=20"
                );
                log_info(&format!("Checking updates (pre-release enabled): {url}"));
                ureq::get(&url)
                    .set("User-Agent", &user_agent)
                    .set("Accept", "application/vnd.github+json")
                    .call()
                    .map_err(|e| format!("Could not reach GitHub: {e}"))
                    .and_then(|resp| {
                        resp.into_json::<Vec<GhRelease>>()
                            .map_err(|e| format!("Invalid GitHub response: {e}"))
                    })
                    .map(|list| list.into_iter().find(|r| !r.draft))
            } else {
                let url = format!(
                    "https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest"
                );
                log_info(&format!("Checking updates (stable only): {url}"));
                match ureq::get(&url)
                    .set("User-Agent", &user_agent)
                    .set("Accept", "application/vnd.github+json")
                    .call()
                {
                    Ok(resp) => resp
                        .into_json::<GhRelease>()
                        .map_err(|e| format!("Invalid GitHub response: {e}"))
                        .map(Some),
                    Err(ureq::Error::Status(404, _)) => Ok(None),
                    Err(e) => Err(format!("Could not reach GitHub: {e}")),
                }
            };

            match result {
                Ok(Some(rel)) => {
                    if is_newer(&rel.tag_name, current_version) {
                        let asset = pick_platform_asset(&rel.assets);
                        let info = UpdateInfo {
                            version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
                            tag_name: rel.tag_name,
                            is_prerelease: rel.prerelease,
                            release_url: rel.html_url,
                            asset_name: asset.map(|a| a.name.clone()),
                            download_url: asset.map(|a| a.browser_download_url.clone()),
                            expected_size: asset.map(|a| a.size).filter(|&s| s > 0),
                        };
                        log_info(&format!(
                            "Update available: {} (current {current_version}, mode={:?})",
                            info.tag_name,
                            detect_install_kind()
                        ));
                        let _ = tx.send(UpdateEvent::UpdateAvailable { info, manual });
                    } else {
                        log_info(&format!(
                            "Already up to date (current {current_version}, remote {})",
                            rel.tag_name
                        ));
                        let _ = tx.send(UpdateEvent::UpToDate { manual });
                    }
                }
                Ok(None) => {
                    log_info("No published releases found on GitHub.");
                    let _ = tx.send(UpdateEvent::UpToDate { manual });
                }
                Err(message) => {
                    log_warn(&format!("Update check failed: {message}"));
                    let _ = tx.send(UpdateEvent::CheckFailed { message, manual });
                }
            }
        });
}

pub fn spawn_update_download(info: UpdateInfo, current_version: &'static str, tx: Sender<UpdateEvent>) {
    let _ = thread::Builder::new()
        .name("rusto-update-download".into())
        .spawn(move || {
            let Some(url) = info.download_url.clone() else {
                let _ = tx.send(UpdateEvent::DownloadFailed(
                    "No compatible package found for this installation type.".into(),
                ));
                return;
            };

            let kind = detect_install_kind();
            let user_agent = format!("RustoG102/{current_version}");
            log_info(&format!("Downloading update ({kind:?}) from {url}"));

            let resp = match ureq::get(&url).set("User-Agent", &user_agent).call() {
                Ok(r) => r,
                Err(e) => {
                    let msg = format!("Download failed: {e}");
                    log_error(&msg);
                    let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                    return;
                }
            };

            let total = resp
                .header("Content-Length")
                .and_then(|v| v.parse::<u64>().ok())
                .or(info.expected_size)
                .unwrap_or(0);

            let (target_path, new_path) = match resolve_target_paths(kind, info.asset_name.as_deref()) {
                Ok(pair) => pair,
                Err(e) => {
                    log_error(&e);
                    let _ = tx.send(UpdateEvent::DownloadFailed(e));
                    return;
                }
            };

            let mut file = match File::create(&new_path) {
                Ok(f) => f,
                Err(e) => {
                    let msg = format!("Could not create the update file (is the app folder writable?): {e}");
                    log_error(&msg);
                    let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                    return;
                }
            };

            let mut reader = resp.into_reader();
            let mut buf = [0u8; 32 * 1024];
            let mut downloaded: u64 = 0;

            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = file.write_all(&buf[..n]) {
                            let msg = format!("Write error during update: {e}");
                            log_error(&msg);
                            let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                            return;
                        }
                        downloaded += n as u64;
                        let progress = if total > 0 {
                            (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                        } else {
                            0.5
                        };
                        let _ = tx.send(UpdateEvent::DownloadProgress {
                            progress,
                            downloaded,
                            total,
                        });
                    }
                    Err(e) => {
                        let msg = format!("Read error during update: {e}");
                        log_error(&msg);
                        let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                        return;
                    }
                }
            }
            drop(file);

            if let Some(expected) = info.expected_size {
                if downloaded != expected {
                    let _ = std::fs::remove_file(&new_path);
                    let msg = format!("Incomplete download ({downloaded} of {expected} bytes).");
                    log_error(&msg);
                    let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                    return;
                }
            }

            if let Err(e) = install_update(kind, &target_path, &new_path) {
                log_error(&format!("Failed to install update: {e}"));
                let _ = tx.send(UpdateEvent::DownloadFailed(e));
                return;
            }

            let _ = tx.send(UpdateEvent::DownloadProgress {
                progress: 1.0,
                downloaded,
                total: total.max(downloaded),
            });
            let _ = tx.send(UpdateEvent::ReadyToRestart);
        });
}

fn resolve_target_paths(kind: InstallKind, asset_name: Option<&str>) -> Result<(PathBuf, PathBuf), String> {
    #[cfg(windows)]
    {
        let _ = (kind, asset_name);
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Could not locate current executable: {e}"))?;
        let new_path = current_exe.with_extension("new.exe");
        Ok((current_exe, new_path))
    }
    #[cfg(target_os = "linux")]
    {
        match kind {
            InstallKind::AppImage => {
                let appimage = std::env::var("APPIMAGE")
                    .map_err(|_| "APPIMAGE path not found.".to_string())?;
                let target = PathBuf::from(appimage);
                let mut tmp = target.clone().into_os_string();
                tmp.push(".new");
                Ok((target, PathBuf::from(tmp)))
            }
            InstallKind::Deb => {
                let name = asset_name.unwrap_or("rusto_g102_update.deb");
                let deb_path = std::env::temp_dir().join(name);
                Ok((deb_path.clone(), deb_path))
            }
            InstallKind::RawBinary => {
                let current_exe = std::env::current_exe()
                    .map_err(|e| format!("Could not locate current executable: {e}"))?;
                let mut tmp = current_exe.clone().into_os_string();
                tmp.push(".new");
                Ok((current_exe, PathBuf::from(tmp)))
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (kind, asset_name);
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Could not locate current executable: {e}"))?;
        let mut tmp = current_exe.clone().into_os_string();
        tmp.push(".new");
        Ok((current_exe, PathBuf::from(tmp)))
    }
}

#[cfg(windows)]
fn install_update(_kind: InstallKind, current_exe: &PathBuf, new_path: &PathBuf) -> Result<(), String> {
    // Untouched Windows .exe swap + relaunch flow
    let target = current_exe.to_string_lossy().replace('\'', "''");
    let source = new_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "for ($i = 0; $i -lt 40; $i++) {{ Start-Sleep -Milliseconds 500; try {{ Move-Item -Force -LiteralPath '{}' -Destination '{}' -ErrorAction Stop; break }} catch {{}} }}; Start-Process -FilePath '{}' -ArgumentList '--restarting'",
        source, target, target
    );
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn()
        .map_err(|e| format!("relaunch helper failed: {e}"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_update(kind: InstallKind, target_path: &PathBuf, new_path: &PathBuf) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    match kind {
        InstallKind::AppImage | InstallKind::RawBinary => {
            let mut perms = fs::metadata(new_path)
                .map_err(|e| format!("metadata failed: {e}"))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(new_path, perms).map_err(|e| format!("chmod failed: {e}"))?;

            fs::rename(new_path, target_path).map_err(|e| format!("replace failed: {e}"))?;
            Command::new(target_path)
                .arg("--restarting")
                .spawn()
                .map_err(|e| format!("relaunch failed: {e}"))?;
            Ok(())
        }
        InstallKind::Deb => {
            // Install .deb cleanly via pkexec AFTER the app closes, without restarting!
            let escaped = new_path.to_string_lossy().replace('\'', "'\\''");
            let cmd = format!("sleep 0.6; pkexec dpkg -i '{escaped}' && rm -f '{escaped}'");
            Command::new("sh")
                .arg("-c")
                .arg(cmd)
                .spawn()
                .map_err(|e| format!("Could not launch .deb installer: {e}"))?;
            Ok(())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn install_update(_kind: InstallKind, target_path: &PathBuf, new_path: &PathBuf) -> Result<(), String> {
    fs::rename(new_path, target_path).map_err(|e| format!("replace failed: {e}"))?;
    Command::new(target_path)
        .arg("--restarting")
        .spawn()
        .map_err(|e| format!("relaunch failed: {e}"))?;
    Ok(())
}
