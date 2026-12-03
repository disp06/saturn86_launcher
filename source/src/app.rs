//! Application state, logic and frame orchestration.

use crate::data::*;
use crate::fx;
use crate::scanner::{self, ScanOutput};
use crate::session::{self, Active, LaunchSpec, Queue, SessionEvent};
use crate::sound::{Sfx, Sound};
use crate::theme::{self, Colors, Mode, Palette};
use egui::{Context, Key, TextureHandle};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    All,
    Folder(u64),
    Favorites,
    Manual,
}

pub enum ScanMsg {
    Progress(u64, String),
    Done(ScanOutput),
}

pub struct EditState {
    pub id: Option<u64>,
    pub title: String,
    pub year: String,
    pub exe: String,
    pub args: String,
    pub pre: String,
    pub cover: String,
    pub favorite: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Display,
    Effects,
    System,
    Ignore,
}

pub struct SettingsState {
    pub tab: SettingsTab,
    pub preset_name: String,
    pub hex: [String; 5],
    pub hex_focus: Option<usize>,
    pub msg: Option<String>,
}

pub enum Confirm {
    RemoveGame(u64),
    HideGame(u64),
    RemoveFolder(u64),
    ResetStats(u64),
    DeletePreset(String),
}

pub struct FolderEdit {
    pub id: u64,
    pub name: String,
    pub mode: ScanMode,
}

pub enum Modal {
    Edit(EditState),
    Settings(SettingsState),
    Help,
    Confirm { title: String, body: String, action: Confirm },
    Folder(FolderEdit),
}

pub struct Boot {
    pub start: f64,
    pub lines: Vec<(String, String)>,
    pub done_at: Option<f64>,
}

pub struct Telemetry {
    pub cpu: f32,
    pub mem: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub last: Option<(u64, u64)>,
    pub next_at: f64,
    pub hist: VecDeque<f32>,
}

pub struct CoverCache {
    pub key: u64,
    pub tex: Option<TextureHandle>,
}

