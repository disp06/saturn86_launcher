//! Terminal-style drawing primitives and custom widgets.

use crate::theme::{alpha, lerp, Colors};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

pub const F: f32 = 16.0; // base font size (pixel font is 8px tall -> 2x)
pub const FL: f32 = 24.0;
pub const FXL: f32 = 32.0;

pub fn font(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn text_size(ui: &Ui, text: &str, size: f32) -> Vec2 {
    ui.fonts(|f| f.layout_no_wrap(text.to_string(), font(size), Color32::WHITE).size())
}

/// Bordered panel with a title tab cut into the top edge and corner brackets.
pub fn panel(p: &Painter, rect: Rect, title: &str, c: &Colors, grid: bool) {
    p.rect_filled(rect, 0.0, c.panel);
    if grid {
        crt_grid(p, rect.shrink(4.0), c);
    }
    let s1 = Stroke::new(1.0, c.border);
    p.rect_stroke(rect, 0.0, s1, StrokeKind::Inside);
    p.rect_stroke(rect.shrink(3.0), 0.0, Stroke::new(1.0, alpha(c.border, 0.45)), StrokeKind::Inside);
    // corner brackets
    let k = 12.0;
    let s2 = Stroke::new(2.0, c.primary);
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.left_bottom(), 1.0, -1.0),
        (rect.right_bottom(), -1.0, -1.0),
    ] {
        let o = corner + vec2(dx, dy);
        p.line_segment([o, o + vec2(k * dx, 0.0)], s2);
        p.line_segment([o, o + vec2(0.0, k * dy)], s2);
    }
    if !title.is_empty() {
        let galley = p.layout_no_wrap(title.to_string(), font(F), c.bg);
        let w = galley.size().x + 16.0;
        let tab = Rect::from_min_size(rect.left_top() + vec2(22.0, -10.0), vec2(w, 20.0));
        p.rect_filled(tab, 0.0, c.primary);
        p.galley(pos2(tab.left() + 8.0, tab.center().y - galley.size().y / 2.0), galley, c.bg);
        // little ticks after the tab
        for i in 0..3 {
            let x = tab.right() + 6.0 + i as f32 * 6.0;
            p.rect_filled(Rect::from_min_size(pos2(x, tab.top() + 6.0), vec2(3.0, 8.0)), 0.0, alpha(c.primary, 0.7 - i as f32 * 0.2));
        }
    }
}

pub fn crt_grid(p: &Painter, rect: Rect, c: &Colors) {
    let step = 24.0;
    let col = alpha(c.primary, if c.dark { 0.09 } else { 0.10 });
    let mut x = rect.left() + step;
    while x < rect.right() {
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, col));
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() {
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, col));
        y += step;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Normal,
    Primary,
    Danger,
    Toggle(bool),
    Ghost,
}

thread_local! {
    static HOVER: std::cell::Cell<Option<egui::Id>> = const { std::cell::Cell::new(None) };
}

/// Record the interactive element under the pointer this frame (for hover sounds).
pub fn note_hover(id: egui::Id) {
    HOVER.with(|h| h.set(Some(id)));
}
pub fn take_hover() -> Option<egui::Id> {
    HOVER.with(|h| h.take())
}

/// Draw a terminal button into an allocated rect.
pub fn paint_button(p: &Painter, rect: Rect, resp: &Response, text: &str, size: f32, style: Btn, c: &Colors, enabled: bool) {
    let hovered = resp.hovered() && enabled;
    if hovered {
        note_hover(resp.id);
    }
    let pressed = resp.is_pointer_button_down_on() && enabled;
    let (accent, fill_base) = match style {
        Btn::Danger => (c.alert, c.panel),
        Btn::Primary => (c.primary, lerp(c.bg, c.primary, 0.12)),
        Btn::Toggle(true) => (c.primary, c.primary),
        Btn::Ghost => (c.dim, c.panel),
        _ => (c.primary, c.panel),
    };
    let accent = if enabled { accent } else { c.dim };
    let (fill, fg) = if pressed || (matches!(style, Btn::Toggle(true))) {
        (accent, c.bg)
    } else if hovered {
        (lerp(c.bg, accent, 0.28), accent)
    } else {
        (fill_base, if matches!(style, Btn::Ghost) { c.text } else { accent })
    };
    p.rect_filled(rect, 0.0, fill);
    p.rect_stroke(rect, 0.0, Stroke::new(if hovered { 2.0 } else { 1.0 }, if hovered { accent } else { lerp(c.border, accent, 0.4) }), StrokeKind::Inside);
    if hovered && !pressed {
        // bracket markers
        let y = rect.center().y;
        p.text(pos2(rect.left() + 4.0, y), Align2::LEFT_CENTER, ">", font(F), accent);
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, font(size), fg);
}

