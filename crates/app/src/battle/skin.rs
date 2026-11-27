//! The battle's furniture: dark walnut, turned brass, gold filigree, black lacquer and
//! parchment. Painted wood and parchment textures are used when they exist.

use super::fx::{self, Effect};
use super::paint::{
    diamond, disc, edge_shade, faded, gradient_h, gradient_v, metal_ring, polyline, rgb, rounded,
    rounded_glow, rounded_ring, shrink,
};
use crate::art::{self, Art, Sprite};
use macroquad::prelude::*;

pub const GOLD: Color = rgb(240, 200, 104);
pub const GOLD_PALE: Color = rgb(255, 236, 170);
pub const BRASS: Color = rgb(178, 134, 62);
pub const BRASS_DEEP: Color = rgb(92, 63, 25);
pub const IVORY: Color = rgb(246, 238, 214);
pub const IVORY_DIM: Color = rgb(196, 180, 146);
pub const INK: Color = rgb(48, 28, 12);
pub const INK_SOFT: Color = rgb(104, 76, 45);
pub const RUBRIC: Color = rgb(132, 38, 18);
pub const NIGHT: Color = rgb(14, 9, 7);
const WALNUT_TOP: Color = rgb(58, 35, 22);
const WALNUT_BOTTOM: Color = rgb(28, 16, 10);
const LACQUER_TOP: Color = rgb(42, 30, 27);
const LACQUER_BOTTOM: Color = rgb(15, 10, 10);
const PAPER_TOP: Color = rgb(240, 226, 188);
const PAPER_BOTTOM: Color = rgb(216, 193, 145);

/// Covers `r` with square pieces of a seamless texture, so it keeps its grain's size.
fn tiled(texture: &Sprite, r: Rect) {
    let side = r.w.min(r.h).max(32.0);
    let mut y = r.y;
    while y < r.bottom() - 0.5 {
        let mut x = r.x;
        while x < r.right() - 0.5 {
            let piece = Rect::new(x, y, side.min(r.right() - x), side.min(r.bottom() - y));
            art::draw_cover(texture, piece);
            x += side;
        }
        y += side;
    }
}

