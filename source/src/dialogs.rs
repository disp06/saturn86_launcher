//! Modal dialogs: edit target, settings/theme customizer, help, confirm, sector config.

use crate::app::*;
use crate::data::*;
use crate::scanner;
use crate::sound::Sfx;
use crate::theme::{alpha, builtin_presets, Hex, Mode, Palette};
use crate::widgets::*;
use egui::{pos2, vec2, Align2, Context, RichText, Sense, Stroke, Ui};

enum Act {
    None,
    Close,
    SaveEdit,
    Confirm,
    SaveFolder,
}

impl App {
    pub fn draw_modal(&mut self, ctx: &Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let c = self.c;
        let (title, width): (&str, f32) = match &modal {
            Modal::Edit(e) => (if e.id.is_some() { "EDIT TARGET DATA" } else { "REGISTER NEW TARGET" }, 760.0),
            Modal::Settings(_) => ("SYSTEM CONFIGURATION", 900.0),
            Modal::Help => ("OPERATOR MANUAL", 760.0),
            Modal::Confirm { title, .. } => (title.as_str(), 560.0),
            Modal::Folder(_) => ("SECTOR CONFIGURATION", 640.0),
        };
        let title = title.to_string();
        let frame = egui::Frame::new().fill(c.panel).stroke(Stroke::new(2.0, c.primary)).inner_margin(egui::Margin { left: 18, right: 18, top: 26, bottom: 18 });
        let mut act = Act::None;
        let resp = egui::Modal::new(egui::Id::new("s86-modal")).frame(frame).backdrop_color(alpha(c.bg, 0.78)).show(ctx, |ui| {
            ui.set_width(width.min(ctx.screen_rect().width() - 80.0));
            // title tab
            let r = ui.max_rect();
            let p = ui.painter();
            let g = p.layout_no_wrap(title.clone(), font(F), c.bg);
            let tab = egui::Rect::from_min_size(pos2(r.left() - 4.0, r.top() - 36.0), vec2(g.size().x + 16.0, 20.0));
            p.rect_filled(tab, 0.0, c.primary);
            p.galley(pos2(tab.left() + 8.0, tab.center().y - g.size().y / 2.0), g, c.bg);
            match &mut modal {
                Modal::Edit(e) => act = self.edit_ui(ui, e),
                Modal::Settings(s) => act = self.settings_ui(ui, s),
                Modal::Help => act = help_ui(ui, &c),
                Modal::Confirm { body, .. } => {
                    ui.add_space(4.0);
                    for l in body.lines() {
                        label(ui, l, c.text);
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if button(ui, "CONFIRM", Btn::Danger, &c).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            act = Act::Confirm;
                        }
                        if button(ui, "ABORT", Btn::Normal, &c).clicked() {
                            act = Act::Close;
                        }
                        label(ui, "  [ENTER] CONFIRM  [ESC] ABORT", c.dim);
                    });
                }
                Modal::Folder(f) => act = self.folder_ui(ui, f),
            }
        });
        if resp.should_close() && matches!(act, Act::None) {
            act = Act::Close;
        }
        match act {
            Act::None => {
                if self.modal.is_none() {
                    self.modal = Some(modal);
                }
            }
            Act::Close => {
                self.sfx(Sfx::Click);
            }
            Act::Confirm => {
                if let Modal::Confirm { action, .. } = modal {
                    self.do_confirm(action);
                }
            }
            Act::SaveEdit => {
                if let Modal::Edit(e) = modal {
                    if let Some(err) = self.apply_edit(&e) {
                        let mut e = e;
                        e.error = Some(err);
                        self.sfx(Sfx::Error);
                        self.modal = Some(Modal::Edit(e));
                    }
                }
            }
            Act::SaveFolder => {
                if let Modal::Folder(f) = modal {
                    let mut rescan = false;
                    if let Some(fo) = self.lib.folders.iter_mut().find(|x| x.id == f.id) {
                        if !f.name.trim().is_empty() {
                            fo.name = f.name.trim().to_string();
                        }
                        rescan = fo.mode != f.mode;
                        fo.mode = f.mode;
                    }
                    self.touch();
                    self.save_now();
                    self.sfx(Sfx::Confirm);
                    if rescan {
                        self.start_scan(f.id);
                    }
                }
            }
        }
    }

    fn apply_edit(&mut self, e: &EditState) -> Option<String> {
        let title = e.title.trim().to_string();
        if title.is_empty() {
            return Some("DESIGNATION (TITLE) REQUIRED".into());
        }
        if e.exe.trim().is_empty() {
            return Some("EXECUTABLE PATH REQUIRED".into());
        }
        let year = if e.year.trim().is_empty() {
            None
        } else {
            match e.year.trim().parse::<u16>() {
                Ok(y) if (1950..=2100).contains(&y) => Some(y),
                _ => return Some("YEAR MUST BE 1950-2100 OR EMPTY".into()),
            }
        };
        let cover = if e.cover.trim().is_empty() { None } else { Some(e.cover.trim().to_string()) };
        match e.id {
            Some(id) => {
                let old_year = self.lib.game(id).and_then(|g| g.year);
                if let Some(g) = self.lib.game_mut(id) {
                    g.title = title.clone();
                    if year != old_year {
                        g.year_estimated = false;
                    }
                    g.year = year;
                    if path_key(&g.exe) != path_key(e.exe.trim()) {
                        g.exe = e.exe.trim().to_string();
                        g.track_dir = std::path::Path::new(&g.exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                    }
                    g.args = e.args.trim().to_string();
                    g.pre_launch = e.pre.trim().to_string();
                    g.cover = cover;
                    g.favorite = e.favorite;
                    g.missing = !std::path::Path::new(&g.exe).is_file();
                }
                self.covers.remove(&id);
                self.log(format!("TARGET DATA UPDATED: {}", title.to_uppercase()));
            }
            None => {
                if self.lib.games.iter().any(|g| path_key(&g.exe) == path_key(e.exe.trim())) {
                    return Some("THIS EXECUTABLE IS ALREADY IN THE MANIFEST".into());
                }
                let exe = e.exe.trim().to_string();
                let id = self.lib.alloc_id();
                let track = std::path::Path::new(&exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                // un-ignore if it was hidden before
                let k = path_key(&exe);
                self.lib.ignored.retain(|i| *i != k);
                self.lib.games.push(Game {
                    id,
                    title: title.clone(),
                    missing: !std::path::Path::new(&exe).is_file(),
                    exe,
                    args: e.args.trim().to_string(),
                    pre_launch: e.pre.trim().to_string(),
                    year,
                    year_estimated: false,
                    favorite: e.favorite,
                    playtime: 0,
                    launches: 0,
                    last_played: None,
                    added: now(),
                    folder: None,
                    track_dir: track,
                    cover,
                });
                self.selected = Some(id);
                self.scroll_to_sel = true;
                self.log(format!("NEW TARGET REGISTERED: {}", title.to_uppercase()));
            }
        }
        self.sfx(Sfx::Confirm);
        self.touch();
        self.save_now();
        None
    }

    fn edit_ui(&mut self, ui: &mut Ui, e: &mut EditState) -> Act {
        let c = self.c;
        let mut act = Act::None;
        let lw = 190.0;
        let fw = ui.available_width() - lw - 140.0;
        let row = |ui: &mut Ui, name: &str, f: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(lw, 28.0), Sense::hover());
                ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, name, font(F), c.dim);
                f(ui);
            });
        };
        row(ui, "DESIGNATION", &mut |ui| {
            input(ui, &mut e.title, "Game title", fw + 130.0, &c);
        });
        row(ui, "RELEASE YEAR", &mut |ui| {
            input(ui, &mut e.year, "e.g. 1998", 120.0, &c);
        });
        let mut pick_exe = false;
        let mut pick_cover = false;
        let mut clear_cover = false;
        let mut guess = false;
        row(ui, "EXECUTABLE", &mut |ui| {
            input(ui, &mut e.exe, "C:\\Games\\...\\game.exe", fw, &c);
            if button(ui, "BROWSE", Btn::Normal, &c).clicked() {
                pick_exe = true;
            }
        });
        row(ui, "LAUNCH ARGS", &mut |ui| {
            input(ui, &mut e.args, "-windowed -dx11", fw + 130.0, &c);
        });
        row(ui, "PRE-LAUNCH CMD", &mut |ui| {
            input(ui, &mut e.pre, "optional command run before launch (cmd /C)", fw + 130.0, &c);
        });
        row(ui, "COVER IMAGE", &mut |ui| {
            input(ui, &mut e.cover, "png / jpg / bmp / gif", fw - 70.0, &c);
            if button(ui, "BROWSE", Btn::Normal, &c).clicked() {
                pick_cover = true;
            }
            if button(ui, "CLR", Btn::Ghost, &c).clicked() {
                clear_cover = true;
            }
        });
        row(ui, "PRIORITY", &mut |ui| {
            if button(ui, if e.favorite { "FAVORITE" } else { "NOT FLAGGED" }, Btn::Toggle(e.favorite), &c).clicked() {
                e.favorite = !e.favorite;
            }
            ui.add_space(20.0);
            if button(ui, "GUESS YEAR FROM EXE", Btn::Ghost, &c).on_hover_text("Reads the link timestamp from the executable header").clicked() {
                guess = true;
            }
        });
        if pick_exe {
            if let Some(p) = crate::platform::pick_exe() {
                e.exe = p;
            }
        }
        if pick_cover {
            if let Some(p) = crate::platform::pick_image() {
                e.cover = p;
            }
        }
        if clear_cover {
            e.cover.clear();
        }
        if guess {
            match scanner::pe_year(std::path::Path::new(e.exe.trim())) {
                Some(y) => e.year = y.to_string(),
                None => e.error = Some("NO USABLE TIMESTAMP IN EXECUTABLE".into()),
            }
        }
        if let Some(err) = &e.error {
            ui.add_space(6.0);
            label(ui, format!("! {err}"), c.alert);
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if button(ui, "COMMIT", Btn::Primary, &c).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                act = Act::SaveEdit;
            }
            if button(ui, "CANCEL", Btn::Normal, &c).clicked() {
                act = Act::Close;
            }
            if let Some(id) = e.id {
                ui.add_space(30.0);
                if button(ui, "RESET FLIGHT RECORD", Btn::Danger, &c).on_hover_text("Reset playtime and launch counter").clicked() {
                    self.ask("RESET FLIGHT RECORD", format!("Reset playtime and launch counter for \"{}\"?", e.title), Confirm::ResetStats(id));
                    act = Act::None;
                }
            }
        });
        // `ask` replaced self.modal; if so close this one
        if self.modal.is_some() {
            return Act::Close;
        }
        act
    }

    fn folder_ui(&mut self, ui: &mut Ui, f: &mut FolderEdit) -> Act {
        let c = self.c;
        let mut act = Act::None;
        let path = self.lib.folder(f.id).map(|x| x.path.clone()).unwrap_or_default();
        label(ui, "SECTOR NAME", c.dim);
        input(ui, &mut f.name, "Name", ui.available_width() - 10.0, &c);
        ui.add_space(6.0);
        label(ui, "ROOT DIRECTORY", c.dim);
        label(ui, &path, c.text);
        ui.add_space(10.0);
        label(ui, "SCAN MODE", c.dim);
        ui.horizontal(|ui| {
            if button(ui, "BEST EXE PER GAME FOLDER", Btn::Toggle(f.mode == ScanMode::BestPerFolder), &c).clicked() {
                f.mode = ScanMode::BestPerFolder;
            }
            if button(ui, "EVERY EXECUTABLE", Btn::Toggle(f.mode == ScanMode::AllExecutables), &c).clicked() {
                f.mode = ScanMode::AllExecutables;
            }
        });
        label(ui, "Best-per-folder treats each subfolder as one game and picks its main .exe.", c.dim);
        label(ui, "Every-executable lists all non-junk .exe files (use HIDE to prune).", c.dim);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if button(ui, "COMMIT", Btn::Primary, &c).clicked() {
                act = Act::SaveFolder;
            }
            if button(ui, "CANCEL", Btn::Normal, &c).clicked() {
                act = Act::Close;
            }
        });
        act
    }

    fn settings_ui(&mut self, ui: &mut Ui, s: &mut SettingsState) -> Act {
        let c = self.c;
        let mut act = Act::None;
        ui.horizontal(|ui| {
            for (tab, name) in [(SettingsTab::Display, "COLOR SCHEMES"), (SettingsTab::Effects, "FX & AUDIO"), (SettingsTab::System, "SYSTEM"), (SettingsTab::Ignore, "IGNORE LIST")] {
                if button(ui, name, Btn::Toggle(s.tab == tab), &c).clicked() {
                    s.tab = tab;
                    self.sfx(Sfx::Click);
                }
            }
        });
        ui.add_space(8.0);
        let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
        hline(ui.painter(), sep.left(), sep.right(), sep.top(), c.border);
        ui.add_space(8.0);
        let max_h = (ui.ctx().screen_rect().height() - 300.0).max(300.0);
        egui::ScrollArea::vertical().id_salt("settings").max_height(max_h).show(ui, |ui| match s.tab {
            SettingsTab::Display => self.theme_tab(ui, s),
            SettingsTab::Effects => self.fx_tab(ui),
            SettingsTab::System => self.system_tab(ui),
            SettingsTab::Ignore => self.ignore_tab(ui),
        });
        if let Some(m) = &s.msg {
            ui.add_space(6.0);
            label(ui, format!("> {m}"), c.secondary);
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if button(ui, "CLOSE", Btn::Primary, &c).clicked() {
                act = Act::Close;
                self.save_now();
            }
            label(ui, "  CHANGES APPLY IMMEDIATELY AND ARE SAVED AUTOMATICALLY", c.dim);
        });
        act
    }

    fn theme_tab(&mut self, ui: &mut Ui, s: &mut SettingsState) {
        let c = self.c;
        ui.horizontal(|ui| {
            label(ui, "MODE  ", c.dim);
            for (m, n) in [(Mode::Dark, "DARK"), (Mode::Light, "LIGHT")] {
                if button(ui, n, Btn::Toggle(self.lib.settings.mode == m), &c).clicked() && self.lib.settings.mode != m {
                    self.lib.settings.mode = m;
                    let p = active_palette(&self.lib.settings).clone();
                    s.hex = hexes(&p);
                    s.preset_name = p.name.clone();
                    self.set_theme_dirty();
                    self.sfx(Sfx::Click);
                }
            }
        });
        ui.add_space(8.0);
        let mode = self.lib.settings.mode;
        label(ui, format!("PRESETS FOR {} MODE", if mode == Mode::Dark { "DARK" } else { "LIGHT" }), c.dim);
        let mut all: Vec<(Palette, bool)> = builtin_presets().into_iter().map(|p| (p, true)).collect();
        all.extend(self.lib.custom_presets.iter().cloned().map(|p| (p, false)));
        let current = active_palette(&self.lib.settings).clone();
        let mut chosen: Option<Palette> = None;
        let mut delete: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for (p, builtin) in all.iter().filter(|(p, _)| p.mode == mode) {
                // swatch button
                let txt = if *builtin { p.name.clone() } else { format!("{} (USER)", p.name) };
                let tw = text_size(ui, &txt, F).x + 44.0;
                let (r, resp) = ui.allocate_exact_size(vec2(tw, 30.0), Sense::click());
                let sel = current == *p;
                let pa = ui.painter();
                pa.rect_filled(r, 0.0, p.background.c());
                pa.rect_stroke(r, 0.0, Stroke::new(if sel || resp.hovered() { 2.0 } else { 1.0 }, if sel { c.primary } else { p.border.c() }), egui::StrokeKind::Inside);
                pa.rect_filled(egui::Rect::from_min_size(r.left_top() + vec2(6.0, 9.0), vec2(12.0, 12.0)), 0.0, p.primary.c());
                pa.rect_filled(egui::Rect::from_min_size(r.left_top() + vec2(20.0, 9.0), vec2(6.0, 12.0)), 0.0, p.secondary.c());
                pa.text(pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, &txt, font(F), p.text.c());
                if resp.hovered() {
                    note_hover(resp.id);
                }
                if resp.clicked() {
                    chosen = Some(p.clone());
                }
                if !*builtin {
                    resp.context_menu(|ui| {
                        if ui.button("DELETE PRESET").clicked() {
                            delete = Some(p.name.clone());
                            ui.close_menu();
                        }
                    });
                }
            }
        });
        if let Some(p) = chosen {
            s.hex = hexes(&p);
            s.preset_name = p.name.clone();
            *self.palette_mut() = p;
            self.set_theme_dirty();
            self.sfx(Sfx::Confirm);
        }
        if let Some(n) = delete {
            self.ask("DELETE PRESET", format!("Delete custom color scheme \"{n}\"?"), Confirm::DeletePreset(n));
            return;
        }
        ui.add_space(12.0);
        label(ui, "CUSTOMIZER // ACTIVE SCHEME", c.dim);
        ui.add_space(4.0);
        let names = ["PRIMARY", "SECONDARY", "BACKGROUND", "BORDER", "TEXT"];
        let mut changed = false;
        let mut focus_now = None;
        for (i, n) in names.iter().enumerate() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(150.0, 28.0), Sense::hover());
                ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, *n, font(F), c.text);
                let pal = self.palette_mut();
                let field = match i {
                    0 => &mut pal.primary,
                    1 => &mut pal.secondary,
                    2 => &mut pal.background,
                    3 => &mut pal.border,
                    _ => &mut pal.text,
                };
                let mut rgb = field.0;
                ui.spacing_mut().interact_size = vec2(60.0, 26.0);
                if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                    *field = Hex(rgb);
                    changed = true;
                    s.hex[i] = field.to_string();
                }
                let resp = ui.add(egui::TextEdit::singleline(&mut s.hex[i]).font(font(F)).desired_width(110.0).margin(vec2(6.0, 4.0)));
                if resp.has_focus() {
                    focus_now = Some(i);
                }
                if resp.changed() {
                    if let Some(h) = Hex::parse(&s.hex[i]) {
                        *field = h;
                        changed = true;
                    }
                }
                if s.hex_focus != Some(i) && !resp.has_focus() {
                    s.hex[i] = field.to_string();
                }
            });
        }
        s.hex_focus = focus_now;
        if changed {
            self.set_theme_dirty();
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            label(ui, "SCHEME NAME", c.dim);
            input(ui, &mut s.preset_name, "My scheme", 260.0, &c);
            if button(ui, "SAVE AS PRESET", Btn::Primary, &c).clicked() {
                let name = s.preset_name.trim().to_uppercase();
                if name.is_empty() {
                    s.msg = Some("NAME REQUIRED".into());
                } else if builtin_presets().iter().any(|b| b.name == name) {
                    s.msg = Some("NAME RESERVED BY A BUILT-IN PRESET".into());
                } else {
                    let mut p = active_palette(&self.lib.settings).clone();
                    p.name = name.clone();
                    p.mode = mode;
                    self.lib.custom_presets.retain(|x| x.name != name);
                    self.lib.custom_presets.push(p.clone());
                    *self.palette_mut() = p;
                    self.touch();
                    self.save_now();
                    s.msg = Some(format!("SCHEME {name} STORED"));
                    self.sfx(Sfx::Confirm);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if button(ui, "EXPORT SCHEME", Btn::Normal, &c).clicked() {
                let p = active_palette(&self.lib.settings).clone();
                if let Some(path) = crate::platform::pick_theme_save(&p.name.replace(' ', "_")) {
                    match serde_json::to_string_pretty(&p).map_err(|e| e.to_string()).and_then(|j| std::fs::write(&path, j).map_err(|e| e.to_string())) {
                        Ok(_) => s.msg = Some(format!("EXPORTED TO {path}")),
                        Err(e) => s.msg = Some(format!("EXPORT FAILED: {e}")),
                    }
                }
            }
            if button(ui, "IMPORT SCHEME", Btn::Normal, &c).clicked() {
                if let Some(path) = crate::platform::pick_theme_open() {
                    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Palette>(&t).map_err(|e| e.to_string())) {
                        Ok(mut p) => {
                            p.name = p.name.trim().to_uppercase();
                            if builtin_presets().iter().any(|b| b.name == p.name) {
                                p.name += " (IMPORTED)";
                            }
                            self.lib.custom_presets.retain(|x| x.name != p.name);
                            self.lib.custom_presets.push(p.clone());
                            self.lib.settings.mode = p.mode;
                            s.hex = hexes(&p);
                            s.preset_name = p.name.clone();
                            s.msg = Some(format!("IMPORTED {}", p.name));
                            *self.palette_mut() = p;
                            self.set_theme_dirty();
                            self.save_now();
                        }
                        Err(e) => s.msg = Some(format!("IMPORT FAILED: {e}")),
                    }
                }
            }
            if button(ui, "REVERT TO PRESET", Btn::Ghost, &c).on_hover_text("Restore the colors of the preset with this name").clicked() {
                let name = active_palette(&self.lib.settings).name.clone();
                let src = builtin_presets().into_iter().chain(self.lib.custom_presets.iter().cloned()).find(|p| p.name == name);
                if let Some(p) = src {
                    s.hex = hexes(&p);
                    *self.palette_mut() = p;
                    self.set_theme_dirty();
                }
            }
        });
    }

    fn fx_tab(&mut self, ui: &mut Ui) {
        let c = self.c;
        let st = &mut self.lib.settings;
        let mut dirty = false;
        let mut hum_changed = false;
        label(ui, "VISUAL EFFECTS", c.dim);
        ui.horizontal(|ui| {
            for (v, n) in [(Fx::Full, "FULL (ANIMATED)"), (Fx::Lite, "LITE (STATIC CRT)"), (Fx::Off, "OFF (MAX PERFORMANCE)")] {
                if button(ui, n, Btn::Toggle(st.fx == v), &c).clicked() {
                    st.fx = v;
                    dirty = true;
                }
            }
        });
        label(ui, "FULL: scanlines, radar sweep, rotating planets, telemetry waves (~30 fps when focused).", c.dim);
        label(ui, "LITE: static scanlines and grid, minimal redraws. OFF: flat terminal, redraw on input only.", c.dim);
        ui.add_space(10.0);
        label(ui, "CURSOR", c.dim);
        ui.horizontal(|ui| {
            for (v, n) in [(CursorStyle::Arrow, "PIXEL ARROW"), (CursorStyle::Block, "BLOCK"), (CursorStyle::Crosshair, "CROSSHAIR")] {
                if button(ui, n, Btn::Toggle(st.cursor == v), &c).clicked() {
                    st.cursor = v;
                    dirty = true;
                }
            }
        });
        ui.add_space(10.0);
        label(ui, "COVER IMAGES", c.dim);
        ui.horizontal(|ui| {
            if button(ui, "DITHERED (THEME COLORS)", Btn::Toggle(st.dither_covers), &c).clicked() {
                st.dither_covers = true;
                dirty = true;
            }
            if button(ui, "ORIGINAL", Btn::Toggle(!st.dither_covers), &c).clicked() {
                st.dither_covers = false;
                dirty = true;
            }
        });
        ui.add_space(10.0);
        label(ui, "AUDIO", c.dim);
        ui.horizontal(|ui| {
            if button(ui, if st.sound { "SOUND: ON" } else { "SOUND: OFF" }, Btn::Toggle(st.sound), &c).clicked() {
                st.sound = !st.sound;
                dirty = true;
                hum_changed = true;
            }
            if button(ui, if st.hum { "CRT HUM: ON" } else { "CRT HUM: OFF" }, Btn::Toggle(st.hum), &c).clicked() {
                st.hum = !st.hum;
                dirty = true;
                hum_changed = true;
            }
            label(ui, "  VOLUME", c.dim);
            let r = ui.add(egui::Slider::new(&mut st.volume, 0.0..=1.0).show_value(false));
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                dirty = true;
                hum_changed = true;
            }
        });
        if dirty {
            self.covers.clear();
            self.touch();
        }
        if hum_changed {
            let (v, on) = (self.lib.settings.volume, self.lib.settings.sound && self.lib.settings.hum);
            self.sound.set_volume(v);
            self.sound.set_hum(on);
            self.sfx(Sfx::Confirm);
        }
    }

    fn system_tab(&mut self, ui: &mut Ui) {
        let c = self.c;
        let mut dirty = false;
        {
            let st = &mut self.lib.settings;
            label(ui, "STARTUP", c.dim);
            ui.horizontal(|ui| {
                if button(ui, if st.boot_sequence { "BOOT SEQUENCE: ON" } else { "BOOT SEQUENCE: OFF" }, Btn::Toggle(st.boot_sequence), &c).clicked() {
                    st.boot_sequence = !st.boot_sequence;
                    dirty = true;
                }
                if button(ui, if st.cover_taskbar { "FULLSCREEN: COVER TASKBAR" } else { "FULLSCREEN: WORK AREA" }, Btn::Normal, &c)
                    .on_hover_text("Applies on next start")
                    .clicked()
                {
                    st.cover_taskbar = !st.cover_taskbar;
                    dirty = true;
                }
            });
            ui.add_space(10.0);
            label(ui, "LAUNCH BEHAVIOR", c.dim);
            ui.horizontal(|ui| {
                if button(ui, if st.minimize_on_launch { "MINIMIZE ON LAUNCH: ON" } else { "MINIMIZE ON LAUNCH: OFF" }, Btn::Toggle(st.minimize_on_launch), &c).clicked() {
                    st.minimize_on_launch = !st.minimize_on_launch;
                    dirty = true;
                }
                if button(ui, if st.restore_after_session { "RESTORE AFTER SESSION: ON" } else { "RESTORE AFTER SESSION: OFF" }, Btn::Toggle(st.restore_after_session), &c).clicked() {
                    st.restore_after_session = !st.restore_after_session;
                    dirty = true;
                }
            });
            ui.add_space(10.0);
            label(ui, "INTERFACE SCALE", c.dim);
            ui.horizontal(|ui| {
                for v in [1.0f32, 1.25, 1.5, 2.0] {
                    if button(ui, &format!("{:.0}%", v * 100.0), Btn::Toggle((st.ui_scale - v).abs() < 0.01), &c).clicked() {
                        st.ui_scale = v;
                        dirty = true;
                    }
                }
                label(ui, "  100% / 200% KEEP THE PIXEL FONT CRISP", c.dim);
            });
        }
        ui.add_space(10.0);
        label(ui, "DATA STORAGE (PORTABLE)", c.dim);
        let dir = self.store.dir.to_string_lossy().to_string();
        ui.horizontal(|ui| {
            label(ui, &dir, c.text);
            if button(ui, "OPEN", Btn::Normal, &c).clicked() {
                crate::platform::reveal(&dir);
            }
        });
        label(ui, format!("{} TARGETS // {} SECTORS // {} IGNORED // {} USER SCHEMES", self.lib.games.len(), self.lib.folders.len(), self.lib.ignored.len(), self.lib.custom_presets.len()), c.dim);
        if dirty {
            self.touch();
            self.sfx(Sfx::Click);
        }
    }

    fn ignore_tab(&mut self, ui: &mut Ui) {
        let c = self.c;
        if self.lib.ignored.is_empty() {
            label(ui, "IGNORE LIST EMPTY. HIDDEN EXECUTABLES APPEAR HERE.", c.dim);
            return;
        }
        label(ui, "THESE EXECUTABLES ARE SKIPPED BY SECTOR SCANS.", c.dim);
        ui.add_space(6.0);
        let mut remove = None;
        for (i, p) in self.lib.ignored.iter().enumerate() {
            ui.horizontal(|ui| {
                if button(ui, "UNHIDE", Btn::Normal, &c).clicked() {
                    remove = Some(i);
                }
                label(ui, p, c.text);
            });
        }
        if let Some(i) = remove {
            let p = self.lib.ignored.remove(i);
            self.touch();
            self.log(format!("UNHIDDEN: {p} (RESCAN THE SECTOR TO RESTORE IT)"));
        }
    }
}

