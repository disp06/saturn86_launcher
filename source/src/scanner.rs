//! Recursive executable scanner with junk filtering and main-exe heuristics.

use crate::data::ScanMode;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Found {
    pub exe: String,
    pub title: String,
    pub track_dir: String,
    pub year: Option<u16>,
}

pub struct ScanOutput {
    pub folder_id: u64,
    pub found: Vec<Found>,
    pub error: Option<String>,
    pub files_seen: usize,
}

const JUNK_EXACT: &[&str] = &[
    "unins000", "unins001", "uninstall", "uninst", "setup", "install", "installer", "dxsetup", "dxwebsetup",
    "vcredist_x86", "vcredist_x64", "vc_redist.x86", "vc_redist.x64", "oalinst", "dotnetfx", "ndp", "physx",
    "crashreporter", "crashreportclient", "unitycrashhandler64", "unitycrashhandler32", "crashpad_handler",
    "crashsender", "crashsender1402", "crashsender1403", "errorreporter", "bugreporter", "bugsplat", "bssndrpt",
    "easyanticheat", "easyanticheat_setup", "easyanticheat_eos_setup", "battleye", "beservice", "be_service",
    "start_protected_game", "ue4prereqsetup_x64", "ueprereqsetup_x64", "notification_helper", "cefsharp.browsersubprocess",
    "zfgamebrowser", "awesomium_process", "quicksfv", "touchup", "dowser", "redist", "steamerrorreporter",
    "steamerrorreporter64", "crs-handler", "crs-uploader", "gamelaunchhelper", "activationui", "update", "updater",
    "autoupdater", "patcher", "7z", "7za", "unrar", "winrar", "python", "pythonw", "java", "javaw", "jabswitch",
    "jaccessinspector", "jaccesswalker", "jrunscript", "keytool", "kinit", "klist", "ktab", "rmiregistry", "rmid",
    "unpack200", "pack200", "jjs", "orbd", "servertool", "tnameserv", "policytool", "ssvagent", "javacpl", "jp2launcher",
    "cleanup", "repair", "verify", "regsvr32", "dxdiag", "nvngx_updater", "galaxy", "goggalaxy", "gog galaxy",
];

const JUNK_CONTAINS: &[&str] = &[
    "unins0", "uninstall", "crashreport", "crashhandler", "crash_report", "crashsender", "vcredist", "vc_redist",
    "directx", "dxsetup", "dotnet", "redist", "prereq", "easyanticheat", "battleye", "setup_", "_setup",
    "install", "errorreport", "bugreport", "webhelper", "cefprocess", "subprocess", "crashpad",
];

const SKIP_DIRS: &[&str] = &[
    "_commonredist", "commonredist", "__installer", "_installer", "installer", "installers", "redist", "_redist",
    "redistributables", "redistributable", "directx", "dotnet", "dotnetfx", "vcredist", "vc_redist", "prereqs",
    "prerequisites", "__support", "support", "easyanticheat", "battleye", "physx", "$recycle.bin",
    "system volume information", ".git", "__pycache__", "crashreporter", "_crashpad", "jre", "java", "temp",
    "steamworks shared", "steam controller configs", "shadercache", "downloading", "workshop", "temp_install",
];

pub fn is_junk(stem: &str) -> bool {
    let s = stem.to_lowercase();
    if JUNK_EXACT.contains(&s.as_str()) {
        return true;
    }
    JUNK_CONTAINS.iter().any(|j| s.contains(j))
}

fn skip_dir(name: &str) -> bool {
    let n = name.to_lowercase();
    SKIP_DIRS.contains(&n.as_str())
}

/// Collect executables under `dir` up to `max_depth`, skipping junk folders.
fn collect_exes(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<(PathBuf, usize, u64)>, seen: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut subdirs = vec![];
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let path = e.path();
        if ft.is_dir() {
            if depth < max_depth {
                let name = e.file_name().to_string_lossy().to_string();
                if !skip_dir(&name) {
                    subdirs.push(path);
                }
            }
        } else if ft.is_file() {
            *seen += 1;
            let is_exe = path.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false);
            if is_exe {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if !is_junk(&stem) {
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push((path, depth, size));
                }
            }
        }
    }
    for d in subdirs {
        collect_exes(&d, depth + 1, max_depth, out, seen);
    }
}

fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_string())
        .collect()
}

const PENALTY_WORDS: &[(&str, i64)] = &[
    ("server", -60), ("dedicated", -60), ("editor", -45), ("config", -50), ("settings", -45), ("setup", -50),
    ("tool", -35), ("benchmark", -40), ("helper", -45), ("launcher", -8), ("crash", -80), ("report", -50),
    ("patch", -40), ("register", -40), ("activation", -50), ("console", -15), ("sdk", -40), ("modkit", -35),
    ("debug", -30), ("test", -20), ("x86", -2), ("32", -2), ("compiler", -40), ("unpack", -50), ("convert", -40),
    ("dosbox", 5), ("shipping", 25), ("win64", 6), ("x64", 4), ("game", 6),
];

