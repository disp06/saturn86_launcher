//! Color palettes, presets and egui style application.

use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

/// A user-editable color scheme. Colors are stored as `#RRGGBB` hex.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub name: String,
    #[serde(default)]
    pub mode: Mode,
    pub primary: Hex,
    pub secondary: Hex,
    pub background: Hex,
    pub border: Hex,
    pub text: Hex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hex(pub [u8; 3]);

impl Hex {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Hex([r, g, b])
    }
    pub fn c(self) -> Color32 {
        Color32::from_rgb(self.0[0], self.0[1], self.0[2])
    }
    pub fn to_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0[0], self.0[1], self.0[2])
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Hex([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
    }
}

impl Serialize for Hex {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Hex::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("bad color {s}")))
    }
}

fn p(name: &str, mode: Mode, pr: Hex, se: Hex, bg: Hex, bo: Hex, tx: Hex) -> Palette {
    Palette { name: name.into(), mode, primary: pr, secondary: se, background: bg, border: bo, text: tx }
}

pub fn builtin_presets() -> Vec<Palette> {
    use Mode::*;
    vec![
        p("NOSTROMO GREEN", Dark, Hex::new(0x33, 0xFF, 0x66), Hex::new(0x1A, 0xA8, 0x45), Hex::new(0x03, 0x0A, 0x05), Hex::new(0x1E, 0x7A, 0x38), Hex::new(0xB8, 0xFF, 0xC8)),
        p("SATURN AMBER", Dark, Hex::new(0xFF, 0xB0, 0x00), Hex::new(0xD0, 0x70, 0x00), Hex::new(0x0C, 0x07, 0x00), Hex::new(0x8A, 0x55, 0x00), Hex::new(0xFF, 0xD9, 0x8E)),
        p("DEEP VOID", Dark, Hex::new(0x3D, 0xE0, 0xFF), Hex::new(0x1E, 0x8C, 0xA8), Hex::new(0x02, 0x06, 0x0C), Hex::new(0x1B, 0x5A, 0x72), Hex::new(0xC4, 0xF4, 0xFF)),
        p("SULACO OLIVE", Dark, Hex::new(0xE6, 0xE0, 0x4A), Hex::new(0x9A, 0xA3, 0x2C), Hex::new(0x0B, 0x0D, 0x03), Hex::new(0x5F, 0x66, 0x20), Hex::new(0xF2, 0xEF, 0xB4)),
        p("RED ALERT", Dark, Hex::new(0xFF, 0x4A, 0x3D), Hex::new(0xC0, 0x7A, 0x20), Hex::new(0x0E, 0x03, 0x03), Hex::new(0x80, 0x22, 0x1C), Hex::new(0xFF, 0xC9, 0xC0)),
        p("ORBITAL DAYLIGHT", Light, Hex::new(0x0F, 0x4C, 0x4A), Hex::new(0xC2, 0x5A, 0x12), Hex::new(0xE4, 0xE8, 0xE6), Hex::new(0x5E, 0x72, 0x6F), Hex::new(0x12, 0x22, 0x20)),
        p("PAPER TERMINAL", Light, Hex::new(0x2B, 0x24, 0x18), Hex::new(0x8A, 0x5A, 0x1B), Hex::new(0xEE, 0xE7, 0xD3), Hex::new(0x6B, 0x5F, 0x48), Hex::new(0x2B, 0x24, 0x18)),
        p("LAB WHITE", Light, Hex::new(0x00, 0x00, 0x00), Hex::new(0x1F, 0x5F, 0xD0), Hex::new(0xF5, 0xF6, 0xF7), Hex::new(0x30, 0x30, 0x30), Hex::new(0x10, 0x10, 0x10)),
    ]
}

/// Fully resolved colors used by the renderer (derived from a Palette).
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub primary: Color32,
    pub secondary: Color32,
    pub bg: Color32,
    pub border: Color32,
    pub text: Color32,
    /// Slightly lifted background for panels.
    pub panel: Color32,
    /// Muted text.
    pub dim: Color32,
    pub alert: Color32,
    pub dark: bool,
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Translucent color with gamma-space premultiplication (egui's own helper premultiplies in linear
/// space, which makes low alphas much brighter than intended).
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let m = |x: u8| (x as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(m(c.r()), m(c.g()), m(c.b()), (a * 255.0).round() as u8)
}

impl Colors {
    pub fn from_palette(p: &Palette) -> Self {
        let bg = p.background.c();
        let primary = p.primary.c();
        let text = p.text.c();
        let dark = p.mode == Mode::Dark;
        Colors {
            primary,
            secondary: p.secondary.c(),
            bg,
            border: p.border.c(),
            text,
            panel: lerp(bg, primary, if dark { 0.035 } else { 0.03 }),
            dim: lerp(bg, text, 0.52),
            alert: if dark { Color32::from_rgb(0xFF, 0x55, 0x44) } else { Color32::from_rgb(0xC0, 0x1E, 0x10) },
            dark,
        }
    }
}

/// Apply palette to egui visuals so built-in widgets (text edits, scrollbars, color pickers) match.
pub fn apply(ctx: &egui::Context, c: &Colors) {
    use egui::{style::*, CornerRadius, Stroke};
    // Pin egui's theme so the OS light/dark setting can't swap in a different style.
    ctx.set_theme(if c.dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if c.dark { Visuals::dark() } else { Visuals::light() };
    v.override_text_color = Some(c.text);
    v.panel_fill = c.bg;
    v.window_fill = c.panel;
    v.extreme_bg_color = lerp(c.bg, c.primary, 0.07);
    v.faint_bg_color = lerp(c.bg, c.primary, 0.05);
    v.code_bg_color = c.panel;
    v.window_stroke = Stroke::new(2.0, c.border);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.selection.bg_fill = alpha(c.primary, 0.45);
    v.selection.stroke = Stroke::new(1.0, c.bg);
    v.hyperlink_color = c.secondary;
    v.text_cursor.stroke = Stroke::new(8.0, c.primary);
    v.text_cursor.blink = true;
    v.text_cursor.on_duration = 0.5;
    v.text_cursor.off_duration = 0.5;
    v.striped = false;
    v.handle_shape = HandleShape::Rect { aspect_ratio: 0.6 };
    let w = |bg: Color32, stroke: Color32, fg: Color32| WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: CornerRadius::ZERO,
        fg_stroke: Stroke::new(1.5, fg),
        expansion: 0.0,
    };
    v.widgets.noninteractive = w(c.panel, c.border, c.text);
    v.widgets.inactive = w(lerp(c.bg, c.primary, 0.06), c.border, c.text);
    v.widgets.hovered = w(lerp(c.bg, c.primary, 0.2), c.primary, c.primary);
    v.widgets.active = w(c.primary, c.primary, c.bg);
    v.widgets.open = w(lerp(c.bg, c.primary, 0.15), c.primary, c.primary);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.spacing.scroll = ScrollStyle {
            bar_width: 10.0,
            floating: false,
            handle_min_length: 24.0,
            ..ScrollStyle::solid()
        };
        s.interaction.tooltip_delay = 0.4;
        s.animation_time = 0.0;
    });
}