pub struct App {
    pub store: Store,
    pub lib: Library,
    pub c: Colors,
    pub theme_dirty: bool,
    pub view: View,
    pub selected: Option<u64>,
    pub search: String,
    pub fav_only: bool,
    pub filtered: Vec<u64>,
    pub filter_dirty: bool,
    pub scroll_to_sel: bool,
    pub list_scroll: f32,
    pub list_view_h: f32,
    pub focus_search: bool,
    pub modal: Option<Modal>,
    pub boot: Option<Boot>,
    pub queue: Queue,
    pub active: Vec<Active>,
    pub scan_q: Arc<Mutex<Vec<ScanMsg>>>,
    pub scanning: HashMap<u64, String>,
    pub status: VecDeque<(String, f64, bool)>,
    pub sound: Sound,
    pub tele: Telemetry,
    pub covers: HashMap<u64, CoverCache>,
    pub last_hover: Option<egui::Id>,
    pub hyper: Option<(f64, Option<u64>)>,
    pub stars: Vec<fx::HyperStar>,
    pub dirty: bool,
    pub last_save: Instant,
    pub last_pointer: (egui::Pos2, f64),
    pub icon: Option<TextureHandle>,
    pub blips: Vec<(f32, f32)>,
    pub ctx: Context,
    pub was_minimized: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, store: Store, lib: Library, load_err: Option<String>) -> Self {
        let ctx = cc.egui_ctx.clone();
        crate::install_fonts(&ctx);
        let pal = active_palette(&lib.settings).clone();
        let c = Colors::from_palette(&pal);
        theme::apply(&ctx, &c);
        ctx.set_zoom_factor(lib.settings.ui_scale);
        let mut sound = Sound::new(lib.settings.volume);
        sound.set_hum(lib.settings.sound && lib.settings.hum);
        let icon = image::load_from_memory(include_bytes!("../assets/icon64.png")).ok().map(|img| {
            let img = img.to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            ctx.load_texture("s86-icon", ci, egui::TextureOptions::NEAREST)
        });
        let boot = if lib.settings.boot_sequence { Some(Boot { start: -1.0, lines: vec![], done_at: None }) } else { None };
        let mut app = App {
            store,
            c,
            theme_dirty: false,
            view: View::All,
            selected: None,
            search: String::new(),
            fav_only: false,
            filtered: vec![],
            filter_dirty: true,
            scroll_to_sel: true,
            list_scroll: 0.0,
            list_view_h: 400.0,
            focus_search: false,
            modal: None,
            boot,
            queue: Arc::new(Mutex::new(vec![])),
            active: vec![],
            scan_q: Arc::new(Mutex::new(vec![])),
            scanning: HashMap::new(),
            status: VecDeque::new(),
            sound,
            tele: Telemetry { cpu: 0.0, mem: 0.0, mem_used: 0, mem_total: 1, last: None, next_at: 0.0, hist: VecDeque::new() },
            covers: HashMap::new(),
            last_hover: None,
            hyper: None,
            stars: fx::make_stars(160),
            dirty: false,
            last_save: Instant::now(),
            last_pointer: (egui::Pos2::ZERO, 0.0),
            icon,
            blips: (0..9).map(|_| (fastrand::f32() * std::f32::consts::TAU, 0.2 + fastrand::f32() * 0.75)).collect(),
            ctx,
            was_minimized: false,
            lib,
        };
        if let Some(e) = load_err {
            app.log_err(e);
        }
        let missing = app.lib.games.iter().filter(|g| g.missing).count();
        if missing > 0 {
            app.log_err(format!("{missing} TARGET(S) REPORT SIGNAL LOST (EXECUTABLE NOT FOUND)"));
        }
        app.selected = app.lib.games.first().map(|g| g.id);
        // developer hooks for automated screenshots
        match std::env::var("S86_DEBUG_MODAL").as_deref() {
            Ok("settings") => app.open_settings(),
            Ok("help") => app.modal = Some(Modal::Help),
            Ok("edit") => {
                if let Some(id) = app.selected {
                    app.open_edit(id)
                }
            }
            Ok("hyper") => app.hyperspace(),
            _ => {}
        }
        if std::env::var("S86_DEBUG_SCAN").is_ok() {
            let ids: Vec<u64> = app.lib.folders.iter().map(|f| f.id).collect();
            for id in ids {
                app.start_scan(id);
            }
        }
        if let Ok(v) = std::env::var("S86_DEBUG_LAUNCH") {
            if let Some(id) = v.parse::<usize>().ok().and_then(|i| app.lib.games.get(i)).map(|g| g.id) {
                app.launch(id);
            }
        }
        if let Ok(v) = std::env::var("S86_DEBUG_SELECT") {
            if let Ok(i) = v.parse::<usize>() {
                app.selected = app.lib.games.get(i).map(|g| g.id);
            }
        }
        app
    }

    // ------------------------------------------------------------ helpers

    pub fn log(&mut self, msg: impl Into<String>) {
        let t = self.ctx.input(|i| i.time);
        self.status.push_back((msg.into(), t, false));
        while self.status.len() > 40 {
            self.status.pop_front();
        }
    }
    pub fn log_err(&mut self, msg: impl Into<String>) {
        let t = self.ctx.input(|i| i.time);
        self.status.push_back((msg.into(), t, true));
        self.sfx(Sfx::Error);
    }

    pub fn sfx(&self, s: Sfx) {
        if self.lib.settings.sound {
            self.sound.play(s);
        }
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.filter_dirty = true;
    }

    pub fn save_now(&mut self) {
        if let Err(e) = self.store.save(&self.lib) {
            let msg = format!("WRITE FAILURE: {e}");
            self.log_err(msg);
        }
        self.dirty = false;
        self.last_save = Instant::now();
    }

    pub fn set_theme_dirty(&mut self) {
        self.theme_dirty = true;
        self.dirty = true;
    }

    pub fn palette_mut(&mut self) -> &mut Palette {
        match self.lib.settings.mode {
            Mode::Dark => &mut self.lib.settings.dark,
            Mode::Light => &mut self.lib.settings.light,
        }
    }

    pub fn is_active(&self, id: u64) -> Option<&Active> {
        self.active.iter().find(|a| a.game == id)
    }

    pub fn view_title(&self) -> String {
        match self.view {
            View::All => "ALL SECTORS".into(),
            View::Favorites => "PRIORITY TARGETS".into(),
            View::Manual => "MANUAL ENTRIES".into(),
            View::Folder(id) => self.lib.folder(id).map(|f| f.name.to_uppercase()).unwrap_or_else(|| "UNKNOWN SECTOR".into()),
        }
    }

    pub fn views(&self) -> Vec<View> {
        let mut v = vec![View::All];
        v.extend(self.lib.folders.iter().map(|f| View::Folder(f.id)));
        if self.lib.games.iter().any(|g| g.folder.is_none()) {
            v.push(View::Manual);
        }
        v.push(View::Favorites);
        v
    }

    pub fn set_view(&mut self, v: View) {
        if self.view != v {
            self.view = v;
            self.filter_dirty = true;
            self.scroll_to_sel = true;
        }
    }

    pub fn rebuild_filter(&mut self) {
        let terms: Vec<String> = self.search.to_lowercase().split_whitespace().map(|s| s.to_string()).collect();
        let mut v: Vec<&Game> = self
            .lib
            .games
            .iter()
            .filter(|g| match self.view {
                View::All => true,
                View::Favorites => g.favorite,
                View::Manual => g.folder.is_none(),
                View::Folder(f) => g.folder == Some(f),
            })
            .filter(|g| !self.fav_only || g.favorite)
            .filter(|g| {
                if terms.is_empty() {
                    return true;
                }
                let hay = format!("{} {}", g.title.to_lowercase(), g.year.map(|y| y.to_string()).unwrap_or_default());
                terms.iter().all(|t| hay.contains(t.as_str()))
            })
            .collect();
        match self.lib.settings.sort {
            SortBy::Title => v.sort_by_key(|g| g.title.to_lowercase()),
            SortBy::Year => v.sort_by(|a, b| a.year.unwrap_or(9999).cmp(&b.year.unwrap_or(9999)).then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))),
            SortBy::Playtime => v.sort_by(|a, b| b.playtime.cmp(&a.playtime).then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))),
            SortBy::Recent => v.sort_by(|a, b| b.last_played.unwrap_or(0).cmp(&a.last_played.unwrap_or(0)).then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))),
        }
        self.filtered = v.iter().map(|g| g.id).collect();
        if self.selected.map(|s| !self.filtered.contains(&s)).unwrap_or(true) {
            self.selected = self.filtered.first().copied();
            self.scroll_to_sel = true;
        }
        self.filter_dirty = false;
    }

    pub fn move_sel(&mut self, delta: i32) {
        if self.filtered.is_empty() {
            return;
        }
        let idx = self.selected.and_then(|s| self.filtered.iter().position(|x| *x == s)).unwrap_or(0) as i32;
        let n = self.filtered.len() as i32;
        let ni = (idx + delta).clamp(0, n - 1);
        if ni != idx || self.selected.is_none() {
            self.selected = Some(self.filtered[ni as usize]);
            self.scroll_to_sel = true;
            self.sfx(Sfx::Hover);
        }
    }

    pub fn select(&mut self, id: u64) {
        if self.selected != Some(id) {
            self.selected = Some(id);
            self.sfx(Sfx::Click);
        }
    }

    // ------------------------------------------------------------ actions

    pub fn toggle_fav(&mut self, id: u64) {
        if let Some(g) = self.lib.game_mut(id) {
            g.favorite = !g.favorite;
            let (t, f) = (g.title.clone(), g.favorite);
            self.touch();
            self.sfx(Sfx::Confirm);
            self.log(if f { format!("{} FLAGGED AS PRIORITY TARGET", t.to_uppercase()) } else { format!("{} PRIORITY FLAG CLEARED", t.to_uppercase()) });
        }
    }

    pub fn launch(&mut self, id: u64) {
        let Some(g) = self.lib.game(id).cloned() else { return };
        if self.is_active(id).is_some() {
            self.log_err(format!("{} IS ALREADY IN FLIGHT", g.title.to_uppercase()));
            return;
        }
        if !std::path::Path::new(&g.exe).exists() {
            self.log_err(format!("SIGNAL LOST: {}", g.exe));
            return;
        }
        self.sfx(Sfx::Launch);
        self.log(format!("EXECUTING {} ...", g.title.to_uppercase()));
        let ctx = self.ctx.clone();
        let restore = self.lib.settings.restore_after_session && self.lib.settings.minimize_on_launch;
        let spec = LaunchSpec { game: id, exe: g.exe.clone(), args: split_args(&g.args), pre_launch: g.pre_launch.clone(), track_dir: g.track_dir.clone() };
        session::launch(spec, self.queue.clone(), move |ended| {
            if ended && restore {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint();
        });
        self.active.push(Active { game: id, started: Instant::now() });
        if self.lib.settings.minimize_on_launch {
            // give the launch sound a moment
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(450));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            });
        }
    }

    pub fn process_sessions(&mut self) {
        let events: Vec<SessionEvent> = std::mem::take(&mut *self.queue.lock().unwrap());
        for e in events {
            match e {
                SessionEvent::Started { game, pid } => {
                    if let Some(g) = self.lib.game_mut(game) {
                        g.launches += 1;
                        g.last_played = Some(now());
                        let t = g.title.to_uppercase();
                        self.touch();
                        self.log(format!("{t} IN FLIGHT (PID {pid})"));
                    }
                }
                SessionEvent::Ended { game, secs } => {
                    self.active.retain(|a| a.game != game);
                    if let Some(g) = self.lib.game_mut(game) {
                        g.playtime += secs;
                        g.last_played = Some(now());
                        let t = g.title.to_uppercase();
                        self.touch();
                        self.save_now();
                        self.log(format!("{t} LANDED. SESSION {} LOGGED", fmt_hms(secs)));
                        self.sfx(Sfx::Confirm);
                    }
                }
                SessionEvent::Failed { game, error } => {
                    self.active.retain(|a| a.game != game);
                    self.log_err(format!("LAUNCH FAILURE: {error}"));
                }
                SessionEvent::Log(m) => self.log(m),
            }
        }
    }

    pub fn start_scan(&mut self, fid: u64) {
        let Some(f) = self.lib.folder(fid).cloned() else { return };
        if self.scanning.contains_key(&fid) {
            return;
        }
        self.scanning.insert(fid, "INITIALIZING".into());
        self.log(format!("SCANNING SECTOR {} ...", f.name.to_uppercase()));
        let q = self.scan_q.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let q2 = q.clone();
            let ctx2 = ctx.clone();
            let out = scanner::scan(fid, &f.path, f.mode, &move |m| {
                q2.lock().unwrap().push(ScanMsg::Progress(fid, m));
                ctx2.request_repaint();
            });
            q.lock().unwrap().push(ScanMsg::Done(out));
            ctx.request_repaint();
        });
    }

    pub fn process_scans(&mut self) {
        let msgs: Vec<ScanMsg> = std::mem::take(&mut *self.scan_q.lock().unwrap());
        for m in msgs {
            match m {
                ScanMsg::Progress(fid, s) => {
                    self.scanning.insert(fid, s);
                }
                ScanMsg::Done(out) => {
                    self.scanning.remove(&out.folder_id);
                    if let Some(e) = out.error {
                        self.log_err(e);
                        continue;
                    }
                    let fid = out.folder_id;
                    let existing: HashSet<String> = self.lib.games.iter().map(|g| path_key(&g.exe)).collect();
                    let mut added = 0;
                    let mut found_keys = HashSet::new();
                    for f in out.found {
                        let k = path_key(&f.exe);
                        found_keys.insert(k.clone());
                        if existing.contains(&k) || self.lib.is_ignored(&f.exe) {
                            continue;
                        }
                        let id = self.lib.alloc_id();
                        self.lib.games.push(Game {
                            id,
                            title: f.title,
                            exe: f.exe,
                            args: String::new(),
                            pre_launch: String::new(),
                            year: f.year,
                            year_estimated: f.year.is_some(),
                            favorite: false,
                            playtime: 0,
                            launches: 0,
                            last_played: None,
                            added: now(),
                            folder: Some(fid),
                            track_dir: f.track_dir,
                            cover: None,
                            missing: false,
                        });
                        added += 1;
                    }
                    for g in self.lib.games.iter_mut().filter(|g| g.folder == Some(fid)) {
                        g.missing = !std::path::Path::new(&g.exe).is_file();
                    }
                    let lost = self.lib.games.iter().filter(|g| g.folder == Some(fid) && g.missing).count();
                    if let Some(f) = self.lib.folders.iter_mut().find(|f| f.id == fid) {
                        f.last_scan = Some(now());
                    }
                    let name = self.lib.folder(fid).map(|f| f.name.to_uppercase()).unwrap_or_default();
                    let total = self.lib.count_in_folder(fid);
                    self.touch();
                    self.save_now();
                    let mut msg = format!("SCAN COMPLETE // {name}: {added} NEW, {total} TOTAL ({} FILES PROBED)", out.files_seen);
                    if lost > 0 {
                        msg += &format!(", {lost} SIGNAL LOST");
                    }
                    self.log(msg);
                    self.sfx(Sfx::Confirm);
                }
            }
        }
    }

    pub fn add_folder_dialog(&mut self) {
        if let Some(path) = crate::platform::pick_folder() {
            let k = path_key(&path);
            if self.lib.folders.iter().any(|f| path_key(&f.path) == k) {
                self.log_err("SECTOR ALREADY REGISTERED");
                return;
            }
            let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
            let id = self.lib.alloc_id();
            self.lib.folders.push(Folder { id, name, path, mode: ScanMode::BestPerFolder, last_scan: None });
            self.touch();
            self.save_now();
            self.set_view(View::Folder(id));
            self.start_scan(id);
        }
    }

    pub fn add_game_dialog(&mut self) {
        if let Some(exe) = crate::platform::pick_exe() {
            let p = std::path::Path::new(&exe);
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let parent_name = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let title = if parent_name.is_empty() { scanner::clean_title(&stem) } else { scanner::clean_title(&parent_name) };
            let year = scanner::pe_year(p).map(|y| y.to_string()).unwrap_or_default();
            self.modal = Some(Modal::Edit(EditState { id: None, title, year, exe, args: String::new(), pre: String::new(), cover: String::new(), favorite: false, error: None }));
        }
    }

    pub fn open_edit(&mut self, id: u64) {
        if let Some(g) = self.lib.game(id) {
            self.modal = Some(Modal::Edit(EditState {
                id: Some(id),
                title: g.title.clone(),
                year: g.year.map(|y| y.to_string()).unwrap_or_default(),
                exe: g.exe.clone(),
                args: g.args.clone(),
                pre: g.pre_launch.clone(),
                cover: g.cover.clone().unwrap_or_default(),
                favorite: g.favorite,
                error: None,
            }));
        }
    }

    pub fn open_settings(&mut self) {
        let pal = active_palette(&self.lib.settings).clone();
        self.modal = Some(Modal::Settings(SettingsState { tab: SettingsTab::Display, preset_name: pal.name.clone(), hex: hexes(&pal), hex_focus: None, msg: None }));
    }

    pub fn ask(&mut self, title: &str, body: String, action: Confirm) {
        self.sfx(Sfx::Error);
        self.modal = Some(Modal::Confirm { title: title.into(), body, action });
    }

    pub fn do_confirm(&mut self, a: Confirm) {
        match a {
            Confirm::RemoveGame(id) => {
                let t = self.lib.game(id).map(|g| g.title.to_uppercase()).unwrap_or_default();
                self.lib.games.retain(|g| g.id != id);
                self.covers.remove(&id);
                self.log(format!("{t} REMOVED FROM MANIFEST (FILES UNTOUCHED)"));
            }
            Confirm::HideGame(id) => {
                if let Some(g) = self.lib.game(id).cloned() {
                    self.lib.ignored.push(path_key(&g.exe));
                    self.lib.games.retain(|x| x.id != id);
                    self.log(format!("{} ADDED TO IGNORE LIST", g.title.to_uppercase()));
                }
            }
            Confirm::RemoveFolder(fid) => {
                let n = self.lib.folder(fid).map(|f| f.name.to_uppercase()).unwrap_or_default();
                self.lib.folders.retain(|f| f.id != fid);
                self.lib.games.retain(|g| g.folder != Some(fid));
                if self.view == View::Folder(fid) {
                    self.view = View::All;
                }
                self.log(format!("SECTOR {n} DISCONNECTED"));
            }
            Confirm::ResetStats(id) => {
                if let Some(g) = self.lib.game_mut(id) {
                    g.playtime = 0;
                    g.launches = 0;
                    g.last_played = None;
                }
                self.log("FLIGHT RECORDER CLEARED");
            }
            Confirm::DeletePreset(name) => {
                self.lib.custom_presets.retain(|p| p.name != name);
                self.log(format!("SCHEME {name} PURGED"));
            }
        }
        self.sfx(Sfx::Confirm);
        self.touch();
        self.save_now();
    }

    pub fn hyperspace(&mut self) {
        if self.lib.games.is_empty() {
            self.log_err("NO TARGETS IN RANGE");
            return;
        }
        let pool: Vec<u64> = self.lib.games.iter().filter(|g| !g.missing && (g.launches == 0 || g.favorite)).map(|g| g.id).collect();
        let pool = if pool.is_empty() { self.lib.games.iter().map(|g| g.id).collect() } else { pool };
        let pick = pool[fastrand::usize(..pool.len())];
        let t = self.ctx.input(|i| i.time);
        self.stars = fx::make_stars(160);
        self.hyper = Some((t, Some(pick)));
        self.sfx(Sfx::Hyper);
    }

    // ------------------------------------------------------------ input

    fn handle_keys(&mut self, ctx: &Context) {
        if self.modal.is_some() || self.boot.is_some() || self.hyper.is_some() {
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let (f1, f2, f5) = ctx.input(|i| (i.key_pressed(Key::F1), i.key_pressed(Key::F2), i.key_pressed(Key::F5)));
        if f1 {
            self.modal = Some(Modal::Help);
            self.sfx(Sfx::Click);
            return;
        }
        if f2 {
            self.open_settings();
            self.sfx(Sfx::Click);
            return;
        }
        if f5 {
            let ids: Vec<u64> = self.lib.folders.iter().map(|f| f.id).collect();
            for id in ids {
                self.start_scan(id);
            }
        }
        let ctrl_f = ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F));
        if ctrl_f {
            self.focus_search = true;
            return;
        }
        if typing {
            // inside search field
            let (down, enter, esc) = ctx.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if esc {
                self.search.clear();
                self.filter_dirty = true;
                ctx.memory_mut(|m| m.request_focus(egui::Id::NULL));
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("s86-search")));
            }
            if down || enter {
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("s86-search")));
                if enter {
                    if let Some(id) = self.selected {
                        self.launch(id);
                    }
                }
            }
            return;
        }
        let keys = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::PageUp),
                i.key_pressed(Key::PageDown),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::F) && !i.modifiers.command,
                i.key_pressed(Key::Slash),
                i.key_pressed(Key::E),
                i.key_pressed(Key::Delete),
                i.modifiers.shift,
                i.key_pressed(Key::H),
                i.key_pressed(Key::O),
                i.key_pressed(Key::Insert),
                i.key_pressed(Key::Escape),
            )
        });
        let (up, down, pgup, pgdn, home, end, left, right, enter, f, slash, e, del, shift, h, o, ins, esc) = keys;
        let page = ((self.list_view_h / 26.0) as i32 - 1).max(1);
        if up {
            self.move_sel(-1);
        }
        if down {
            self.move_sel(1);
        }
        if pgup {
            self.move_sel(-page);
        }
        if pgdn {
            self.move_sel(page);
        }
        if home {
            self.move_sel(-1_000_000);
        }
        if end {
            self.move_sel(1_000_000);
        }
        if left || right {
            let vs = self.views();
            let i = vs.iter().position(|v| *v == self.view).unwrap_or(0) as i32;
            let n = vs.len() as i32;
            let ni = (i + if right { 1 } else { -1 }).rem_euclid(n);
            self.set_view(vs[ni as usize]);
            self.sfx(Sfx::Click);
        }
        if enter {
            if let Some(id) = self.selected {
                self.launch(id);
            }
        }
        if f {
            if let Some(id) = self.selected {
                self.toggle_fav(id);
            }
        }
        if slash {
            self.focus_search = true;
        }
        if e {
            if let Some(id) = self.selected {
                self.open_edit(id);
            }
        }
        if o {
            if let Some(g) = self.selected.and_then(|id| self.lib.game(id)) {
                crate::platform::reveal(&g.exe.clone());
            }
        }
        if del {
            if let Some(g) = self.selected.and_then(|id| self.lib.game(id)).cloned() {
                if shift {
                    self.ask("HIDE TARGET", format!("Hide \"{}\" and ignore its executable on future scans?", g.title), Confirm::HideGame(g.id));
                } else {
                    self.ask("REMOVE TARGET", format!("Remove \"{}\" from the manifest?\nFiles on disk are NOT deleted.", g.title), Confirm::RemoveGame(g.id));
                }
            }
        }
        if h {
            self.hyperspace();
        }
        if ins {
            self.add_game_dialog();
        }
        if esc && (!self.search.is_empty() || self.fav_only) {
            self.search.clear();
            self.fav_only = false;
            self.filter_dirty = true;
        }
    }

    fn update_telemetry(&mut self, t: f64) {
        if t < self.tele.next_at {
            return;
        }
        self.tele.next_at = t + 1.0;
        if let Some((idle, total)) = crate::platform::cpu_times() {
            if let Some((li, lt)) = self.tele.last {
                let dt = total.saturating_sub(lt).max(1);
                let di = idle.saturating_sub(li);
                self.tele.cpu = (1.0 - di as f32 / dt as f32).clamp(0.0, 1.0);
            }
            self.tele.last = Some((idle, total));
        }
        let (u, tot) = crate::platform::memory();
        self.tele.mem_used = u;
        self.tele.mem_total = tot.max(1);
        self.tele.mem = u as f32 / tot.max(1) as f32;
        self.tele.hist.push_back(self.tele.cpu);
        while self.tele.hist.len() > 60 {
            self.tele.hist.pop_front();
        }
    }

    pub fn boot_lines(&self, screen: egui::Rect) -> Vec<(String, String)> {
        let (_, mem) = crate::platform::memory();
        let kb = mem / 1024;
        vec![
            ("SATURN 86 SYSTEM BIOS V8.6.0   (C) 2086 SATURN DYNAMICS".into(), String::new()),
            ("".into(), String::new()),
            (format!("CPU: {}-CORE PROCESSING ARRAY ", crate::platform::cpu_count()), "ONLINE".into()),
            ("MEMORY CHECK ".into(), format!("{kb}K OK")),
            (format!("PHOSPHOR MATRIX {}x{} ", screen.width() as i32, screen.height() as i32), "OK".into()),
            ("MOUNTING SECTOR INDEX ".into(), format!("{} SECTORS", self.lib.folders.len())),
            ("INDEXING TARGET MANIFEST ".into(), format!("{} TARGETS", self.lib.games.len())),
            ("LOADING TELEMETRY MODULES ".into(), "OK".into()),
            ("ESTABLISHING UPLINK TO SATURN 86 ".into(), "CONNECTED".into()),
            (">> HANDSHAKE 0x5A7C-86 ".into(), "ACK".into()),
            ("".into(), String::new()),
            (">> UPLINK ESTABLISHED. WELCOME, OPERATOR.".into(), String::new()),
        ]
    }
}

