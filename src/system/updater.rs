use crate::system::logger::{log_error, log_info, log_warn};
use crossbeam_channel::Sender;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::thread;

pub const GITHUB_OWNER: &str = "Kura-XXII";
pub const GITHUB_REPO: &str = "rusto-g102";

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
    /// None = stable release (ranks higher than any pre-release with same major.minor.patch).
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
        (None, Some(_)) => true, // stable > pre-release
        (Some(_), None) => false,
        (None, None) => false,
        (Some(rp), Some(cp)) => rp > cp,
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
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                (n.contains("linux") || n.contains("rusto_g102") || n.contains("rusto-g102"))
                    && !n.ends_with(".exe")
                    && !n.ends_with(".zip")
                    && !n.ends_with(".sha256")
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = a.name.to_ascii_lowercase();
                    !n.ends_with(".exe")
                        && !n.ends_with(".zip")
                        && !n.ends_with(".tar.gz")
                        && !n.ends_with(".sha256")
                        && !n.ends_with(".md")
                })
            })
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
                            "Update available: {} (current {current_version})",
                            info.tag_name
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
                    "No compatible binary found in this release.".into(),
                ));
                return;
            };

            let user_agent = format!("RustoG102/{current_version}");
            log_info(&format!("Downloading update from {url}"));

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

            let current_exe = match std::env::current_exe() {
                Ok(p) => p,
                Err(e) => {
                    let msg = format!("Could not locate current executable: {e}");
                    log_error(&msg);
                    let _ = tx.send(UpdateEvent::DownloadFailed(msg));
                    return;
                }
            };

            let new_path = temp_update_path(&current_exe);
            let mut file = match File::create(&new_path) {
                Ok(f) => f,
                Err(e) => {
                    let msg = format!("Could not create temp file: {e}");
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

            if let Err(e) = install_and_relaunch(&current_exe, &new_path) {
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

fn temp_update_path(current_exe: &PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        current_exe.with_extension("new.exe")
    }
    #[cfg(not(windows))]
    {
        let mut p = current_exe.clone().into_os_string();
        p.push(".new");
        PathBuf::from(p)
    }
}

#[cfg(unix)]
fn install_and_relaunch(current_exe: &PathBuf, new_path: &PathBuf) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(new_path)
        .map_err(|e| format!("metadata failed: {e}"))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(new_path, perms).map_err(|e| format!("chmod failed: {e}"))?;

    fs::rename(new_path, current_exe).map_err(|e| format!("replace failed: {e}"))?;
    Command::new(current_exe)
        .spawn()
        .map_err(|e| format!("relaunch failed: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn install_and_relaunch(current_exe: &PathBuf, new_path: &PathBuf) -> Result<(), String> {
    // Windows cannot overwrite a running executable directly: wait briefly, swap, and relaunch.
    let target = current_exe.to_string_lossy().replace('\'', "''");
    let source = new_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Start-Sleep -Milliseconds 700; Move-Item -Force '{}' '{}'; Start-Process '{}'",
        source, target, target
    );
    Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn()
        .map_err(|e| format!("relaunch helper failed: {e}"))?;
    Ok(())
}
