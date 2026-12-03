//! Main screen: top bar, three zones, status bar, boot sequence.

use crate::app::*;
use crate::data::*;
use crate::fx;
use crate::sound::Sfx;
use crate::theme::{alpha, lerp};
use crate::widgets::*;
use egui::{pos2, vec2, Align2, Context, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder};

const ROW_H: f32 = 26.0;

impl App {
    pub fn draw_main(&mut self, ctx: &Context, t: f64) {
        let c = self.c;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.bg)).show(ctx, |ui| {
            let scr = ui.max_rect();
            let m = 10.0;
            let top = Rect::from_min_max(scr.min + vec2(m, m - 2.0), pos2(scr.right() - m, scr.top() + m + 44.0));
            let bottom = Rect::from_min_max(pos2(scr.left() + m, scr.bottom() - m - 26.0), scr.max - vec2(m, m));
            let body = Rect::from_min_max(pos2(scr.left() + m, top.bottom() + 22.0), pos2(scr.right() - m, bottom.top() - 10.0));
            let gap = 12.0;
            let lw = (body.width() * 0.21).clamp(250.0, 380.0);
            let rw = (body.width() * 0.30).clamp(330.0, 560.0);
            let left = Rect::from_min_size(body.min, vec2(lw, body.height()));
            let right = Rect::from_min_max(pos2(body.right() - rw, body.top()), body.max);
            let center = Rect::from_min_max(pos2(left.right() + gap, body.top()), pos2(right.left() - gap, body.bottom()));

            self.top_bar(ui, top, t);
            self.left_panel(ui, left, t);
            self.center_panel(ui, center, t);
            self.right_panel(ui, right, t);
            self.status_bar(ui, bottom, t);
        });
    }

    // ------------------------------------------------------------------ top bar
    fn top_bar(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let c = self.c;
        let p = ui.painter().clone();
        let fx_full = self.lib.settings.fx == Fx::Full;
        // bottom rule with ticks
        hline(&p, r.left(), r.right(), r.bottom(), c.border);
        hline(&p, r.left(), r.right(), r.bottom() + 3.0, alpha(c.border, 0.5));
        let mut x = r.left();
        while x < r.right() {
            p.line_segment([pos2(x, r.bottom()), pos2(x, r.bottom() + 6.0)], Stroke::new(1.0, alpha(c.border, 0.8)));
            x += 48.0;
        }
        let mut cx = r.left() + 2.0;
        if let Some(icon) = &self.icon {
            let ir = Rect::from_min_size(pos2(cx, r.center().y - 18.0), vec2(36.0, 36.0));
            p.image(icon.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), lerp(c.primary, egui::Color32::WHITE, 0.0).gamma_multiply(1.0));
            cx += 46.0;
        }
        let g = p.layout_no_wrap("SATURN 86".into(), font(FXL), c.primary);
        let w = g.size().x;
        p.galley(pos2(cx, r.center().y - g.size().y / 2.0 - 1.0), g, c.primary);
        cx += w + 14.0;
        let sub1 = "MAINFRAME // GAME LAUNCH CONTROL";
        p.text(pos2(cx, r.center().y - 9.0), Align2::LEFT_CENTER, sub1, font(F), c.text);
        p.text(pos2(cx, r.center().y + 10.0), Align2::LEFT_CENTER, "HOST: SATURN 86  UPLINK: NOMINAL", font(F), c.dim);
        cx += text_size(ui, sub1, F).x + 24.0;

        // right side controls
        let bw = 36.0;
        let bh = 30.0;
        let mut rx = r.right();
        let close = Rect::from_min_size(pos2(rx - bw, r.center().y - bh / 2.0), vec2(bw, bh));
        rx -= bw + 6.0;
        let minr = Rect::from_min_size(pos2(rx - bw, r.center().y - bh / 2.0), vec2(bw, bh));
        rx -= bw + 16.0;
        if button_at(ui, close, "X", F, Btn::Danger, &c, true).on_hover_text("EXIT SATURN 86").clicked() {
            self.sfx(Sfx::Click);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if button_at(ui, minr, "_", F, Btn::Normal, &c, true).on_hover_text("MINIMIZE").clicked() {
            self.sfx(Sfx::Click);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // (no maximize/restore — window is fixed full screen)
        let cfg_w = text_size(ui, "F2 CONFIG", F).x + 26.0;
        let cfg = Rect::from_min_size(pos2(rx - cfg_w, r.center().y - bh / 2.0), vec2(cfg_w, bh));
        rx -= cfg_w + 6.0;
        let help_w = text_size(ui, "F1 HELP", F).x + 26.0;
        let help = Rect::from_min_size(pos2(rx - help_w, r.center().y - bh / 2.0), vec2(help_w, bh));
        rx -= help_w + 18.0;
        if button_at(ui, cfg, "F2 CONFIG", F, Btn::Normal, &c, true).clicked() {
            self.sfx(Sfx::Click);
            self.open_settings();
        }
        if button_at(ui, help, "F1 HELP", F, Btn::Normal, &c, true).clicked() {
            self.sfx(Sfx::Click);
            self.modal = Some(Modal::Help);
        }

        // LEDs
        let blink = (t * 1.2).fract() < 0.5;
        let io = !self.scanning.is_empty() || !self.active.is_empty();
        let io_on = io && (t * 7.3).fract() < 0.5;
        let leds = [("PWR", true, c.primary), ("LINK", blink || self.lib.settings.fx == Fx::Off, c.primary), ("I/O", io_on, c.secondary), ("FLT", !self.active.is_empty(), c.alert)];
        let mut lx = rx - 4.0 * 66.0;
        for (name, on, col) in leds {
            led(&p, pos2(lx, r.center().y), name, on, &c, col);
            lx += 66.0;
        }
        rx -= 4.0 * 66.0 + 16.0;

        // waveform telemetry strip in remaining middle space
        let wave = Rect::from_min_max(pos2(cx, r.top() + 6.0), pos2(rx, r.bottom() - 8.0));
        if wave.width() > 80.0 {
            p.rect_stroke(wave, 0.0, Stroke::new(1.0, alpha(c.border, 0.6)), StrokeKind::Inside);
            crt_grid(&p, wave, &c);
            if self.lib.settings.fx != Fx::Off {
                fx::waveform(&p, wave.shrink(3.0), &c, if fx_full { t } else { 0.0 }, 1.0);
            } else {
                hline(&p, wave.left() + 3.0, wave.right() - 3.0, wave.center().y, c.secondary);
            }
            p.text(wave.right_top() + vec2(-6.0, 2.0), Align2::RIGHT_TOP, "SUBSPACE CARRIER", font(F), c.dim);
        }
    }

    // ------------------------------------------------------------------ left
    fn nav_row(&mut self, ui: &mut Ui, label: &str, count: usize, selected: bool, extra: Option<String>) -> egui::Response {
        let c = self.c;
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
        let p = ui.painter();
        let hovered = resp.hovered();
        if hovered {
            note_hover(resp.id);
        }
        let (fill, fg, dimc) = if selected {
            (Some(c.primary), c.bg, c.bg)
        } else if hovered {
            (Some(alpha(c.primary, 0.18)), c.primary, c.dim)
        } else {
            (None, c.text, c.dim)
        };
        if let Some(f) = fill {
            p.rect_filled(rect, 0.0, f);
        }
        let right_txt = extra.unwrap_or_else(|| format!("{count:03}"));
        let rg = p.layout_no_wrap(right_txt, font(F), dimc);
        let rw = rg.size().x;
        let title = fit_text(ui, label, F, rect.width() - rw - 40.0);
        p.text(pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, if selected { ">" } else { " " }, font(F), fg);
        let tg = p.layout_no_wrap(title, font(F), fg);
        let tw = tg.size().x;
        p.galley(pos2(rect.left() + 22.0, rect.center().y - tg.size().y / 2.0), tg, fg);
        dots(p, rect.left() + 28.0 + tw, rect.right() - rw - 14.0, rect.center().y + 4.0, if selected { alpha(c.bg, 0.6) } else { alpha(c.border, 0.8) });
        p.galley(pos2(rect.right() - rw - 6.0, rect.center().y - 9.0), rg, dimc);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn left_panel(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let c = self.c;
        let grid = self.lib.settings.fx != Fx::Off;
        panel(ui.painter(), r, "SECTOR INDEX", &c, grid);
        let inner = Rect::from_min_max(r.min + vec2(12.0, 20.0), r.max - vec2(12.0, 12.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            label(ui, "LIBRARIES // ROOT DIRECTORIES", c.dim);
            ui.add_space(4.0);
            let fav_n = self.lib.games.iter().filter(|g| g.favorite).count();
            let total_h = inner.height();
            let top_h = (total_h * 0.46).max(120.0);
            let all_n = self.lib.games.len();
            let v = self.view;
            if self.nav_row(ui, "ALL TARGETS", all_n, v == View::All, None).clicked() {
                self.set_view(View::All);
                self.sfx(Sfx::Click);
            }
            let folders = self.lib.folders.clone();
            let manual_n = self.lib.games.iter().filter(|g| g.folder.is_none()).count();
            egui::ScrollArea::vertical().id_salt("nav").max_height(top_h - ROW_H - 70.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if folders.is_empty() {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.add_space(6.0);
                    label(ui, "  NO SECTORS MOUNTED.", c.dim);
                    label(ui, "  ADD A ROOT DIRECTORY", c.dim);
                    label(ui, "  TO BEGIN SCANNING.", c.dim);
                }
                for f in &folders {
                    let n = self.lib.count_in_folder(f.id);
                    let extra = self.scanning.get(&f.id).map(|_| {
                        let sp = ["|", "/", "-", "\\"][((t * 8.0) as usize) % 4];
                        format!("SCAN {sp}")
                    });
                    let resp = self.nav_row(ui, &f.name.to_uppercase(), n, v == View::Folder(f.id), extra);
                    let resp = resp.on_hover_text(&f.path);
                    if resp.clicked() {
                        self.set_view(View::Folder(f.id));
                        self.sfx(Sfx::Click);
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(200.0);
                        if ui.button("RESCAN SECTOR").clicked() {
                            self.start_scan(f.id);
                            ui.close_menu();
                        }
                        if ui.button("CONFIGURE SECTOR").clicked() {
                            self.modal = Some(Modal::Folder(FolderEdit { id: f.id, name: f.name.clone(), mode: f.mode }));
                            ui.close_menu();
                        }
                        if ui.button("OPEN IN EXPLORER").clicked() {
                            crate::platform::reveal(&f.path);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("DISCONNECT SECTOR").clicked() {
                            self.ask("DISCONNECT SECTOR", format!("Remove sector \"{}\" and its {} target(s) from SATURN 86?\nFiles on disk are NOT deleted. Flight records for these targets will be lost.", f.name, n), Confirm::RemoveFolder(f.id));
                            ui.close_menu();
                        }
                    });
                }
                if manual_n > 0 && self.nav_row(ui, "MANUAL ENTRIES", manual_n, v == View::Manual, None).clicked() {
                    self.set_view(View::Manual);
                    self.sfx(Sfx::Click);
                }
            });
            ui.add_space(8.0);
            let bw = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if button_sized(ui, "+ SECTOR", vec2(bw, 28.0), F, Btn::Normal, &c).on_hover_text("ADD A ROOT DIRECTORY TO SCAN").clicked() {
                    self.sfx(Sfx::Click);
                    self.add_folder_dialog();
                }
                if button_sized(ui, "+ TARGET", vec2(bw, 28.0), F, Btn::Normal, &c).on_hover_text("ADD A SINGLE EXECUTABLE (INS)").clicked() {
                    self.sfx(Sfx::Click);
                    self.add_game_dialog();
                }
            });
            ui.add_space(4.0);
            let scanning = !self.scanning.is_empty();
            let label_rs = if scanning { "SCANNING..." } else { "RESCAN ALL SECTORS (F5)" };
            if button_sized(ui, label_rs, vec2(ui.available_width(), 28.0), F, Btn::Ghost, &c).clicked() && !scanning {
                self.sfx(Sfx::Click);
                let ids: Vec<u64> = self.lib.folders.iter().map(|f| f.id).collect();
                if ids.is_empty() {
                    self.log_err("NO SECTORS MOUNTED");
                }
                for id in ids {
                    self.start_scan(id);
                }
            }

            // ---- favorites
            ui.add_space(14.0);
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let p = ui.painter();
            star(p, pos2(hr.left() + 8.0, hr.center().y), 7.0, true, c.secondary);
            p.text(pos2(hr.left() + 22.0, hr.center().y), Align2::LEFT_CENTER, "FAVORITES // PRIORITY TARGETS", font(F), c.secondary);
            hline(p, hr.left(), hr.right(), hr.bottom(), alpha(c.secondary, 0.6));
            ui.add_space(4.0);
            if self.nav_row(ui, "SHOW ALL FAVORITES", fav_n, v == View::Favorites, None).clicked() {
                self.set_view(View::Favorites);
                self.sfx(Sfx::Click);
            }
            let radar_h = if self.lib.settings.fx != Fx::Off { 150.0 } else { 0.0 };
            let avail = ui.available_height();
            let list_h = if avail - radar_h > 90.0 { avail - radar_h - 6.0 } else { avail };
            let mut favs: Vec<(u64, String)> = self.lib.games.iter().filter(|g| g.favorite).map(|g| (g.id, g.title.clone())).collect();
            favs.sort_by_key(|f| f.1.to_lowercase());
            egui::ScrollArea::vertical().id_salt("favs").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if favs.is_empty() {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.add_space(4.0);
                    label(ui, "  NONE FLAGGED. PRESS [F] ON A", c.dim);
                    label(ui, "  TARGET TO MARK IT PRIORITY.", c.dim);
                }
                for (id, title) in favs {
                    let w = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
                    let sel = self.selected == Some(id);
                    let p = ui.painter();
                    if resp.hovered() {
                        note_hover(resp.id);
                        p.rect_filled(rect, 0.0, alpha(c.primary, 0.15));
                    }
                    let col = if sel { c.primary } else { c.text };
                    star(p, pos2(rect.left() + 10.0, rect.center().y), 5.0, sel, c.secondary);
                    let tt = fit_text(ui, &title, F, w - 30.0);
                    p.text(pos2(rect.left() + 22.0, rect.center().y), Align2::LEFT_CENTER, tt, font(F), col);
                    if resp.clicked() {
                        if !self.filtered.contains(&id) {
                            self.set_view(View::Favorites);
                            self.search.clear();
                            self.fav_only = false;
                            self.rebuild_filter();
                        }
                        self.select(id);
                        self.scroll_to_sel = true;
                    }
                    if resp.double_clicked() {
                        self.launch(id);
                    }
                }
            });
            if radar_h > 0.0 && ui.available_height() >= 100.0 {
                let rr = ui.available_rect_before_wrap();
                let rr = Rect::from_min_max(pos2(rr.left(), rr.bottom() - radar_h.min(rr.height())), rr.max);
                let p = ui.painter();
                hline(p, rr.left(), rr.right(), rr.top(), alpha(c.border, 0.6));
                let scope = Rect::from_min_size(rr.min + vec2(0.0, 8.0), vec2(rr.height() - 12.0, rr.height() - 12.0));
                fx::radar(p, scope, &c, t, &self.blips, self.lib.settings.fx == Fx::Full);
                let tx = scope.right() + 12.0;
                let lines = [
                    ("LONG RANGE SCAN".to_string(), c.text),
                    (format!("CONTACTS  {:03}", self.lib.games.len()), c.dim),
                    (format!("SECTORS   {:03}", self.lib.folders.len()), c.dim),
                    (format!("FLIGHTS   {:03}", self.lib.games.iter().map(|g| g.launches as u64).sum::<u64>()), c.dim),
                    (format!("BEARING   {:03}", ((t * 63.0) as u64 % 360) * (self.lib.settings.fx == Fx::Full) as u64), c.dim),
                ];
                for (i, (s, col)) in lines.iter().enumerate() {
                    if tx + 60.0 < rr.right() {
                        p.text(pos2(tx, scope.top() + 8.0 + i as f32 * 22.0), Align2::LEFT_TOP, s, font(F), *col);
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------------ center
    fn center_panel(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let c = self.c;
        let grid = self.lib.settings.fx != Fx::Off;
        let title = format!("TARGET MANIFEST // {}", self.view_title());
        panel(ui.painter(), r, &title, &c, grid);
        let inner = Rect::from_min_max(r.min + vec2(12.0, 20.0), r.max - vec2(12.0, 10.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            // controls row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let sort_lbl = match self.lib.settings.sort {
                    SortBy::Title => "SORT: TITLE",
                    SortBy::Year => "SORT: YEAR",
                    SortBy::Playtime => "SORT: FLIGHT",
                    SortBy::Recent => "SORT: RECENT",
                };
                let right_w = text_size(ui, "FAV ONLY", F).x + text_size(ui, "SORT: RECENT", F).x + text_size(ui, "HYPERSPACE", F).x + 3.0 * 34.0 + 24.0;
                p_label(ui, "QUERY>", &c);
                let sw = (ui.available_width() - right_w).max(80.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(egui::Id::new("s86-search"))
                        .font(font(F))
                        .hint_text(RichText::new("TYPE TO FILTER  [/]").color(c.dim).font(font(F)))
                        .desired_width(sw)
                        .margin(vec2(6.0, 4.0)),
                );
                if resp.changed() {
                    self.filter_dirty = true;
                }
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                let fav_btn = button(ui, "FAV ONLY", Btn::Toggle(self.fav_only), &c).on_hover_text("SHOW ONLY FAVORITES");
                if fav_btn.clicked() {
                    self.fav_only = !self.fav_only;
                    self.filter_dirty = true;
                    self.sfx(Sfx::Click);
                }
                if button(ui, sort_lbl, Btn::Normal, &c).on_hover_text("CYCLE SORT ORDER").clicked() {
                    self.lib.settings.sort = match self.lib.settings.sort {
                        SortBy::Title => SortBy::Year,
                        SortBy::Year => SortBy::Playtime,
                        SortBy::Playtime => SortBy::Recent,
                        SortBy::Recent => SortBy::Title,
                    };
                    self.touch();
                    self.sfx(Sfx::Click);
                }
                if button(ui, "HYPERSPACE", Btn::Primary, &c).on_hover_text("JUMP TO A RANDOM UNPLAYED OR FAVORITE TARGET [H]").clicked() {
                    self.hyperspace();
                }
            });
            ui.add_space(6.0);
            // column header
            let w = ui.available_width();
            let wide = w > 560.0;
            let (hr, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(hr, 0.0, alpha(c.primary, 0.08));
            p.text(pos2(hr.left() + 30.0, hr.center().y), Align2::LEFT_CENTER, "DESIGNATION", font(F), c.dim);
            let (yx, px) = cols(hr, wide);
            p.text(pos2(yx, hr.center().y), Align2::RIGHT_CENTER, "YEAR", font(F), c.dim);
            if wide {
                p.text(pos2(px, hr.center().y), Align2::RIGHT_CENTER, "FLIGHT TIME", font(F), c.dim);
            }
            hline(p, hr.left(), hr.right(), hr.bottom(), c.border);
            ui.add_space(2.0);

            let footer_h = 26.0;
            let list_h = ui.available_height() - footer_h;
            let n = self.filtered.len();
            let mut sa = egui::ScrollArea::vertical().id_salt("list").auto_shrink([false, false]).max_height(list_h);
            if self.scroll_to_sel {
                if let Some(idx) = self.selected.and_then(|s| self.filtered.iter().position(|x| *x == s)) {
                    let top = idx as f32 * ROW_H;
                    let bot = top + ROW_H;
                    let mut off = self.list_scroll;
                    if top < off {
                        off = top;
                    } else if bot > off + self.list_view_h {
                        off = bot - self.list_view_h;
                    }
                    if (off - self.list_scroll).abs() > 0.5 {
                        sa = sa.vertical_scroll_offset(off);
                    }
                }
                self.scroll_to_sel = false;
            }
            if n == 0 {
                let (er, _) = ui.allocate_exact_size(vec2(w, list_h), Sense::hover());
                let p = ui.painter();
                let msg = if self.lib.games.is_empty() {
                    vec!["MANIFEST EMPTY.", "", "ADD A SECTOR (ROOT DIRECTORY) IN THE LEFT PANEL", "OR A SINGLE EXECUTABLE WITH [+ TARGET] / [INS]."]
                } else {
                    vec!["NO TARGETS MATCH CURRENT FILTER.", "", "[ESC] CLEARS THE QUERY."]
                };
                for (i, l) in msg.iter().enumerate() {
                    p.text(pos2(er.center().x, er.top() + 80.0 + i as f32 * 24.0), Align2::CENTER_CENTER, *l, font(if i == 0 { FL } else { F }), if i == 0 { c.primary } else { c.dim });
                }
            } else {
                let ids = self.filtered.clone();
                let out = sa.show_rows(ui, ROW_H, n, |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for i in range {
                        let id = ids[i];
                        self.game_row(ui, id, i, wide, t);
                    }
                });
                self.list_scroll = out.state.offset.y;
                self.list_view_h = out.inner_rect.height();
            }
            // footer
            let (fr, _) = ui.allocate_exact_size(vec2(w, footer_h), Sense::hover());
            let p = ui.painter();
            hline(p, fr.left(), fr.right(), fr.top() + 2.0, c.border);
            let favs = self.lib.games.iter().filter(|g| g.favorite).count();
            let total_time: u64 = self.lib.games.iter().map(|g| g.playtime).sum();
            p.text(pos2(fr.left() + 4.0, fr.center().y + 2.0), Align2::LEFT_CENTER, format!("{:04} LISTED // {:04} TOTAL // {:03} PRIORITY", n, self.lib.games.len(), favs), font(F), c.dim);
            p.text(pos2(fr.right() - 4.0, fr.center().y + 2.0), Align2::RIGHT_CENTER, format!("FLEET FLIGHT TIME {}", fmt_hms(total_time)), font(F), c.dim);
        });
    }

    fn game_row(&mut self, ui: &mut Ui, id: u64, idx: usize, wide: bool, t: f64) {
        let c = self.c;
        let Some(g) = self.lib.game(id) else { return };
        let (title, year, est, fav, playtime, missing) = (g.title.clone(), g.year, g.year_estimated, g.favorite, g.playtime, g.missing);
        let active = self.is_active(id).is_some();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
        let sel = self.selected == Some(id);
        let p = ui.painter();
        if resp.hovered() {
            note_hover(resp.id);
        }
        if sel {
            p.rect_filled(rect, 0.0, c.primary);
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, alpha(c.primary, 0.16));
        } else if idx % 2 == 1 {
            p.rect_filled(rect, 0.0, alpha(c.primary, 0.035));
        }
        let fg = if sel { c.bg } else if missing { c.alert } else { c.text };
        let dimc = if sel { alpha(c.bg, 0.75) } else { c.dim };
        if fav {
            star(p, pos2(rect.left() + 13.0, rect.center().y), 7.0, true, if sel { c.bg } else { c.secondary });
        } else if resp.hovered() && !sel {
            star(p, pos2(rect.left() + 13.0, rect.center().y), 7.0, false, c.dim);
        }
        let (yx, px) = cols(rect, wide);
        let title_max = (if wide { px - 200.0 } else { yx - 70.0 }) - rect.left() - 30.0;
        let mut shown = title.clone();
        if missing {
            shown += "  [SIGNAL LOST]";
        }
        if active {
            shown = format!("{}  {}", if (t * 2.0).fract() < 0.5 { ">>" } else { "  " }, shown);
        }
        let shown = fit_text(ui, &shown, F, title_max);
        let tg = p.layout_no_wrap(shown, font(F), fg);
        let tw = tg.size().x;
        p.galley(pos2(rect.left() + 30.0, rect.center().y - tg.size().y / 2.0), tg, fg);
        let ys = match year {
            Some(y) => format!("{y}"),
            None => "----".into(),
        };
        dots(p, rect.left() + 36.0 + tw, yx - 50.0, rect.center().y + 4.0, if sel { alpha(c.bg, 0.5) } else { alpha(c.border, 0.7) });
        p.text(pos2(yx, rect.center().y), Align2::RIGHT_CENTER, ys, font(F), if year.is_none() || est { dimc } else { fg });
        if wide {
            let pt = if active {
                "IN FLIGHT".to_string()
            } else if playtime > 0 {
                fmt_hms(playtime)
            } else {
                "--:--:--".into()
            };
            p.text(pos2(px, rect.center().y), Align2::RIGHT_CENTER, pt, font(F), if playtime > 0 || active { fg } else { dimc });
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            self.select(id);
        }
        if resp.double_clicked() {
            self.launch(id);
        }
        resp.context_menu(|ui| {
            ui.set_min_width(220.0);
            self.selected = Some(id);
            if ui.button("LAUNCH / EXECUTE").clicked() {
                self.launch(id);
                ui.close_menu();
            }
            if ui.button(if fav { "CLEAR PRIORITY FLAG" } else { "FLAG AS PRIORITY (FAVORITE)" }).clicked() {
                self.toggle_fav(id);
                ui.close_menu();
            }
            if ui.button("EDIT INFO").clicked() {
                self.open_edit(id);
                ui.close_menu();
            }
            if ui.button("OPEN FOLDER").clicked() {
                if let Some(g) = self.lib.game(id) {
                    crate::platform::reveal(&g.exe.clone());
                }
                ui.close_menu();
            }
            ui.separator();
            if ui.button("REMOVE FROM LIST").clicked() {
                self.ask("REMOVE TARGET", format!("Remove \"{title}\" from the manifest?\nFiles on disk are NOT deleted."), Confirm::RemoveGame(id));
                ui.close_menu();
            }
            if ui.button("HIDE (IGNORE ON RESCAN)").clicked() {
                self.ask("HIDE TARGET", format!("Hide \"{title}\" and ignore its executable on future scans?"), Confirm::HideGame(id));
                ui.close_menu();
            }
        });
    }

    // ------------------------------------------------------------------ right
    fn right_panel(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let c = self.c;
        let grid = self.lib.settings.fx != Fx::Off;
        panel(ui.painter(), r, "TARGET TELEMETRY", &c, grid);
        let inner = Rect::from_min_max(r.min + vec2(14.0, 22.0), r.max - vec2(14.0, 14.0));
        let anim = self.lib.settings.fx == Fx::Full;
        let Some(g) = self.selected.and_then(|id| self.lib.game(id)).cloned() else {
            let p = ui.painter();
            let rad = (inner.width().min(inner.height()) * 0.28).min(150.0);
            let ctr = pos2(inner.center().x, inner.top() + rad + 40.0);
            fx::globe(p, ctr, rad, if anim { t as f32 * 0.25 } else { 0.6 }, 0.35, c.primary, alpha(c.primary, 0.12), true, 30, 30);
            p.text(pos2(inner.center().x, ctr.y + rad * 1.5 + 30.0), Align2::CENTER_CENTER, "NO TARGET LOCKED", font(FL), c.primary);
            p.text(pos2(inner.center().x, ctr.y + rad * 1.5 + 60.0), Align2::CENTER_CENTER, "SELECT A TARGET FROM THE MANIFEST", font(F), c.dim);
            return;
        };
        let active = self.is_active(g.id).map(|a| a.started.elapsed().as_secs());

        // ---- bottom action block (fixed)
        let launch_h = 64.0;
        let row_h = 30.0;
        let actions_top = inner.bottom() - launch_h - row_h - 10.0;
        let launch_r = Rect::from_min_size(pos2(inner.left(), actions_top), vec2(inner.width(), launch_h));
        let (lbl, style) = if let Some(s) = active {
            (format!("IN FLIGHT  {}", fmt_hms(s)), Btn::Toggle(true))
        } else if g.missing {
            ("SIGNAL LOST".to_string(), Btn::Danger)
        } else {
            ("[ LAUNCH / EXECUTE ]".to_string(), Btn::Primary)
        };
        let lresp = button_at(ui, launch_r, &lbl, FXL, style, &c, active.is_none());
        if anim && active.is_none() && !g.missing {
            // marching border highlight
            let k = (t * 0.6).fract() as f32;
            let per = 2.0 * (launch_r.width() + launch_r.height());
            let d = k * per;
            let pt = |d: f32| -> egui::Pos2 {
                let (w, h) = (launch_r.width(), launch_r.height());
                let d = d.rem_euclid(per);
                if d < w {
                    pos2(launch_r.left() + d, launch_r.top())
                } else if d < w + h {
                    pos2(launch_r.right(), launch_r.top() + d - w)
                } else if d < 2.0 * w + h {
                    pos2(launch_r.right() - (d - w - h), launch_r.bottom())
                } else {
                    pos2(launch_r.left(), launch_r.bottom() - (d - 2.0 * w - h))
                }
            };
            for i in 0..18 {
                let a = pt(d - i as f32 * 4.0);
                ui.painter().rect_filled(Rect::from_center_size(a, vec2(4.0, 4.0)), 0.0, alpha(c.text, 1.0 - i as f32 / 18.0));
            }
        }
        if lresp.clicked() {
            self.launch(g.id);
        }
        let bw = (inner.width() - 3.0 * 6.0) / 4.0;
        let by = launch_r.bottom() + 10.0;
        let b = |i: usize| Rect::from_min_size(pos2(inner.left() + i as f32 * (bw + 6.0), by), vec2(bw, row_h));
        if button_at(ui, b(0), "EDIT", F, Btn::Normal, &c, true).on_hover_text("EDIT INFO [E]").clicked() {
            self.sfx(Sfx::Click);
            self.open_edit(g.id);
        }
        let fav_r = b(1);
        if button_at(ui, fav_r, if g.favorite { "UNSTAR" } else { "STAR" }, F, Btn::Toggle(g.favorite), &c, true).on_hover_text("TOGGLE FAVORITE [F]").clicked() {
            self.toggle_fav(g.id);
        }
        if button_at(ui, b(2), "REMOVE", F, Btn::Danger, &c, true).on_hover_text("REMOVE FROM LIST [DEL]").clicked() {
            self.ask("REMOVE TARGET", format!("Remove \"{}\" from the manifest?\nFiles on disk are NOT deleted.", g.title), Confirm::RemoveGame(g.id));
        }
        if button_at(ui, b(3), "HIDE", F, Btn::Ghost, &c, true).on_hover_text("HIDE AND IGNORE ON FUTURE SCANS [SHIFT+DEL]").clicked() {
            self.ask("HIDE TARGET", format!("Hide \"{}\" and ignore its executable on future scans?\n(Restore it later from CONFIG > IGNORE LIST.)", g.title), Confirm::HideGame(g.id));
        }

        // ---- upper scrolling block
        let upper = Rect::from_min_max(inner.min, pos2(inner.right(), actions_top - 10.0));
        ui.scope_builder(UiBuilder::new().max_rect(upper), |ui| {
            egui::ScrollArea::vertical().id_salt("tele").auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width();
                let cover_h = (w * 0.5).min(upper.height() * 0.42).max(110.0);
                let (cr, _) = ui.allocate_exact_size(vec2(w, cover_h), Sense::hover());
                self.draw_cover(ui, cr, &g, t);
                ui.add_space(10.0);
                ui.add(egui::Label::new(RichText::new(&g.title).font(font(FXL)).color(c.primary)).wrap());
                ui.add_space(2.0);
                let sector = match g.folder {
                    Some(f) => self.lib.folder(f).map(|f| f.name.to_uppercase()).unwrap_or_else(|| "?".into()),
                    None => "MANUAL ENTRY".into(),
                };
                let status = if let Some(s) = active {
                    (format!("IN FLIGHT {}", fmt_hms(s)), c.secondary)
                } else if g.missing {
                    ("SIGNAL LOST".into(), c.alert)
                } else {
                    ("READY FOR LAUNCH".into(), c.primary)
                };
                let year = match (g.year, g.year_estimated) {
                    (Some(y), false) => format!("{y}"),
                    (Some(y), true) => format!("~{y} (EST.)"),
                    _ => "UNKNOWN".into(),
                };
                let items = [
                    ("RELEASE YEAR", year, c.text),
                    ("FLIGHT TIME", fmt_hms(g.playtime + active.unwrap_or(0)), c.text),
                    ("LAUNCH COUNT", format!("{:04}", g.launches), c.text),
                    ("LAST CONTACT", g.last_played.map(fmt_date).unwrap_or_else(|| "NEVER".into()), c.text),
                    ("SECTOR", sector, c.text),
                    ("STATUS", status.0, status.1),
                ];
                for (l, v, col) in items {
                    let (lr, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                    let v = fit_text(ui, &v, F, w * 0.62);
                    leader_line(ui.painter(), lr, l, &v, &c, col);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    label(ui, "EXECUTABLE PATH", c.dim);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "OPEN DIR", Btn::Normal, &c).on_hover_text("OPEN FOLDER IN EXPLORER [O]").clicked() {
                            self.sfx(Sfx::Click);
                            crate::platform::reveal(&g.exe);
                        }
                    });
                });
                egui::Frame::new().fill(alpha(c.primary, 0.06)).stroke(Stroke::new(1.0, c.border)).inner_margin(6.0).show(ui, |ui| {
                    ui.set_width(w - 14.0);
                    ui.add(egui::Label::new(RichText::new(&g.exe).font(font(F)).color(c.text)).wrap());
                });
                if !g.args.trim().is_empty() {
                    ui.add_space(6.0);
                    label(ui, "LAUNCH ARGUMENTS", c.dim);
                    ui.add(egui::Label::new(RichText::new(&g.args).font(font(F)).color(c.secondary)).wrap());
                }
                if !g.pre_launch.trim().is_empty() {
                    ui.add_space(6.0);
                    label(ui, "PRE-LAUNCH SCRIPT", c.dim);
                    ui.add(egui::Label::new(RichText::new(&g.pre_launch).font(font(F)).color(c.secondary)).wrap());
                }
            });
        });
    }

    fn draw_cover(&mut self, ui: &mut Ui, r: Rect, g: &Game, t: f64) {
        let c = self.c;
        let tex = self.cover_tex(ui.ctx(), g);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, lerp(c.bg, c.primary, 0.03));
        if let Some(tex) = tex {
            // cover-fit crop
            let ts = tex.size_vec2();
            let ra = r.width() / r.height();
            let ta = ts.x / ts.y;
            let uv = if ta > ra {
                let w = ra / ta;
                Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
            } else {
                let h = ta / ra;
                Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
            };
            p.image(tex.id(), r, uv, egui::Color32::WHITE);
        } else {
            let seed = fx::hash(&g.title);
            let rad = r.height() * 0.32;
            let ox = ((seed % 40) as f32 / 100.0 - 0.2) * r.width() * 0.4;
            let ctr = pos2(r.center().x + ox, r.center().y + 4.0);
            let anim = self.lib.settings.fx == Fx::Full;
            let rot = if anim { t as f32 * 0.22 } else { 0.0 } + (seed % 628) as f32 / 100.0;
            let tilt = 0.25 + ((seed >> 8) % 50) as f32 / 100.0;
            let ring = (seed >> 16) % 3 != 0;
            // star field
            let mut s = seed;
            for _ in 0..40 {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let x = r.left() + ((s >> 33) % 1000) as f32 / 1000.0 * r.width();
                let y = r.top() + ((s >> 13) % 1000) as f32 / 1000.0 * r.height();
                let tw = if anim { ((t * 2.0 + (s % 97) as f64 * 0.1).sin() * 0.5 + 0.5) as f32 } else { 0.6 };
                p.rect_filled(Rect::from_min_size(pos2(x.round(), y.round()), vec2(2.0, 2.0)), 0.0, alpha(c.text, 0.15 + 0.4 * tw));
            }
            fx::globe(&p, ctr, rad, rot, tilt, c.primary, alpha(c.primary, 0.1), ring, 20 + ((seed >> 20) % 3) as i32 * 10, 30);
            // moon
            let ma = rot * 0.7;
            let mpos = ctr + vec2(ma.cos() * rad * 2.3, ma.sin() * rad * 0.6);
            if r.contains(mpos) {
                fx::globe(&p, mpos, rad * 0.16, rot * 2.0, 0.3, c.secondary, egui::Color32::TRANSPARENT, false, 45, 45);
            }
            p.text(r.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, "VISUAL // NO IMAGE DATA", font(F), c.dim);
            p.text(r.right_bottom() - vec2(8.0, 6.0), Align2::RIGHT_BOTTOM, format!("DESIG. S86-{:04X}", (seed & 0xFFFF) as u16), font(F), c.dim);
        }
        // frame + crosshair corners
        let pp = ui.painter();
        pp.rect_stroke(r, 0.0, Stroke::new(1.0, c.border), StrokeKind::Inside);
        for (corner, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
            let o = corner + vec2(14.0 * dx, 14.0 * dy);
            pp.line_segment([o - vec2(6.0, 0.0), o + vec2(6.0, 0.0)], Stroke::new(1.0, c.primary));
            pp.line_segment([o - vec2(0.0, 6.0), o + vec2(0.0, 6.0)], Stroke::new(1.0, c.primary));
        }
    }

    pub fn cover_tex(&mut self, ctx: &Context, g: &Game) -> Option<TextureHandle> {
        let path = g.cover.as_ref()?;
        let dither = self.lib.settings.dither_covers;
        let pal = active_palette(&self.lib.settings);
        let key = fx::hash(&format!("{path}|{dither}|{:?}|{:?}|{:?}|{:?}", pal.primary, pal.secondary, pal.background, pal.text));
        if let Some(cc) = self.covers.get(&g.id) {
            if cc.key == key {
                return cc.tex.clone();
            }
        }
        let tex = image::open(path).ok().map(|img| {
            let c = self.c;
            let ci = if dither { dither_image(&img, &c) } else {
                let img = img.thumbnail(900, 900).to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
            };
            ctx.load_texture(format!("cover-{}", g.id), ci, if dither { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR })
        });
        if tex.is_none() {
            self.log_err(format!("COVER IMAGE UNREADABLE: {path}"));
        }
        self.covers.insert(g.id, CoverCache { key, tex: tex.clone() });
        tex
    }

    // ------------------------------------------------------------------ status bar
    fn status_bar(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let c = self.c;
        let p = ui.painter().clone();
        hline(&p, r.left(), r.right(), r.top(), c.border);
        // right: telemetry widget
        let mut x = r.right();
        let clock = {
            let ts = now() + crate::platform::utc_offset_secs();
            let sod = ts.rem_euclid(86400);
            format!("LOCAL {:02}:{:02}:{:02}", sod / 3600, (sod / 60) % 60, sod % 60)
        };
        let g = p.layout_no_wrap(clock, font(F), c.text);
        x -= g.size().x;
        p.galley(pos2(x, r.center().y - g.size().y / 2.0 + 2.0), g, c.text);
        x -= 24.0;
        let mem_txt = format!("{:>3.0}% {:.1}/{:.1}G", self.tele.mem * 100.0, self.tele.mem_used as f64 / 1073741824.0, self.tele.mem_total as f64 / 1073741824.0);
        let mg = p.layout_no_wrap(mem_txt, font(F), c.text);
        x -= mg.size().x;
        p.galley(pos2(x, r.center().y - mg.size().y / 2.0 + 2.0), mg, c.text);
        x -= 96.0;
        let memcol = if self.tele.mem > 0.9 { c.alert } else { c.secondary };
        meter(&p, Rect::from_min_size(pos2(x, r.center().y - 6.0), vec2(88.0, 16.0)), self.tele.mem, &c, memcol);
        x -= 8.0;
        p.text(pos2(x, r.center().y + 2.0), Align2::RIGHT_CENTER, "LIFE SUPPORT", font(F), c.dim);
        x -= text_size(ui, "LIFE SUPPORT", F).x + 20.0;
        let cg = p.layout_no_wrap(format!("{:>3.0}%", self.tele.cpu * 100.0), font(F), c.text);
        x -= cg.size().x;
        p.galley(pos2(x, r.center().y - cg.size().y / 2.0 + 2.0), cg, c.text);
        x -= 96.0;
        let cpucol = if self.tele.cpu > 0.9 { c.alert } else { c.primary };
        meter(&p, Rect::from_min_size(pos2(x, r.center().y - 6.0), vec2(88.0, 16.0)), self.tele.cpu, &c, cpucol);
        x -= 8.0;
        p.text(pos2(x, r.center().y + 2.0), Align2::RIGHT_CENTER, "CORE LOAD", font(F), c.dim);
        x -= text_size(ui, "CORE LOAD", F).x + 20.0;

        // left: transient message or key hints
        let latest = self.status.back().filter(|(_, at, _)| t - at < 8.0).cloned();
        let left_w = x - r.left() - 10.0;
        let (txt, col) = match latest {
            Some((m, at, err)) => {
                let typed = (((t - at) * 90.0) as usize).min(m.chars().count());
                let s: String = m.chars().take(typed).collect();
                let cursor = if (t * 2.0).fract() < 0.5 { "_" } else { " " };
                (format!("> {s}{cursor}"), if err { c.alert } else { c.primary })
            }
            None => {
                let s = if !self.scanning.is_empty() {
                    let (_, m) = self.scanning.iter().next().unwrap();
                    format!("> {m}")
                } else {
                    "UP/DN SELECT  ENTER EXECUTE  F STAR  / SEARCH  E EDIT  H HYPERSPACE  L/R SECTOR  F1 HELP".to_string()
                };
                (s, c.dim)
            }
        };
        let txt = fit_text(ui, &txt, F, left_w);
        p.text(pos2(r.left() + 2.0, r.center().y + 2.0), Align2::LEFT_CENTER, txt, font(F), col);
    }

    // ------------------------------------------------------------------ boot
    pub fn draw_boot(&mut self, ctx: &Context, t: f64) {
        let c = self.c;
        let screen = ctx.screen_rect();
        let (start, done_at) = {
            let b = self.boot.as_mut().unwrap();
            if b.start < 0.0 {
                b.start = t;
            }
            (b.start, b.done_at)
        };
        if self.boot.as_ref().unwrap().lines.is_empty() {
            let lines = self.boot_lines(screen);
            self.boot.as_mut().unwrap().lines = lines;
            self.sfx(Sfx::Boot);
        }
        let e = t - start;
        let lines = self.boot.as_ref().unwrap().lines.clone();
        let line_dt = 0.2;
        let bar_start = lines.len() as f64 * line_dt + 0.2;
        let bar_end = bar_start + 0.7;
        let skip = ctx.input(|i| i.events.iter().any(|ev| matches!(ev, egui::Event::Key { pressed: true, .. })) || i.pointer.any_click());

        if let Some(d) = done_at {
            // CRT power-on reveal of the main UI
            let k = ((t - d) / 0.35) as f32;
            if k >= 1.0 {
                self.boot = None;
                self.draw_main(ctx, t);
                return;
            }
            self.draw_main(ctx, t);
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("s86-boot-reveal")));
            let h = screen.height() * k.powf(0.7) * 0.5;
            let cy = screen.center().y;
            p.rect_filled(Rect::from_min_max(screen.min, pos2(screen.right(), cy - h)), 0.0, c.bg);
            p.rect_filled(Rect::from_min_max(pos2(screen.left(), cy + h), screen.max), 0.0, c.bg);
            p.line_segment([pos2(screen.left(), cy - h), pos2(screen.right(), cy - h)], Stroke::new(2.0, c.text));
            p.line_segment([pos2(screen.left(), cy + h), pos2(screen.right(), cy + h)], Stroke::new(2.0, c.text));
            return;
        }
        if skip || e > bar_end + 0.35 {
            self.boot.as_mut().unwrap().done_at = Some(t);
            self.sfx(crate::sound::Sfx::Confirm);
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.bg)).show(ctx, |ui| {
            let p = ui.painter();
            let x0 = screen.left() + 60.0;
            let mut y = screen.top() + 60.0;
            let val_x = x0 + 520.0;
            for (i, (l, v)) in lines.iter().enumerate() {
                let lt = e - i as f64 * line_dt;
                if lt < 0.0 {
                    break;
                }
                let n = l.chars().count();
                let typed = ((lt * 140.0) as usize).min(n);
                let s: String = l.chars().take(typed).collect();
                let colr = if i == 0 || l.starts_with(">>") { c.primary } else { c.text };
                let g = p.layout_no_wrap(s, font(F), colr);
                let lw = g.size().x;
                p.galley(pos2(x0, y), g, colr);
                if typed == n && !v.is_empty() {
                    let k = (((lt - n as f64 / 140.0) / 0.12).clamp(0.0, 1.0)) as f32;
                    let x_end = x0 + lw + 6.0 + (val_x - 14.0 - x0 - lw - 6.0) * k;
                    dots(p, x0 + lw + 6.0, x_end, y + 12.0, c.dim);
                    if k >= 1.0 {
                        p.text(pos2(val_x, y), Align2::LEFT_TOP, v, font(F), c.primary);
                    }
                }
                y += 24.0;
            }
            // cursor
            if (t * 2.5).fract() < 0.5 {
                p.rect_filled(Rect::from_min_size(pos2(x0, y + 4.0), vec2(12.0, 16.0)), 0.0, c.primary);
            }
            // progress bar
            if e > bar_start {
                let k = ((e - bar_start) / (bar_end - bar_start)).clamp(0.0, 1.0) as f32;
                let by = y + 40.0;
                p.text(pos2(x0, by), Align2::LEFT_TOP, "PLEASE WAIT", font(FXL), c.primary);
                let br = Rect::from_min_size(pos2(x0, by + 44.0), vec2(420.0, 30.0));
                meter(p, br, k, &c, c.primary);
                p.text(pos2(br.right() + 14.0, br.center().y), Align2::LEFT_CENTER, format!("{:>3}%", (k * 100.0) as u32), font(FL), c.primary);
                p.text(pos2(x0, br.bottom() + 10.0), Align2::LEFT_TOP, "ALIGNING ORBITAL TELEMETRY", font(F), c.dim);
            }
            // big planet + logo
            let rad = (screen.height() * 0.2).min(screen.width() * 0.13);
            let ctr = pos2(screen.right() - screen.width() * 0.25, screen.center().y - rad * 0.3);
            fx::globe(p, ctr, rad, e as f32 * 0.5, 0.42, c.primary, alpha(c.primary, 0.1), true, 20, 20);
            p.text(pos2(ctr.x, ctr.y + rad * 1.4 + 20.0), Align2::CENTER_TOP, "SATURN 86", font(64.0), c.primary);
            p.text(pos2(ctr.x, ctr.y + rad * 1.4 + 96.0), Align2::CENTER_TOP, "MAINFRAME TERMINAL // OFFLINE LAUNCH SYSTEM", font(F), c.dim);
            p.text(pos2(screen.right() - 30.0, screen.bottom() - 24.0), Align2::RIGHT_BOTTOM, "PRESS ANY KEY TO SKIP", font(F), if (t * 1.5).fract() < 0.6 { c.dim } else { alpha(c.dim, 0.3) });
        });
    }
}