/// A fixed scatter in `0..1`, so grain and flecks stay put from frame to frame.
fn scatter(i: u32, salt: u32) -> f32 {
    let mut n = i
        .wrapping_mul(374_761_393)
        .wrapping_add(salt.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65_535.0
}

/// A dark polished plank surface.
pub fn wood(art: &Art, r: Rect, u: f32) {
    if let Some(texture) = art.texture("wood") {
        tiled(texture, r);
        gradient_v(
            r,
            Color::new(0.09, 0.04, 0.02, 0.40),
            Color::new(0.03, 0.01, 0.0, 0.68),
        );
    } else {
        gradient_v(r, WALNUT_TOP, WALNUT_BOTTOM);
        // Long wavering streaks of grain.
        let rows = (r.h / (2.6 * u)).max(1.0) as u32;
        for i in 0..rows {
            let y = r.y + (i as f32 + scatter(i, 1)) * r.h / rows as f32;
            let start = r.x + scatter(i, 2) * r.w * 0.5 - r.w * 0.1;
            let length = r.w * (0.25 + 0.65 * scatter(i, 3));
            let color = if i % 3 == 0 {
                Color::new(0.55, 0.33, 0.17, 0.16)
            } else {
                Color::new(0.02, 0.0, 0.0, 0.22)
            };
            let points: Vec<Vec2> = (0..=12)
                .map(|step| {
                    let along = step as f32 / 12.0;
                    let wave = (along * 9.0 + scatter(i, 4) * 6.0).sin() * 1.2 * u;
                    vec2(
                        (start + along * length).clamp(r.x, r.right()),
                        (y + wave).clamp(r.y, r.bottom()),
                    )
                })
                .collect();
            polyline(&points, (1.0 + scatter(i, 5)) * u, color);
        }
    }
    // A soft sheen along the top and shade towards the ends.
    gradient_v(
        Rect::new(r.x, r.y, r.w, r.h * 0.35),
        Color::new(1.0, 0.86, 0.62, 0.07),
        Color::new(1.0, 0.86, 0.62, 0.0),
    );
    let end = (r.w * 0.12).min(90.0 * u);
    let (dark, clear) = (Color::new(0.0, 0.0, 0.0, 0.35), BLANK);
    gradient_h(Rect::new(r.x, r.y, end, r.h), dark, clear);
    gradient_h(Rect::new(r.right() - end, r.y, end, r.h), clear, dark);
}

/// A narrow bevelled brass rail along the edge of a panel.
pub fn rail(r: Rect, u: f32) {
    gradient_v(r, GOLD_PALE, BRASS_DEEP);
    draw_rectangle(r.x, r.y + r.h * 0.42, r.w, r.h * 0.2, faded(BRASS, 0.9));
    draw_rectangle(r.x, r.y - u, r.w, u, faded(NIGHT, 0.9));
    draw_rectangle(r.x, r.bottom(), r.w, 2.0 * u, faded(NIGHT, 0.65));
}

/// A thin gold curl springing from a corner; `(dx, dy)` point into the framed area.
fn curl(corner: Vec2, dx: f32, dy: f32, size: f32, color: Color) {
    let at = |x: f32, y: f32| corner + vec2(x * dx, y * dy) * size;
    // A vine along each edge that winds in on itself.
    let vine = [
        (0.5, 0.5),
        (1.2, 0.18),
        (2.0, 0.12),
        (2.65, 0.32),
        (2.82, 0.68),
        (2.55, 0.92),
        (2.22, 0.80),
        (2.24, 0.55),
        (2.45, 0.50),
    ];
    let along: Vec<Vec2> = vine.iter().map(|&(x, y)| at(x, y)).collect();
    let down: Vec<Vec2> = vine.iter().map(|&(x, y)| at(y, x)).collect();
    for points in [along, down] {
        polyline(&points, (size * 0.13).max(1.0), color);
    }
    for bead in [at(3.4, 0.14), at(0.14, 3.4)] {
        draw_circle(bead.x, bead.y, size * 0.13, color);
    }
    diamond(
        at(0.62, 0.62),
        Vec2::splat(size * 0.5),
        GOLD_PALE,
        BRASS_DEEP,
    );
}

/// Gold line-work just inside `r`: two fine rules and curled corners.
pub fn filigree(r: Rect, u: f32) {
    let outer = shrink(r, 4.0 * u);
    rounded_ring(
        outer,
        5.0 * u,
        1.4 * u,
        faded(GOLD, 0.75),
        faded(BRASS, 0.6),
    );
    rounded_ring(
        shrink(outer, 3.5 * u),
        3.0 * u,
        u.max(0.8),
        faded(BRASS, 0.35),
        faded(BRASS_DEEP, 0.55),
    );
    let size = (8.5 * u).min(r.h * 0.13);
    for (x, dx) in [(outer.x, 1.0), (outer.right(), -1.0)] {
        for (y, dy) in [(outer.y, 1.0), (outer.bottom(), -1.0)] {
            curl(vec2(x, y), dx, dy, size, GOLD);
        }
    }
}

/// A heavy turned-brass moulding round `r`, for dialogs and the window edge.
pub fn moulding(r: Rect, width: f32) {
    let radius = width * 1.2;
    rounded_ring(r, radius, width, GOLD_PALE, BRASS_DEEP);
    rounded_ring(
        shrink(r, width * 0.34),
        radius - width * 0.34,
        width * 0.34,
        BRASS_DEEP,
        GOLD,
    );
    rounded_ring(r, radius, (width * 0.14).max(1.0), NIGHT, NIGHT);
    rounded_ring(
        shrink(r, width),
        (radius - width).max(0.0),
        (width * 0.2).max(1.0),
        NIGHT,
        NIGHT,
    );
}

/// Black lacquer with a fine gold edge: counts, tooltips, readouts.
pub fn lacquer(r: Rect, radius: f32, u: f32, edge: Color) {
    rounded(
        Rect::new(r.x + u, r.y + 3.0 * u, r.w, r.h),
        radius,
        Color::new(0.0, 0.0, 0.0, 0.38),
        Color::new(0.0, 0.0, 0.0, 0.38),
    );
    rounded(r, radius, LACQUER_TOP, LACQUER_BOTTOM);
    // The gloss on the upper half.
    let gloss = Rect::new(r.x + 3.0 * u, r.y + 2.0 * u, r.w - 6.0 * u, r.h * 0.36);
    rounded(
        gloss,
        radius * 0.7,
        Color::new(1.0, 0.95, 0.85, 0.11),
        Color::new(1.0, 0.95, 0.85, 0.02),
    );
    rounded_ring(
        r,
        radius,
        (1.5 * u).max(1.0),
        faded(edge, edge.a),
        faded(edge, 0.65 * edge.a),
    );
}

/// How strongly the painted paper shows over the drawn one. At full strength the blocks in
/// the picture read as a checkerboard.
const PAPER_GRAIN: f32 = 0.30;

/// Aged paper set into a frame.
pub fn parchment(art: &Art, r: Rect, u: f32) {
    gradient_v(r, PAPER_TOP, PAPER_BOTTOM);
    if let Some(texture) = art.texture("parchment") {
        let faint = Effect {
            fade: PAPER_GRAIN,
            ..Effect::default()
        };
        fx::with(faint, || tiled(texture, r));
    } else {
        let flecks = ((r.w * r.h) / (u * u * 1500.0)).min(220.0) as u32;
        for i in 0..flecks {
            let at = vec2(
                r.x + scatter(i, 7) * (r.w - 4.0 * u),
                r.y + scatter(i, 8) * (r.h - 2.0 * u),
            );
            let wide = (1.0 + 3.0 * scatter(i, 9)) * u;
            draw_rectangle(at.x, at.y, wide, u, faded(INK_SOFT, 0.13));
        }
    }
    edge_shade(r, 22.0 * u, Color::new(0.36, 0.20, 0.05, 0.40));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0 * u, faded(INK, 0.7));
}