pub fn button_sized(ui: &mut Ui, text: &str, size: Vec2, fsize: f32, style: Btn, c: &Colors) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        paint_button(ui.painter(), rect, &resp, text, fsize, style, c, true);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn button(ui: &mut Ui, text: &str, style: Btn, c: &Colors) -> Response {
    let ts = text_size(ui, text, F);
    button_sized(ui, text, vec2(ts.x + 26.0, 26.0), F, style, c)
}

pub fn button_at(ui: &mut Ui, rect: Rect, text: &str, fsize: f32, style: Btn, c: &Colors, enabled: bool) -> Response {
    let id = ui.id().with(("btn", text, rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    paint_button(ui.painter(), rect, &resp, text, fsize, style, c, enabled);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// "LABEL ........ VALUE" line.
pub fn leader_line(p: &Painter, rect: Rect, label: &str, value: &str, c: &Colors, vcol: Color32) {
    let lg = p.layout_no_wrap(label.to_string(), font(F), c.dim);
    let vg = p.layout_no_wrap(value.to_string(), font(F), vcol);
    let y = rect.center().y;
    let lw = lg.size().x;
    let vw = vg.size().x;
    p.galley(pos2(rect.left(), y - lg.size().y / 2.0), lg, c.dim);
    p.galley(pos2(rect.right() - vw, y - vg.size().y / 2.0), vg, vcol);
    dots(p, rect.left() + lw + 8.0, rect.right() - vw - 8.0, y + 4.0, c.border);
}

pub fn dots(p: &Painter, x0: f32, x1: f32, y: f32, col: Color32) {
    let mut x = x0;
    while x < x1 {
        p.rect_filled(Rect::from_min_size(pos2(x.round(), y.round()), vec2(2.0, 2.0)), 0.0, col);
        x += 6.0;
    }
}

/// Five-point star (font has no ★ glyph).
pub fn star(p: &Painter, center: Pos2, r: f32, filled: bool, col: Color32) {
    let mut pts = vec![];
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rr = if i % 2 == 0 { r } else { r * 0.45 };
        pts.push(center + vec2(a.cos() * rr, a.sin() * rr));
    }
    if filled {
        // triangulate as fan from center (concave polygon)
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            p.add(Shape::convex_polygon(vec![center, a, b], col, Stroke::NONE));
        }
    } else {
        pts.push(pts[0]);
        p.add(Shape::line(pts, Stroke::new(1.0, col)));
    }
}

/// Horizontal segmented bar meter.
pub fn meter(p: &Painter, rect: Rect, frac: f32, c: &Colors, col: Color32) {
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, c.border), StrokeKind::Inside);
    let inner = rect.shrink(3.0);
    let seg = 5.0;
    let n = (inner.width() / seg).floor() as usize;
    let on = ((frac.clamp(0.0, 1.0)) * n as f32).round() as usize;
    for i in 0..n {
        let x = inner.left() + i as f32 * seg;
        let r = Rect::from_min_size(pos2(x, inner.top()), vec2(seg - 2.0, inner.height()));
        p.rect_filled(r, 0.0, if i < on { col } else { alpha(col, 0.12) });
    }
}

/// Small blinking LED with a label.
pub fn led(p: &Painter, pos: Pos2, label: &str, on: bool, c: &Colors, col: Color32) {
    let r = Rect::from_center_size(pos, vec2(8.0, 8.0));
    p.rect_filled(r, 0.0, if on { col } else { alpha(col, 0.18) });
    p.rect_stroke(r.expand(2.0), 0.0, Stroke::new(1.0, alpha(col, 0.5)), StrokeKind::Inside);
    p.text(pos + vec2(10.0, 0.0), Align2::LEFT_CENTER, label, font(F), if on { c.text } else { c.dim });
}

pub fn hline(p: &Painter, x0: f32, x1: f32, y: f32, col: Color32) {
    p.line_segment([pos2(x0, y + 0.5), pos2(x1, y + 0.5)], Stroke::new(1.0, col));
}

/// Truncate text with "…" to fit width.
pub fn fit_text(ui: &Ui, text: &str, size: f32, max_w: f32) -> String {
    if text_size(ui, text, size).x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if text_size(ui, &s, size).x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

/// A styled single-line text input with a prompt label.
pub fn input(ui: &mut Ui, text: &mut String, hint: &str, width: f32, c: &Colors) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .font(font(F))
            .hint_text(egui::RichText::new(hint).color(c.dim).font(font(F)))
            .text_color(c.text)
            .desired_width(width)
            .margin(vec2(6.0, 4.0)),
    )
}

pub fn label(ui: &mut Ui, text: impl Into<String>, col: Color32) -> Response {
    ui.label(egui::RichText::new(text.into()).font(font(F)).color(col))
}

pub fn label_sz(ui: &mut Ui, text: impl Into<String>, size: f32, col: Color32) -> Response {
    ui.label(egui::RichText::new(text.into()).font(font(size)).color(col))
}
