#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GhubCloseOutcome {
    NotRunning,
    GracefullyClosed,
    CouldNotClose(String),
}

/// Names of Logitech G HUB desktop UI processes ONLY.
/// Never touches kernel drivers, Logitech Update Service, or unrelated Logitech software.
#[cfg(windows)]
const GHUB_UI_PROCESS_NAMES: &[&str] = &["lghub.exe", "lghub_system_tray.exe"];

#[cfg(windows)]
pub fn is_ghub_running() -> bool {
    !find_ghub_pids().is_empty()
}

#[cfg(not(windows))]
pub fn is_ghub_running() -> bool {
    false
}

/// Checks for Logitech G HUB and sends a polite `WM_CLOSE` to its top-level windows.
/// Never calls `TerminateProcess` or touches drivers/services.
#[cfg(windows)]
pub fn close_ghub_gracefully() -> GhubCloseOutcome {
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    let pids = find_ghub_pids();
    if pids.is_empty() {
        return GhubCloseOutcome::NotRunning;
    }

    struct EnumCtx {
        target_pids: Vec<u32>,
        posted_count: usize,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut EnumCtx);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if ctx.target_pids.contains(&pid) {
            if PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                ctx.posted_count += 1;
            }
        }
        1
    }

    let mut ctx = EnumCtx {
        target_pids: pids,
        posted_count: 0,
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
    }

    if ctx.posted_count == 0 {
        return GhubCloseOutcome::CouldNotClose(
            "G HUB is running without a closable window (e.g. background tray only). Please close it manually."
                .into(),
        );
    }

    // Give G HUB up to 2 seconds to exit gracefully.
    for _ in 0..8 {
        thread::sleep(Duration::from_millis(250));
        if find_ghub_pids().is_empty() {
            return GhubCloseOutcome::GracefullyClosed;
        }
    }

    GhubCloseOutcome::CouldNotClose(
        "Logitech G HUB did not close after a polite close request. Please close it manually to avoid conflicts."
            .into(),
    )
}

#[cfg(not(windows))]
pub fn close_ghub_gracefully() -> GhubCloseOutcome {
    GhubCloseOutcome::NotRunning
}

#[cfg(windows)]
fn find_ghub_pids() -> Vec<u32> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };

    let mut pids = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return pids;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = OsString::from_wide(&entry.szExeFile[..len])
                    .to_string_lossy()
                    .to_ascii_lowercase();

                if GHUB_UI_PROCESS_NAMES.iter().any(|&t| t == name) {
                    pids.push(entry.th32ProcessID);
                }

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    pids
}
