//! OS-specific helpers. Windows is the real target; other platforms get functional stubs for development.

use std::path::Path;

pub struct Spawned {
    pub pid: u32,
    /// Blocks until the launched process exits.
    pub wait: Box<dyn FnOnce() + Send>,
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::SystemInformation::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::*;

    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}

    pub fn launch(exe: &str, args: &[String], cwd: &Path) -> Result<Spawned, String> {
        match std::process::Command::new(exe).args(args).current_dir(cwd).spawn() {
            Ok(mut child) => {
                let pid = child.id();
                Ok(Spawned { pid, wait: Box::new(move || { let _ = child.wait(); }) })
            }
            Err(e) if e.raw_os_error() == Some(740) => launch_elevated(exe, args, cwd),
            Err(e) => Err(e.to_string()),
        }
    }

    fn quote(a: &str) -> String {
        if a.is_empty() || a.contains([' ', '\t', '"']) {
            format!("\"{}\"", a.replace('"', "\\\""))
        } else {
            a.to_string()
        }
    }

    /// Executables that require administrator rights: go through ShellExecuteEx("runas").
    fn launch_elevated(exe: &str, args: &[String], cwd: &Path) -> Result<Spawned, String> {
        let params = args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
        let verb = wide("runas");
        let file = wide(exe);
        let par = wide(&params);
        let dir = wide(&cwd.to_string_lossy());
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = par.as_ptr();
            info.lpDirectory = dir.as_ptr();
            info.nShow = 1; // SW_SHOWNORMAL
            if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
                return Err(format!("ELEVATED LAUNCH FAILED ({})", std::io::Error::last_os_error()));
            }
            let pid = GetProcessId(info.hProcess);
            let h = SendHandle(info.hProcess);
            Ok(Spawned {
                pid,
                wait: Box::new(move || {
                    let h = h;
                    WaitForSingleObject(h.0, INFINITE);
                    CloseHandle(h.0);
                }),
            })
        }
    }

    pub fn run_script(script: &str, cwd: &Path) -> Result<i32, String> {
        let st = std::process::Command::new("cmd")
            .arg("/C")
            .raw_arg(script)
            .current_dir(cwd)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        Ok(st.code().unwrap_or(-1))
    }

    /// PIDs of all running processes whose image lives under `dir`.
    pub fn processes_under(dir: &str, exclude: u32) -> Vec<u32> {
        let prefix = crate::data::path_key(dir) + "\\";
        let mut out = vec![];
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                let pid = e.th32ProcessID;
                if pid != 0 && pid != exclude {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if !h.is_null() {
                        let mut buf = [0u16; 1024];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                            let p = String::from_utf16_lossy(&buf[..len as usize]);
                            if crate::data::path_key(&p).starts_with(&prefix) {
                                out.push(pid);
                            }
                        }
                        CloseHandle(h);
                    }
                }
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }

    fn ft(f: &FILETIME) -> u64 {
        ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
    }

    /// Returns (idle, total) ticks.
    pub fn cpu_times() -> Option<(u64, u64)> {
        unsafe {
            let mut i: FILETIME = std::mem::zeroed();
            let mut k: FILETIME = std::mem::zeroed();
            let mut u: FILETIME = std::mem::zeroed();
            if GetSystemTimes(&mut i, &mut k, &mut u) == 0 {
                return None;
            }
            Some((ft(&i), ft(&k) + ft(&u)))
        }
    }

    /// (used bytes, total bytes)
    pub fn memory() -> (u64, u64) {
        unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut m) == 0 {
                return (0, 1);
            }
            (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
        }
    }

    pub fn cpu_count() -> u32 {
        std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1)
    }

    pub fn utc_offset_secs() -> i64 {
        use windows_sys::Win32::System::Time::*;
        unsafe {
            let mut tz: TIME_ZONE_INFORMATION = std::mem::zeroed();
            let r = GetTimeZoneInformation(&mut tz);
            let mut bias = tz.Bias;
            if r == 2 {
                bias += tz.DaylightBias;
            } else if r == 1 {
                bias += tz.StandardBias;
            }
            -(bias as i64) * 60
        }
    }

    pub fn reveal(path: &str) {
        let p = Path::new(path);
        if p.is_file() {
            let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path)).spawn();
        } else {
            let dir = if p.is_dir() { p } else { p.parent().unwrap_or(p) };
            let _ = std::process::Command::new("explorer").arg(dir).spawn();
        }
    }
}