fn cols(r: Rect, wide: bool) -> (f32, f32) {
    if wide {
        (r.right() - 150.0, r.right() - 10.0)
    } else {
        (r.right() - 10.0, r.right())
    }
}

fn p_label(ui: &mut Ui, s: &str, c: &crate::theme::Colors) {
    ui.label(RichText::new(s).font(font(F)).color(c.primary));
}

/// Ordered (Bayer 4x4) dither into a 4-tone ramp from the active palette.
pub fn dither_image(img: &image::DynamicImage, c: &crate::theme::Colors) -> egui::ColorImage {
    let w = 260u32;
    let h = ((img.height() as f32 / img.width().max(1) as f32) * w as f32).max(1.0) as u32;
    let small = img.resize_exact(w, h, image::imageops::FilterType::Triangle).to_luma8();
    let ramp = [c.bg, lerp(c.bg, c.secondary, 0.7), c.primary, lerp(c.primary, c.text, 0.6)];
    let bayer = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let l = small.get_pixel(x, y)[0] as f32 / 255.0;
            let v = l * 3.0;
            let base = v.floor();
            let frac = v - base;
            let thr = (bayer[(y % 4) as usize][(x % 4) as usize] + 0.5) / 16.0;
            let idx = (base as usize + (frac > thr) as usize).min(3);
            // for light themes invert ramp so dark pixels use the ink colors
            let col = if c.dark { ramp[idx] } else { ramp[3 - idx] };
            px.push(col);
        }
    }
    egui::ColorImage { size: [w as usize, h as usize], pixels: px }
}