fn score_exe(game_dir_name: &str, exe: &Path, depth: usize, size: u64) -> i64 {
    let stem = exe.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ns = norm(&stem);
    let nd = norm(game_dir_name);
    let mut score: i64 = 0;
    if !ns.is_empty() && ns == nd {
        score += 60;
    } else if !ns.is_empty() && !nd.is_empty() && (nd.contains(&ns) || ns.contains(&nd)) {
        score += 35;
    }
    let dt = tokens(game_dir_name);
    let st = tokens(&stem);
    let overlap = st.iter().filter(|t| dt.contains(t)).count() as i64;
    score += overlap * 12;
    // Acronyms: "Grand Theft Auto V" -> "gtav", "gta5"
    let acro: String = dt.iter().filter_map(|t| t.chars().next()).collect();
    if acro.len() >= 2 && ns.starts_with(&acro) {
        score += 25;
    }
    score -= depth as i64 * 9;
    let mb = (size as f64 / 1_048_576.0).max(0.01);
    score += (mb.log2() * 4.0).clamp(-20.0, 40.0) as i64;
    let lower = stem.to_lowercase();
    for (w, p) in PENALTY_WORDS {
        if lower.contains(w) {
            score += p;
        }
    }
    let path_l = exe.to_string_lossy().to_lowercase();
    if path_l.contains("\\binaries\\win64\\") || path_l.contains("/binaries/win64/") {
        score += 4;
    }
    score
}

/// Clean a folder or file name into a display title.
pub fn clean_title(raw: &str) -> String {
    let mut s = raw.to_string();
    // Remove bracketed tags like [GOG], (x64), {v1.2}
    for (open, close) in [('[', ']'), ('(', ')'), ('{', '}')] {
        while let (Some(a), Some(b)) = (s.find(open), s.find(close)) {
            if b > a {
                let inner = s[a + 1..b].to_lowercase();
                let keep = inner.chars().all(|c| c.is_ascii_digit()) && inner.len() == 4; // keep "(1998)"
                if keep {
                    break;
                }
                s.replace_range(a..=b, " ");
            } else {
                break;
            }
        }
    }
    let s = s.replace('_', " ");
    let s: String = s
        .split_whitespace()
        .filter(|w| {
            let l = w.to_lowercase();
            !(l.starts_with('v') && l.len() > 1 && l[1..].chars().all(|c| c.is_ascii_digit() || c == '.'))
        })
        .collect::<Vec<_>>()
        .join(" ")
        .replace('.', " ");
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| {
            let l = w.to_lowercase();
            let is_ver = (l.starts_with('v') && l.len() > 1 && l[1..].chars().all(|c| c.is_ascii_digit()))
                || (l.starts_with("build") && l.len() > 5);
            !(is_ver || l == "gog" || l == "repack" || l == "win64" || l == "x64" || l == "shipping" || l == "-win64-shipping")
        })
        .collect();
    let mut t = words.join(" ");
    t = t.replace("-Win64-Shipping", "").replace("-Shipping", "");
    let t = t.trim().trim_matches('-').trim().to_string();
    if t.is_empty() {
        raw.to_string()
    } else {
        // Split CamelCase single-word names: "HalfLife" -> "Half Life"
        if !t.contains(' ') && t.len() > 4 {
            let mut o = String::new();
            let cs: Vec<char> = t.chars().collect();
            for (i, c) in cs.iter().enumerate() {
                if i > 0 && c.is_uppercase() && cs[i - 1].is_lowercase() {
                    o.push(' ');
                }
                o.push(*c);
            }
            return o;
        }
        t
    }
}

/// Estimate release year from the PE header link timestamp (sanity-checked).
pub fn pe_year(exe: &Path) -> Option<u16> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(exe).ok()?;
    let mut mz = [0u8; 64];
    f.read_exact(&mut mz).ok()?;
    if &mz[0..2] != b"MZ" {
        return None;
    }
    let off = u32::from_le_bytes([mz[60], mz[61], mz[62], mz[63]]) as u64;
    f.seek(SeekFrom::Start(off)).ok()?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] != b"PE\0\0" {
        return None;
    }
    let ts = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as i64;
    let (y, _, _) = crate::data::civil_from_days(ts / 86400);
    let (cy, _, _) = crate::data::civil_from_days(crate::data::now() / 86400);
    if (1990..=cy).contains(&y) {
        Some(y as u16)
    } else {
        None
    }
}