#[cfg(windows)]
pub use win::{cpu_count, cpu_times, launch, memory, processes_under, reveal, run_script, utc_offset_secs};

#[cfg(not(windows))]
mod stub {
    use super::*;
    pub fn launch(exe: &str, args: &[String], cwd: &Path) -> Result<Spawned, String> {
        let mut child = std::process::Command::new(exe).args(args).current_dir(cwd).spawn().map_err(|e| e.to_string())?;
        let pid = child.id();
        Ok(Spawned { pid, wait: Box::new(move || { let _ = child.wait(); }) })
    }
    pub fn run_script(script: &str, cwd: &Path) -> Result<i32, String> {
        let st = std::process::Command::new("sh").arg("-c").arg(script).current_dir(cwd).status().map_err(|e| e.to_string())?;
        Ok(st.code().unwrap_or(-1))
    }
    pub fn processes_under(_dir: &str, _exclude: u32) -> Vec<u32> {
        vec![]
    }
    pub fn cpu_times() -> Option<(u64, u64)> {
        let s = std::fs::read_to_string("/proc/stat").ok()?;
        let l = s.lines().next()?;
        let v: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
        let total: u64 = v.iter().sum();
        Some((v.get(3).copied().unwrap_or(0), total))
    }
    pub fn memory() -> (u64, u64) {
        let s = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let get = |k: &str| {
            s.lines()
                .find(|l| l.starts_with(k))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0)
                * 1024
        };
        let t = get("MemTotal:").max(1);
        (t - get("MemAvailable:"), t)
    }
    pub fn cpu_count() -> u32 {
        std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1)
    }
    pub fn utc_offset_secs() -> i64 {
        std::env::var("S86_TZ_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    }
    pub fn reveal(path: &str) {
        let _ = std::process::Command::new("xdg-open").arg(Path::new(path).parent().unwrap_or(Path::new("/"))).spawn();
    }
}

#[cfg(not(windows))]
pub use stub::*;

// ---------------------------------------------------------------- dialogs

#[cfg(windows)]
pub fn pick_folder() -> Option<String> {
    rfd::FileDialog::new().set_title("SATURN 86 // SELECT SECTOR ROOT").pick_folder().map(|p| p.to_string_lossy().to_string())
}
#[cfg(windows)]
pub fn pick_exe() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("SATURN 86 // SELECT EXECUTABLE")
        .add_filter("Executable", &["exe", "bat", "cmd", "lnk"])
        .add_filter("All files", &["*"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}
#[cfg(windows)]
pub fn pick_image() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("SATURN 86 // SELECT COVER IMAGE")
        .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "ico"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}
#[cfg(windows)]
pub fn pick_theme_open() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("SATURN 86 // IMPORT COLOR SCHEME")
        .add_filter("SATURN 86 scheme", &["s86theme", "json"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}
#[cfg(windows)]
pub fn pick_theme_save(name: &str) -> Option<String> {
    rfd::FileDialog::new()
        .set_title("SATURN 86 // EXPORT COLOR SCHEME")
        .set_file_name(format!("{name}.s86theme"))
        .add_filter("SATURN 86 scheme", &["s86theme"])
        .save_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[cfg(not(windows))]
pub fn pick_folder() -> Option<String> {
    std::env::var("S86_PICK_FOLDER").ok()
}
#[cfg(not(windows))]
pub fn pick_exe() -> Option<String> {
    std::env::var("S86_PICK_EXE").ok()
}
#[cfg(not(windows))]
pub fn pick_image() -> Option<String> {
    std::env::var("S86_PICK_IMAGE").ok()
}
#[cfg(not(windows))]
pub fn pick_theme_open() -> Option<String> {
    None
}
#[cfg(not(windows))]
pub fn pick_theme_save(name: &str) -> Option<String> {
    Some(format!("/tmp/{name}.s86theme"))
}
