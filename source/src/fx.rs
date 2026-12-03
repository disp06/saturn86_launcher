//! Ambient CRT effects, decorative instruments, custom cursor and the hyperspace overlay.

use crate::data::CursorStyle;
use crate::theme::{alpha, lerp, Colors};
use crate::widgets::font;
use egui::{pos2, vec2, Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{PI, TAU};

/// Scanlines + rolling refresh band + vignette over the whole screen.
pub fn crt_overlay(p: &Painter, screen: Rect, c: &Colors, t: f64, animated: bool) {
    let line_col = if c.dark { Color32::from_black_alpha(70) } else { Color32::from_black_alpha(14) };
    let mut y = screen.top();
    while y < screen.bottom() {
        p.rect_filled(Rect::from_min_size(pos2(screen.left(), y + 2.0), vec2(screen.width(), 1.0)), 0.0, line_col);
        y += 3.0;
    }
    if animated {
        // slow rolling bright band
        let h = screen.height();
        let band_h = 140.0;
        let yb = screen.top() + ((t * 0.09).fract() as f32) * (h + band_h) - band_h;
        let mut mesh = Mesh::default();
        let clear = alpha(c.primary, 0.0);
        let mid = alpha(c.primary, if c.dark { 0.035 } else { 0.03 });
        let r = Rect::from_min_size(pos2(screen.left(), yb), vec2(screen.width(), band_h));
        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(r.left_top(), clear);
        mesh.colored_vertex(r.right_top(), clear);
        mesh.colored_vertex(pos2(r.left(), r.center().y), mid);
        mesh.colored_vertex(pos2(r.right(), r.center().y), mid);
        mesh.colored_vertex(r.left_bottom(), clear);
        mesh.colored_vertex(r.right_bottom(), clear);
        for (a, b, cc) in [(0, 1, 2), (1, 3, 2), (2, 3, 4), (3, 5, 4)] {
            mesh.add_triangle(idx + a, idx + b, idx + cc);
        }
        p.add(Shape::mesh(mesh));
    }
    vignette(p, screen, c);
}

pub fn vignette(p: &Painter, r: Rect, c: &Colors) {
    let edge = if c.dark { Color32::from_black_alpha(150) } else { Color32::from_black_alpha(40) };
    let clear = Color32::TRANSPARENT;
    let d = (r.width().min(r.height()) * 0.14).max(60.0);
    let inner = r.shrink(d);
    let mut mesh = Mesh::default();
    let outer = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let inn = [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()];
    for i in 0..4 {
        mesh.colored_vertex(outer[i], edge);
    }
    for i in 0..4 {
        mesh.colored_vertex(inn[i], clear);
    }
    for i in 0..4u32 {
        let j = (i + 1) % 4;
        mesh.add_triangle(i, j, 4 + i);
        mesh.add_triangle(j, 4 + j, 4 + i);
    }
    p.add(Shape::mesh(mesh));
}

/// Orthographic wireframe planet with optional ring.
pub fn globe(p: &Painter, center: Pos2, r: f32, rot: f32, tilt: f32, col: Color32, back: Color32, ring: bool, lat_step: i32, lon_step: i32) {
    let (st, ct) = tilt.sin_cos();
    let proj = |lat: f32, lon: f32, rad: f32| -> (Pos2, f32) {
        let x = lat.cos() * (lon + rot).cos();
        let y = lat.sin();
        let z = lat.cos() * (lon + rot).sin();
        let y2 = y * ct - z * st;
        let z2 = y * st + z * ct;
        (center + vec2(x * rad, -y2 * rad), z2)
    };
    let seg = 40;
    let mut draw_curve = |pts: Vec<(Pos2, f32)>, front: Color32, backc: Color32, occlude: bool| {
        for w in pts.windows(2) {
            let (a, za) = w[0];
            let (b, zb) = w[1];
            let z = (za + zb) * 0.5;
            let mid = pos2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            let hidden = z < 0.0 && (!occlude || (mid - center).length() < r);
            let col = if hidden { backc } else { front };
            if col.a() > 0 {
                p.line_segment([a, b], Stroke::new(1.0, col));
            }
        }
    };
    // latitudes
    let mut lat = -90 + lat_step;
    while lat < 90 {
        let la = (lat as f32).to_radians();
        let pts = (0..=seg).map(|i| proj(la, i as f32 / seg as f32 * TAU, r)).collect();
        draw_curve(pts, col, back, false);
        lat += lat_step;
    }
    // meridians
    let mut lon = 0;
    while lon < 180 {
        let lo = (lon as f32).to_radians();
        let pts = (0..=seg).map(|i| proj(i as f32 / seg as f32 * TAU, lo, r)).collect();
        draw_curve(pts, col, back, false);
        lon += lon_step;
    }
    // limb
    p.circle_stroke(center, r, Stroke::new(1.5, col));
    if ring {
        for (k, a) in [(1.55f32, 1.0f32), (1.75, 0.6), (1.85, 0.35)] {
            let pts = (0..=72).map(|i| proj(0.0, i as f32 / 72.0 * TAU, r * k)).collect();
            draw_curve(pts, alpha(col, a), Color32::TRANSPARENT, true);
        }
    }
}

/// Radar scope with rotating sweep and blips.
pub fn radar(p: &Painter, rect: Rect, c: &Colors, t: f64, blips: &[(f32, f32)], animated: bool) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.5 - 4.0;
    if r < 20.0 {
        return;
    }
    let col = c.primary;
    for k in 1..=4 {
        p.circle_stroke(center, r * k as f32 / 4.0, Stroke::new(1.0, alpha(col, if k == 4 { 0.7 } else { 0.25 })));
    }
    for a in 0..12 {
        let ang = a as f32 / 12.0 * TAU;
        let d = vec2(ang.cos(), ang.sin());
        let len = if a % 3 == 0 { 0.0 } else { r * 0.9 };
        p.line_segment([center + d * len, center + d * r], Stroke::new(1.0, alpha(col, 0.35)));
    }
    p.line_segment([center - vec2(r, 0.0), center + vec2(r, 0.0)], Stroke::new(1.0, alpha(col, 0.25)));
    p.line_segment([center - vec2(0.0, r), center + vec2(0.0, r)], Stroke::new(1.0, alpha(col, 0.25)));
    let sweep = if animated { (t as f32 * 1.1) % TAU } else { 0.8 };
    if animated {
        for i in 0..24 {
            let a = sweep - i as f32 * 0.035;
            let d = vec2(a.cos(), a.sin());
            p.line_segment([center, center + d * r], Stroke::new(2.0, alpha(col, 0.5 * (1.0 - i as f32 / 24.0))));
        }
    }
    for &(ang, dist) in blips {
        let pos = center + vec2(ang.cos(), ang.sin()) * dist * r;
        let mut diff = (sweep - ang).rem_euclid(TAU);
        if !animated {
            diff = 1.0;
        }
        let glow = (1.0 - diff / TAU).powf(3.0);
        p.rect_filled(Rect::from_center_size(pos, vec2(4.0, 4.0)), 0.0, alpha(col, 0.25 + 0.75 * glow));
    }
}