fn has_shallow_exe(dir: &Path, max_depth: usize) -> bool {
    let mut v = vec![];
    let mut seen = 0;
    collect_exes(dir, 0, max_depth, &mut v, &mut seen);
    !v.is_empty()
}

/// Determine the list of "game directories" under a library root.
fn game_dirs(root: &Path, level: usize, out: &mut Vec<PathBuf>) {
    // Steam library roots: descend into steamapps/common.
    for sub in [&["steamapps", "common"][..], &["SteamApps", "common"][..], &["common"][..]] {
        let p = sub.iter().fold(root.to_path_buf(), |acc, s| acc.join(s));
        if level == 0 && p.is_dir() {
            game_dirs(&p, level + 1, out);
            return;
        }
    }
    // Root itself has executables -> it is a single game.
    let direct_exe = std::fs::read_dir(root)
        .map(|rd| {
            rd.flatten().any(|e| {
                let p = e.path();
                p.is_file()
                    && p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false)
                    && !is_junk(&p.file_stem().unwrap_or_default().to_string_lossy())
            })
        })
        .unwrap_or(false);
    if direct_exe && level > 0 {
        out.push(root.to_path_buf());
        return;
    }
    if direct_exe && level == 0 {
        // A root that is itself a game folder.
        let subs_with_games = std::fs::read_dir(root)
            .map(|rd| rd.flatten().filter(|e| e.path().is_dir() && has_shallow_exe(&e.path(), 0)).count())
            .unwrap_or(0);
        if subs_with_games < 2 {
            out.push(root.to_path_buf());
            return;
        }
    }
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut subs: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| !skip_dir(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    subs.sort();
    for s in subs {
        // Category folder? (no exe within 1 level but children contain games)
        if level < 3 && !has_shallow_exe(&s, 1) {
            let children_games = std::fs::read_dir(&s)
                .map(|rd| rd.flatten().filter(|e| e.path().is_dir() && has_shallow_exe(&e.path(), 3)).count())
                .unwrap_or(0);
            if children_games >= 2 {
                game_dirs(&s, level + 1, out);
                continue;
            }
        }
        if has_shallow_exe(&s, 5) {
            out.push(s);
        }
    }
}

pub fn scan(folder_id: u64, root: &str, mode: ScanMode, progress: &dyn Fn(String)) -> ScanOutput {
    let rootp = PathBuf::from(root);
    if !rootp.is_dir() {
        return ScanOutput { folder_id, found: vec![], error: Some(format!("SECTOR UNREACHABLE: {root}")), files_seen: 0 };
    }
    let mut found = vec![];
    let mut seen = 0usize;
    match mode {
        ScanMode::AllExecutables => {
            let mut v = vec![];
            collect_exes(&rootp, 0, 8, &mut v, &mut seen);
            for (p, _, _) in v {
                let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let track = p.parent().unwrap_or(&rootp).to_string_lossy().to_string();
                found.push(Found { title: clean_title(&stem), year: pe_year(&p), exe: p.to_string_lossy().to_string(), track_dir: track });
            }
        }
        ScanMode::BestPerFolder => {
            let mut dirs = vec![];
            game_dirs(&rootp, 0, &mut dirs);
            let total = dirs.len();
            for (i, d) in dirs.iter().enumerate() {
                let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| root.to_string());
                progress(format!("PROBING {}/{}: {}", i + 1, total, name.to_uppercase()));
                let mut v = vec![];
                collect_exes(d, 0, 5, &mut v, &mut seen);
                let best = v.iter().max_by_key(|(p, depth, size)| score_exe(&name, p, *depth, *size));
                if let Some((p, _, _)) = best {
                    found.push(Found {
                        title: clean_title(&name),
                        year: pe_year(p),
                        exe: p.to_string_lossy().to_string(),
                        track_dir: d.to_string_lossy().to_string(),
                    });
                }
            }
        }
    }
    ScanOutput { folder_id, found, error: None, files_seen: seen }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(clean_title("Half_Life_2"), "Half Life 2");
        assert_eq!(clean_title("DOOM [GOG] v1.9"), "DOOM");
        assert_eq!(clean_title("HalfLife"), "Half Life");
    }
    #[test]
    fn scan_fixture() {
        if !std::path::Path::new("/tmp/games").exists() { return; }
        for root in ["/tmp/games/SteamLib", "/tmp/games/GOG Games"] {
            let out = scan(1, root, crate::data::ScanMode::BestPerFolder, &|_| {});
            for f in &out.found { println!("{:30} {:?} {}", f.title, f.year, f.exe); }
        }
    }
    #[test]
    fn junk() {
        assert!(is_junk("unins000"));
        assert!(is_junk("UnityCrashHandler64"));
        assert!(is_junk("vc_redist.x64"));
        assert!(!is_junk("Doom"));
    }
}