/// How a brass button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Idle,
    Hover,
    Down,
    Off,
}

/// An embossed brass button face. Returns how far its lettering is sunk.
pub fn brass_button(r: Rect, press: Press, u: f32) -> f32 {
    let radius = 7.0 * u;
    rounded(
        Rect::new(r.x, r.y + 3.5 * u, r.w, r.h),
        radius,
        Color::new(0.0, 0.0, 0.0, 0.5),
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    if press == Press::Hover {
        rounded_glow(r, radius, 9.0 * u, Color::new(1.0, 0.82, 0.36, 0.55));
    }
    let sunk = if press == Press::Down { 2.0 * u } else { 0.0 };
    let r = Rect::new(r.x, r.y + sunk, r.w, r.h);
    // The rim: bright on top, dark below.
    rounded(r, radius, rgb(70, 46, 16), rgb(40, 26, 10));
    let rim = shrink(r, 1.5 * u);
    let (lit, dim) = match press {
        Press::Off => (rgb(124, 112, 92), rgb(70, 61, 48)),
        _ => (GOLD_PALE, BRASS_DEEP),
    };
    rounded(rim, radius - u, lit, dim);
    let (top, bottom) = match press {
        Press::Idle => (rgb(222, 180, 94), rgb(168, 122, 52)),
        Press::Hover => (rgb(250, 214, 126), rgb(196, 148, 66)),
        Press::Down => (rgb(158, 114, 48), rgb(196, 150, 72)),
        Press::Off => (rgb(104, 93, 76), rgb(82, 72, 58)),
    };
    let face = shrink(rim, 3.0 * u);
    rounded(face, radius - 3.0 * u, top, bottom);
    rounded_ring(
        face,
        radius - 3.0 * u,
        u.max(1.0),
        faded(rgb(80, 52, 16), 0.75),
        faded(GOLD_PALE, 0.7),
    );
    for x in [face.x + 8.0 * u, face.right() - 8.0 * u] {
        let at = vec2(x, face.y + face.h * 0.5);
        disc(
            at + vec2(0.0, u),
            2.6 * u,
            faded(NIGHT, 0.5),
            faded(NIGHT, 0.5),
        );
        disc(at, 2.4 * u, lit, dim);
    }
    sunk
}

/// A round brass frame round a window of `radius`: the ornate ring of portraits.
pub fn medallion(centre: Vec2, radius: f32, accent: Color, u: f32) {
    let wide = radius * 0.17;
    // Dark seat, accent enamel, then two turned brass rings.
    metal_ring(
        centre,
        radius + wide * 1.5,
        radius + wide * 1.2,
        NIGHT,
        NIGHT,
    );
    metal_ring(
        centre,
        radius + wide * 1.25,
        radius + wide * 0.55,
        GOLD_PALE,
        BRASS_DEEP,
    );
    metal_ring(
        centre,
        radius + wide * 0.62,
        radius + wide * 0.2,
        accent,
        super::paint::mix(accent, NIGHT, 0.55),
    );
    metal_ring(
        centre,
        radius + wide * 0.25,
        radius - wide * 0.1,
        BRASS_DEEP,
        GOLD,
    );
    metal_ring(centre, radius, radius - u.max(1.0), NIGHT, NIGHT);
    // Studs round the outer ring and a crest at the top.
    for i in 0..16 {
        let angle = i as f32 / 16.0 * std::f32::consts::TAU;
        let at = centre + vec2(angle.cos(), angle.sin()) * (radius + wide * 0.9);
        disc(at, wide * 0.17, IVORY, BRASS_DEEP);
    }
    for (side, size) in [(-1.0, 1.0), (1.0, 0.72)] {
        let at = centre + vec2(0.0, side * (radius + wide * 1.1));
        diamond(at, vec2(wide * 1.1, wide * 1.45) * size, NIGHT, NIGHT);
        diamond(
            at,
            vec2(wide * 0.85, wide * 1.15) * size,
            GOLD_PALE,
            BRASS_DEEP,
        );
        diamond(at, vec2(wide * 0.35, wide * 0.5) * size, IVORY, accent);
    }
}