/// Animated telemetry waveform.
pub fn waveform(p: &Painter, rect: Rect, c: &Colors, t: f64, seed: f32) {
    let n = (rect.width() / 3.0) as usize;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let x = i as f32 / n as f32;
        let tt = t as f32;
        let y = (x * 21.0 + tt * 2.1 + seed).sin() * 0.45
            + (x * 57.0 - tt * 3.7 + seed * 2.0).sin() * 0.25
            + (x * 7.0 + tt * 0.6).sin() * 0.2;
        pts.push(pos2(rect.left() + x * rect.width(), rect.center().y - y * rect.height() * 0.45));
    }
    p.add(Shape::line(pts, Stroke::new(1.5, c.primary)));
}

pub struct HyperStar {
    pub ang: f32,
    pub speed: f32,
    pub off: f32,
}

pub fn make_stars(n: usize) -> Vec<HyperStar> {
    (0..n).map(|_| HyperStar { ang: fastrand::f32() * TAU, speed: 0.4 + fastrand::f32() * 1.2, off: fastrand::f32() * 0.4 }).collect()
}

/// Hyperspace jump overlay. `k` in 0..1.
pub fn hyperspace(p: &Painter, screen: Rect, c: &Colors, k: f32, stars: &[HyperStar], animated: bool) {
    let center = screen.center();
    let fade = if k < 0.15 { k / 0.15 } else if k > 0.85 { (1.0 - k) / 0.15 } else { 1.0 };
    p.rect_filled(screen, 0.0, alpha(c.bg, 0.85 * fade));
    let maxr = screen.width().max(screen.height()) * 0.7;
    if animated {
        let acc = k * k;
        for s in stars {
            let d0 = (s.off + acc * s.speed * 2.2) * maxr;
            let len = (acc * s.speed * 0.5) * maxr + 4.0;
            let dir = vec2(s.ang.cos(), s.ang.sin());
            let a = center + dir * d0;
            let b = center + dir * (d0 + len);
            p.line_segment([a, b], Stroke::new(1.5, alpha(lerp(c.primary, c.text, s.speed / 1.6), fade)));
        }
    }
    let label = if k < 0.7 { "ENGAGING HYPERDRIVE" } else { "DROPPING OUT OF HYPERSPACE" };
    let dots = ".".repeat(((k * 12.0) as usize) % 4);
    p.text(center, Align2::CENTER_CENTER, format!("{label}{dots}"), font(32.0), alpha(c.primary, fade));
}