fn help_ui(ui: &mut Ui, c: &crate::theme::Colors) -> Act {
    let mut act = Act::None;
    let keys = [
        ("UP / DOWN, PGUP / PGDN, HOME / END", "MOVE SELECTION IN MANIFEST"),
        ("LEFT / RIGHT", "CYCLE SECTORS (ALL / FOLDERS / FAVORITES)"),
        ("ENTER  or  DOUBLE-CLICK", "LAUNCH / EXECUTE SELECTED TARGET"),
        ("F", "TOGGLE FAVORITE (PRIORITY TARGET)"),
        ("/  or  CTRL+F", "FOCUS SEARCH QUERY (ESC CLEARS)"),
        ("E", "EDIT TARGET INFO / ARGS / COVER"),
        ("O", "OPEN TARGET FOLDER IN EXPLORER"),
        ("DEL  /  SHIFT+DEL", "REMOVE FROM LIST  /  HIDE + IGNORE ON RESCAN"),
        ("INS", "ADD A SINGLE EXECUTABLE MANUALLY"),
        ("H", "JUMP TO HYPERSPACE (RANDOM UNPLAYED / FAVORITE)"),
        ("F5", "RESCAN ALL SECTORS"),
        ("F1 / F2", "THIS MANUAL / SYSTEM CONFIGURATION"),
        ("RIGHT-CLICK", "CONTEXT ACTIONS ON TARGETS AND SECTORS"),
    ];
    for (k, d) in keys {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(340.0, 24.0), Sense::hover());
            ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, k, font(F), c.primary);
            label(ui, d, c.text);
        });
    }
    ui.add_space(10.0);
    label(ui, "PLAYTIME IS TRACKED WHILE THE GAME'S PROCESSES RUN FROM ITS FOLDER,", c.dim);
    label(ui, "SO LAUNCHERS THAT HAND OFF TO ANOTHER EXE ARE FOLLOWED AUTOMATICALLY.", c.dim);
    ui.add_space(12.0);
    if button(ui, "ACKNOWLEDGED", Btn::Primary, c).clicked() {
        act = Act::Close;
    }
    let _ = RichText::new("");
    act
}