pub fn active_palette(s: &Settings) -> &Palette {
    match s.mode {
        Mode::Dark => &s.dark,
        Mode::Light => &s.light,
    }
}

pub fn hexes(p: &Palette) -> [String; 5] {
    [p.primary.to_string(), p.secondary.to_string(), p.background.to_string(), p.border.to_string(), p.text.to_string()]
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time);
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));

        // hum follows window visibility
        if minimized != self.was_minimized {
            self.was_minimized = minimized;
            self.sound.set_hum(!minimized && self.lib.settings.sound && self.lib.settings.hum);
        }

        self.process_sessions();
        self.process_scans();
        if self.theme_dirty {
            self.c = Colors::from_palette(active_palette(&self.lib.settings));
            theme::apply(ctx, &self.c);
            self.covers.clear();
            self.theme_dirty = false;
        }
        if (ctx.zoom_factor() - self.lib.settings.ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(self.lib.settings.ui_scale);
        }
        if self.filter_dirty {
            self.rebuild_filter();
        }
        if !minimized {
            self.update_telemetry(t);
        }

        // pointer idle tracking (for cursor idle animation)
        if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
            if (p - self.last_pointer.0).length() > 0.5 {
                self.last_pointer = (p, t);
            }
        }

        if self.boot.is_some() {
            self.draw_boot(ctx, t);
        } else {
            self.handle_keys(ctx);
            self.draw_main(ctx, t);
            self.draw_modal(ctx);
        }

        // overlays
        let screen = ctx.screen_rect();
        let fxp = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("s86-fx")));
        if let Some((start, pick)) = self.hyper {
            let k = ((t - start) / 1.3) as f32;
            if k >= 1.0 {
                self.hyper = None;
                if let Some(id) = pick {
                    if self.lib.game(id).is_some() {
                        self.set_view(View::All);
                        self.search.clear();
                        self.fav_only = false;
                        self.rebuild_filter();
                        self.selected = Some(id);
                        self.scroll_to_sel = true;
                        let title = self.lib.game(id).map(|g| g.title.to_uppercase()).unwrap_or_default();
                        self.log(format!("HYPERSPACE EXIT // TARGET ACQUIRED: {title}"));
                        self.sfx(Sfx::Confirm);
                    }
                }
            } else {
                fx::hyperspace(&fxp, screen, &self.c, k, &self.stars, self.lib.settings.fx != Fx::Off);
            }
        }
        match self.lib.settings.fx {
            Fx::Full => fx::crt_overlay(&fxp, screen, &self.c, t, true),
            Fx::Lite => fx::crt_overlay(&fxp, screen, &self.c, t, false),
            Fx::Off => {}
        }

        // custom cursor (OS cursor hidden while over the window)
        let want = ctx.output(|o| o.cursor_icon);
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            let cp = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("s86-cursor")));
            fx::cursor(&cp, pos, self.lib.settings.cursor, want, &self.c, t, t - self.last_pointer.1);
        }

        // hover tick when the pointer enters a new interactive element
        let h = crate::widgets::take_hover();
        if h != self.last_hover {
            if h.is_some() {
                self.sfx(Sfx::Hover);
            }
            self.last_hover = h;
        }

        // persistence
        if self.dirty && self.last_save.elapsed() > Duration::from_secs(2) {
            self.save_now();
        }

        // repaint scheduling: near-zero work while minimized or while a game runs in the background
        if !minimized {
            let animating = self.boot.is_some() || self.hyper.is_some();
            let gaming_bg = !self.active.is_empty() && !focused;
            let dt = if animating {
                0.016
            } else if gaming_bg {
                1.0
            } else if !self.scanning.is_empty() {
                0.1
            } else {
                match (self.lib.settings.fx, focused) {
                    (Fx::Full, true) => 1.0 / 30.0,
                    (Fx::Full, false) => 0.5,
                    (Fx::Lite, _) => 0.25,
                    (Fx::Off, _) => 0.5,
                }
            };
            ctx.request_repaint_after(Duration::from_secs_f32(dt));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.process_sessions();
        // Log partial time for sessions still running when the launcher closes.
        let act = std::mem::take(&mut self.active);
        for a in act {
            if let Some(g) = self.lib.game_mut(a.game) {
                g.playtime += a.started.elapsed().as_secs();
            }
        }
        self.save_now();
    }
}