const ARROW: [&str; 14] = [
    "X.........",
    "XX........",
    "XOX.......",
    "XOOX......",
    "XOOOX.....",
    "XOOOOX....",
    "XOOOOOX...",
    "XOOOOOOX..",
    "XOOOOOOOX.",
    "XOOOOXXXXX",
    "XOOXOX....",
    "XOX.XOX...",
    "XX..XOX...",
    "X....XX...",
];

/// Custom DOS/terminal cursor. `kind` comes from egui's requested cursor icon.
pub fn cursor(p: &Painter, pos: Pos2, style: CursorStyle, kind: egui::CursorIcon, c: &Colors, t: f64, idle: f64) {
    let pos = pos2(pos.x.round(), pos.y.round());
    let blink = (t * 2.0).fract() < 0.5;
    let fg = c.primary;
    let outline = c.bg;
    if kind == egui::CursorIcon::Text {
        // I-beam block
        let r = Rect::from_min_size(pos2(pos.x - 1.0, pos.y - 10.0), vec2(3.0, 20.0));
        p.rect_filled(r.expand(1.0), 0.0, outline);
        p.rect_filled(r, 0.0, fg);
        p.rect_filled(Rect::from_min_size(pos2(pos.x - 4.0, pos.y - 10.0), vec2(9.0, 2.0)), 0.0, fg);
        p.rect_filled(Rect::from_min_size(pos2(pos.x - 4.0, pos.y + 8.0), vec2(9.0, 2.0)), 0.0, fg);
        return;
    }
    let pointing = kind == egui::CursorIcon::PointingHand;
    match style {
        CursorStyle::Arrow => {
            let cell = 2.0;
            for (y, row) in ARROW.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let col = match ch {
                        'X' => outline,
                        'O' => fg,
                        _ => continue,
                    };
                    let col = if ch == 'X' { col } else if pointing { lerp(fg, c.text, 0.35) } else { col };
                    p.rect_filled(Rect::from_min_size(pos + vec2(x as f32 * cell, y as f32 * cell), vec2(cell, cell)), 0.0, col);
                }
            }
            // outline pass (dark edge so it's visible on bright fills)
            // blinking underscore block — idle animation
            if idle > 1.2 && blink || pointing {
                let b = Rect::from_min_size(pos + vec2(22.0, 22.0), vec2(10.0, 4.0));
                p.rect_filled(b.expand(1.0), 0.0, outline);
                p.rect_filled(b, 0.0, fg);
            }
        }
        CursorStyle::Block => {
            let r = Rect::from_min_size(pos, vec2(12.0, 20.0));
            let on = idle < 1.2 || blink;
            p.rect_stroke(r.expand(1.0), 0.0, Stroke::new(1.0, outline), egui::StrokeKind::Outside);
            p.rect_filled(r, 0.0, if on { alpha(fg, 0.75) } else { alpha(fg, 0.2) });
            if pointing {
                p.rect_stroke(r.expand(4.0), 0.0, Stroke::new(1.0, fg), egui::StrokeKind::Outside);
            }
        }
        CursorStyle::Crosshair => {
            let gap = if pointing { 6.0 } else { 4.0 };
            let len = 10.0;
            let spin = if idle > 1.2 { (t as f32 * 1.5) % (PI / 2.0) } else { 0.0 };
            for i in 0..4 {
                let a = spin + i as f32 * PI / 2.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([pos + d * gap, pos + d * (gap + len)], Stroke::new(4.0, outline));
                p.line_segment([pos + d * gap, pos + d * (gap + len)], Stroke::new(2.0, fg));
            }
            p.rect_filled(Rect::from_center_size(pos, vec2(2.0, 2.0)), 0.0, fg);
            if pointing {
                p.circle_stroke(pos, 18.0, Stroke::new(1.0, alpha(fg, 0.8)));
            }
        }
    }
}

/// Dithered planet/terrain placeholder seed helper.
pub fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
