#![cfg_attr(windows, windows_subsystem = "windows")]
//! SATURN 86 — retro-futuristic offline game launcher.

mod app;
mod data;
mod dialogs;
mod fx;
mod platform;
mod scanner;
mod session;
mod sound;
mod theme;
mod view;
mod widgets;

use std::sync::Arc;

static EMBEDDED_FONT: &[u8] = include_bytes!("../assets/minecraft.ttf");

/// Load the terminal font: `font\*.ttf|otf` next to the executable overrides the embedded one.
pub fn install_fonts(ctx: &egui::Context) {
    let mut bytes: Option<Vec<u8>> = None;
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("font"))) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut files: Vec<_> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf")).unwrap_or(false))
                .collect();
            files.sort();
            if let Some(f) = files.first() {
                bytes = std::fs::read(f).ok();
            }
        }
    }
    let data = match bytes {
        Some(b) => egui::FontData::from_owned(b),
        None => egui::FontData::from_static(EMBEDDED_FONT),
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("terminal".into(), Arc::new(data));
    for fam in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
        fonts.families.entry(fam).or_default().insert(0, "terminal".into());
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        use egui::{FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Small, FontId::monospace(16.0)),
            (TextStyle::Body, FontId::monospace(16.0)),
            (TextStyle::Button, FontId::monospace(16.0)),
            (TextStyle::Monospace, FontId::monospace(16.0)),
            (TextStyle::Heading, FontId::monospace(32.0)),
        ]
        .into();
    });
}

fn main() -> eframe::Result<()> {
    let store = data::Store::new();
    let (lib, err) = store.load();

    let icon = image::load_from_memory(include_bytes!("../assets/icon64.png")).ok().map(|i| {
        let i = i.to_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });

    let mut vp = egui::ViewportBuilder::default()
        .with_title("SATURN 86")
        .with_app_id("saturn86")
        .with_decorations(false)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_min_inner_size([1024.0, 640.0]);
    if std::env::var("S86_WINDOWED").is_ok() {
        let w: f32 = std::env::var("S86_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1920.0);
        let h: f32 = std::env::var("S86_H").ok().and_then(|v| v.parse().ok()).unwrap_or(1080.0);
        vp = vp.with_inner_size([w, h]).with_position([0.0, 0.0]);
    } else if lib.settings.cover_taskbar {
        vp = vp.with_fullscreen(true);
    } else {
        vp = vp.with_maximized(true);
    }
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }
    let options = eframe::NativeOptions { viewport: vp, vsync: true, centered: false, ..Default::default() };
    eframe::run_native("SATURN 86", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, store, lib, err)))))
}
