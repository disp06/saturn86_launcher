//! Portable library storage (JSON next to the executable).

use crate::theme::{builtin_presets, Mode, Palette};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ScanMode {
    /// One entry per game folder (best executable is picked).
    #[default]
    BestPerFolder,
    /// Every non-junk executable becomes an entry.
    AllExecutables,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub mode: ScanMode,
    #[serde(default)]
    pub last_scan: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub id: u64,
    pub title: String,
    pub exe: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub pre_launch: String,
    #[serde(default)]
    pub year: Option<u16>,
    #[serde(default)]
    pub year_estimated: bool,
    #[serde(default)]
    pub favorite: bool,
    /// Seconds played through SATURN 86.
    #[serde(default)]
    pub playtime: u64,
    #[serde(default)]
    pub launches: u32,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub added: i64,
    /// Library folder this entry was discovered in (None = manual entry).
    #[serde(default)]
    pub folder: Option<u64>,
    /// Directory watched for game processes during a session.
    #[serde(default)]
    pub track_dir: String,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(skip)]
    pub missing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Fx {
    Off,
    Lite,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CursorStyle {
    #[default]
    Arrow,
    Block,
    Crosshair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortBy {
    #[default]
    Title,
    Year,
    Playtime,
    Recent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub dark: Palette,
    pub light: Palette,
    pub fx: Fx,
    pub sound: bool,
    pub hum: bool,
    pub volume: f32,
    pub boot_sequence: bool,
    pub minimize_on_launch: bool,
    pub restore_after_session: bool,
    pub dither_covers: bool,
    pub ui_scale: f32,
    pub cursor: CursorStyle,
    pub sort: SortBy,
    pub cover_taskbar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let pre = builtin_presets();
        Settings {
            mode: Mode::Dark,
            dark: pre[0].clone(),
            light: pre.iter().find(|p| p.mode == Mode::Light).unwrap().clone(),
            fx: Fx::Full,
            sound: true,
            hum: false,
            volume: 0.6,
            boot_sequence: true,
            minimize_on_launch: true,
            restore_after_session: true,
            dither_covers: true,
            ui_scale: 1.0,
            cursor: CursorStyle::Arrow,
            sort: SortBy::Title,
            cover_taskbar: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub version: u32,
    pub next_id: u64,
    pub folders: Vec<Folder>,
    pub games: Vec<Game>,
    /// Lower-cased executable paths that must never be re-added by scans.
    pub ignored: Vec<String>,
    pub custom_presets: Vec<Palette>,
    pub settings: Settings,
}

impl Default for Library {
    fn default() -> Self {
        Library {
            version: 1,
            next_id: 1,
            folders: vec![],
            games: vec![],
            ignored: vec![],
            custom_presets: vec![],
            settings: Settings::default(),
        }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn path_key(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

impl Library {
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn game(&self, id: u64) -> Option<&Game> {
        self.games.iter().find(|g| g.id == id)
    }
    pub fn game_mut(&mut self, id: u64) -> Option<&mut Game> {
        self.games.iter_mut().find(|g| g.id == id)
    }
    pub fn folder(&self, id: u64) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn is_ignored(&self, exe: &str) -> bool {
        let k = path_key(exe);
        self.ignored.iter().any(|i| *i == k)
    }

    pub fn refresh_missing(&mut self) {
        for g in &mut self.games {
            g.missing = !Path::new(&g.exe).is_file();
        }
    }

    pub fn count_in_folder(&self, fid: u64) -> usize {
        self.games.iter().filter(|g| g.folder == Some(fid)).count()
    }
}

/// Where data lives: `<exe dir>\saturn86_data` (portable) or `%APPDATA%\SATURN86` if not writable.
pub fn data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let portable = exe_dir.join("saturn86_data");
    if std::fs::create_dir_all(&portable).is_ok() {
        let probe = portable.join(".write_test");
        if std::fs::write(&probe, b"ok").is_ok() {
            let _ = std::fs::remove_file(probe);
            return portable;
        }
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(exe_dir);
    let d = base.join("SATURN86");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new() -> Self {
        Store { dir: data_dir() }
    }
    fn file(&self) -> PathBuf {
        self.dir.join("library.json")
    }

    pub fn load(&self) -> (Library, Option<String>) {
        let f = self.file();
        match std::fs::read_to_string(&f) {
            Ok(s) => match serde_json::from_str::<Library>(&s) {
                Ok(mut lib) => {
                    lib.refresh_missing();
                    let max = lib.games.iter().map(|g| g.id).chain(lib.folders.iter().map(|f| f.id)).max().unwrap_or(0);
                    if lib.next_id <= max {
                        lib.next_id = max + 1;
                    }
                    (lib, None)
                }
                Err(e) => {
                    // Keep the broken file for manual recovery.
                    let _ = std::fs::copy(&f, self.dir.join(format!("library.corrupt-{}.json", now())));
                    (Library::default(), Some(format!("DATABASE CORRUPT, BACKUP CREATED: {e}")))
                }
            },
            Err(_) => (Library::default(), None),
        }
    }

    pub fn save(&self, lib: &Library) -> Result<(), String> {
        let json = serde_json::to_string_pretty(lib).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("library.json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.file()).map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn fmt_hms(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

/// Format a unix timestamp as local `YYYY-MM-DD HH:MM` (UTC offset from the OS on Windows).
pub fn fmt_date(ts: i64) -> String {
    let ts = ts + crate::platform::utc_offset_secs();
    let days = ts.div_euclid(86400);
    let sod = ts.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", sod / 3600, (sod / 60) % 60)
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Split a command line into arguments, honoring double quotes.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut inq = false;
    let mut has = false;
    for ch in s.chars() {
        match ch {
            '"' => {
                inq = !inq;
                has = true;
            }
            c if c.is_whitespace() && !inq => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}
