//! Shared look: palette, dark walnut and brass frames, parchment, plaque buttons, soft
//! shadows. Used by every screen.
//!
//! The one place colours and ornaments are defined. Everything is drawn from smooth
//! gradients; where the painted `wood` and `parchment` textures are loaded (see
//! [`set_materials`]) they are laid under the same ornaments.

// Shared by the world and battle screens; neither uses all of it.
#![allow(dead_code)]

use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::f32::consts::{FRAC_PI_2, PI};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

/// Behind everything.
pub const BACKDROP: Color = rgb(18, 13, 11);
pub const WOOD: Color = rgb(52, 33, 22);
pub const WOOD_DEEP: Color = rgb(28, 18, 13);
pub const WOOD_GRAIN: Color = rgb(88, 58, 36);
pub const BRASS: Color = rgb(186, 146, 74);
pub const BRASS_DARK: Color = rgb(106, 78, 36);
/// Highlights, and headings on dark ground.
pub const GOLD: Color = rgb(248, 208, 112);
/// Text on dark ground.
pub const CREAM: Color = rgb(248, 238, 210);
pub const PARCHMENT: Color = rgb(232, 217, 176);
/// Rows and wells set into parchment.
pub const PARCHMENT_SHADE: Color = rgb(214, 195, 150);
/// Text on parchment.
pub const INK: Color = rgb(52, 31, 15);
pub const INK_FAINT: Color = rgb(104, 78, 48);
/// Headings on parchment.
pub const RUBRIC: Color = rgb(134, 42, 20);
pub const LEAF: Color = rgb(38, 98, 30);
pub const WAX: Color = rgb(156, 30, 20);
pub const OUTLINE: Color = rgb(14, 9, 7);

/// Secondary text on dark ground.
pub const TAN: Color = rgb(216, 194, 158);
/// "Yes" and "no" on dark ground.
pub const GOOD: Color = rgb(170, 224, 108);
pub const BAD: Color = rgb(255, 150, 122);
/// Laid over a wood texture to deepen it, so that light text reads well.
pub const PANEL_SHADE: Color = Color::new(0.07, 0.04, 0.03, 0.62);

thread_local! {
    static MATERIALS: RefCell<[Option<Texture2D>; 2]> = const { RefCell::new([None, None]) };
}

/// Hands the painted `wood` and `parchment` textures to every surface drawn afterwards.
/// Without them the surfaces are plain gradients.
pub fn set_materials(wood: Option<Texture2D>, parchment: Option<Texture2D>) {
    MATERIALS.with_borrow_mut(|m| *m = [wood, parchment]);
}

fn material(index: usize) -> Option<Texture2D> {
    MATERIALS.with_borrow(|m| m[index].clone())
}

pub fn faded(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Color::new(lerp(a.r, b.r), lerp(a.g, b.g), lerp(a.b, b.b), lerp(a.a, b.a))
}

fn inset(r: Rect, by: f32) -> Rect {
    Rect::new(r.x + by, r.y + by, (r.w - 2.0 * by).max(0.0), (r.h - 2.0 * by).max(0.0))
}

fn vertex(at: Vec2, color: Color) -> Vertex {
    Vertex::new(at.x, at.y, 0.0, 0.0, 0.0, color)
}

fn mesh(vertices: Vec<Vertex>, indices: Vec<u16>) {
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

// --- Fonts -----------------------------------------------------------------------------------

/// The game's two faces: Alegreya Sans SC for headings, Alegreya Sans for text. A face that
/// fails to parse is `None`, and macroquad's own font stands in.
#[derive(Clone)]
pub struct Fonts {
    pub title: Option<Font>,
    pub body: Option<Font>,
}

thread_local! {
    static FONTS: std::cell::OnceCell<Fonts> = const { std::cell::OnceCell::new() };
}

/// The fonts, loaded on first use: call only once the window exists.
pub fn fonts() -> Fonts {
    let load = |bytes: &[u8]| {
        let mut font = load_ttf_font_from_bytes(bytes).ok()?;
        font.set_filter(FilterMode::Linear);
        Some(font)
    };
    FONTS.with(|cell| {
        cell.get_or_init(|| Fonts {
            title: load(include_bytes!("../assets/font-alegreya/AlegreyaSansSC-Bold.ttf")),
            body: load(include_bytes!("../assets/font-alegreya/AlegreyaSans-Medium.ttf")),
        })
        .clone()
    })
}

// --- Gradient primitives ---------------------------------------------------------------------

/// A rectangle shaded from `top` to `bottom`.
pub fn gradient(r: Rect, top: Color, bottom: Color) {
    quad(
        [r.point(), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())],
        [top, top, bottom, bottom],
    );
}

/// A rectangle shaded from `left` to `right`.
pub fn gradient_across(r: Rect, left: Color, right: Color) {
    quad(
        [r.point(), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())],
        [left, right, right, left],
    );
}

/// Four corners in order, each with its own colour.
pub fn quad(at: [Vec2; 4], colors: [Color; 4]) {
    let vertices = at.into_iter().zip(colors).map(|(p, c)| vertex(p, c)).collect();
    mesh(vertices, vec![0, 1, 2, 0, 2, 3]);
}

const CORNER_STEPS: usize = 6;

/// The outline of a rounded rectangle, clockwise from the top-left corner's arc.
fn round_path(r: Rect, radius: f32) -> Vec<Vec2> {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let centres = [
        (vec2(r.x + radius, r.y + radius), PI),
        (vec2(r.right() - radius, r.y + radius), PI + FRAC_PI_2),
        (vec2(r.right() - radius, r.bottom() - radius), 0.0),
        (vec2(r.x + radius, r.bottom() - radius), FRAC_PI_2),
    ];
    let mut path = Vec::with_capacity(4 * (CORNER_STEPS + 1));
    for (centre, from) in centres {
        for i in 0..=CORNER_STEPS {
            let angle = from + FRAC_PI_2 * i as f32 / CORNER_STEPS as f32;
            path.push(centre + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    path
}

/// A rounded rectangle shaded from `top` to `bottom`.
pub fn round_rect(r: Rect, radius: f32, top: Color, bottom: Color) {
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let shade = |p: Vec2| mix(top, bottom, (p.y - r.y) / r.h);
    let path = round_path(r, radius);
    let n = path.len() as u16;
    let mut vertices = vec![vertex(r.center(), shade(r.center()))];
    vertices.extend(path.iter().map(|&p| vertex(p, shade(p))));
    let indices = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    mesh(vertices, indices);
}

/// A band between two closed paths of equal length, each with a colour by position.
fn band(outer: &[Vec2], inner: &[Vec2], outer_color: impl Fn(Vec2) -> Color, inner_color: impl Fn(Vec2) -> Color) {
    let n = outer.len() as u16;
    let mut vertices: Vec<Vertex> = outer.iter().map(|&p| vertex(p, outer_color(p))).collect();
    vertices.extend(inner.iter().map(|&p| vertex(p, inner_color(p))));
    let indices = (0..n)
        .flat_map(|i| {
            let j = (i + 1) % n;
            [i, j, n + j, i, n + j, n + i]
        })
        .collect();
    mesh(vertices, indices);
}

/// A ring `width` thick just inside a rounded rectangle, lit from `top` to `bottom`.
pub fn round_ring(r: Rect, radius: f32, width: f32, top: Color, bottom: Color) {
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let shade = |p: Vec2| mix(top, bottom, (p.y - r.y) / r.h);
    let outer = round_path(r, radius);
    let inner = round_path(inset(r, width), (radius - width).max(0.0));
    band(&outer, &inner, shade, shade);
}

/// A soft halo of `color` reaching `spread` outside a rounded rectangle; used for shadows and
/// glows.
pub fn halo(r: Rect, radius: f32, spread: f32, color: Color) {
    let inner = round_path(r, radius);
    let outer = round_path(inset(r, -spread), radius + spread);
    band(&outer, &inner, |_| faded(color, 0.0), |_| color);
}

/// The soft shadow under a raised surface.
pub fn drop_shadow(r: Rect, radius: f32, spread: f32, alpha: f32) {
    let sunk = r.offset(vec2(0.0, spread * 0.45));
    let black = Color::new(0.0, 0.0, 0.0, alpha);
    round_rect(sunk, radius, black, black);
    halo(sunk, radius, spread, black);
}

/// An oval that is `color` in the middle and fades to nothing at its rim.
pub fn soft_ellipse(centre: Vec2, rx: f32, ry: f32, color: Color) {
    const POINTS: u16 = 28;
    let mut vertices = vec![vertex(centre, color)];
    for (share, alpha) in [(0.62, 0.72), (1.0, 0.0)] {
        for i in 0..POINTS {
            let angle = f32::from(i) / f32::from(POINTS) * 2.0 * PI;
            let at = centre + vec2(angle.cos() * rx, angle.sin() * ry) * share;
            vertices.push(vertex(at, faded(color, color.a * alpha)));
        }
    }
    let indices = (0..POINTS)
        .flat_map(|i| {
            let j = (i + 1) % POINTS;
            [0, 1 + i, 1 + j, 1 + i, 1 + POINTS + i, 1 + POINTS + j, 1 + i, 1 + POINTS + j, 1 + j]
        })
        .collect();
    mesh(vertices, indices);
}

/// Darkens the edges of `r`, `strength` being the alpha at the very rim.
pub fn vignette(r: Rect, strength: f32) {
    let dark = Color::new(0.02, 0.01, 0.02, strength);
    let clear = faded(dark, 0.0);
    let (w, h) = (r.w * 0.28, r.h * 0.34);
    gradient(Rect::new(r.x, r.y, r.w, h), dark, clear);
    gradient(Rect::new(r.x, r.bottom() - h, r.w, h), clear, dark);
    gradient_across(Rect::new(r.x, r.y, w, r.h), dark, clear);
    gradient_across(Rect::new(r.right() - w, r.y, w, r.h), clear, dark);
}

/// Covers `r` with `texture` repeated at `scale` screen pixels per texel, cut at the edges.
fn tiled(r: Rect, texture: &Texture2D, scale: f32, tint: Color) {
    let size = texture.size() * scale.max(0.05);
    let mut y = r.y;
    while y < r.bottom() - 0.5 {
        let h = size.y.min(r.bottom() - y);
        let mut x = r.x;
        while x < r.right() - 0.5 {
            let w = size.x.min(r.right() - x);
            let source = Rect::new(0.0, 0.0, w / size.x * texture.width(), h / size.y * texture.height());
            let params = DrawTextureParams { dest_size: Some(vec2(w, h)), source: Some(source), ..Default::default() };
            draw_texture_ex(texture, x, y, tint, params);
            x += size.x;
        }
        y += size.y;
    }
}

// --- Surfaces --------------------------------------------------------------------------------

/// A fixed pseudo-random number in 0..1.
fn scatter(i: u32, salt: u32) -> f32 {
    let h = i.wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(0x9e37_79b9));
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    (h >> 8) as f32 / 16_777_216.0
}

/// A dark walnut surface.
pub fn wood(r: Rect, s: f32) {
    if let Some(texture) = material(0) {
        tiled(r, &texture, 0.75 * s, WHITE);
        // A heavy walnut stain: it hides the painting's blotches, and light text reads
        // evenly over it.
        gradient(r, faded(WOOD, 0.64), faded(WOOD_DEEP, 0.80));
        return;
    }
    gradient(r, rgb(54, 35, 24), rgb(30, 19, 14));
    // Long soft bands of grain.
    let gap = (13.0 * s).max(5.0);
    let lines = ((r.h / gap) as u32).min(220);
    for i in 0..lines {
        let y = r.y + (i as f32 + scatter(i, 1)) * gap;
        let start = r.x + scatter(i, 2) * r.w * 0.5;
        let length = (r.right() - start) * (0.4 + 0.6 * scatter(i, 3));
        let thick = (2.0 + 5.0 * scatter(i, 4)) * s;
        let tone = if i.is_multiple_of(2) { WOOD_GRAIN } else { OUTLINE };
        let strong = faded(tone, 0.10 + 0.10 * scatter(i, 5));
        let clear = faded(tone, 0.0);
        let h = thick.min((r.bottom() - y).max(0.0));
        gradient_across(Rect::new(start, y, length * 0.5, h), clear, strong);
        gradient_across(Rect::new(start + length * 0.5, y, length * 0.5, h), strong, clear);
    }
}

/// Aged paper: mottling and darkened edges.
pub fn parchment(r: Rect, s: f32) {
    if let Some(texture) = material(1) {
        tiled(r, &texture, 0.8 * s, WHITE);
        // A pale wash evens out the painting's faint squares.
        gradient(r, faded(PARCHMENT, 0.42), faded(PARCHMENT, 0.52));
    } else {
        gradient(r, rgb(240, 227, 190), rgb(222, 204, 160));
        let blots = ((r.w * r.h / (s * s).max(0.01)) / 5200.0).min(150.0) as u32;
        for i in 0..blots {
            let (rx, ry) = ((6.0 + 22.0 * scatter(i, 8)) * s, (3.0 + 10.0 * scatter(i, 9)) * s);
            let at = vec2(
                r.x + rx + scatter(i, 6) * (r.w - 2.0 * rx).max(0.0),
                r.y + ry + scatter(i, 7) * (r.h - 2.0 * ry).max(0.0),
            );
            let tone = if i.is_multiple_of(3) { WHITE } else { INK_FAINT };
            soft_ellipse(at, rx, ry, faded(tone, 0.09));
        }
    }
    let burn = faded(BRASS_DARK, 0.38);
    let clear = faded(BRASS_DARK, 0.0);
    let depth = (26.0 * s).min(r.w.min(r.h) / 3.0);
    gradient(Rect::new(r.x, r.y, r.w, depth), burn, clear);
    gradient(Rect::new(r.x, r.bottom() - depth, r.w, depth), clear, burn);
    gradient_across(Rect::new(r.x, r.y, depth, r.h), burn, clear);
    gradient_across(Rect::new(r.right() - depth, r.y, depth, r.h), clear, burn);
}

/// Width of a frame around a panel of this size.
fn border(r: Rect, s: f32) -> f32 {
    (9.0 * s).min(r.w.min(r.h) * 0.14)
}

const BRASS_LIGHT: Color = rgb(244, 212, 138);

/// A brass stud, domed and lit from above.
fn stud(at: Vec2, radius: f32) {
    draw_poly(at.x, at.y, 4, radius * 1.55, 0.0, OUTLINE);
    draw_poly(at.x, at.y, 4, radius * 1.25, 0.0, BRASS);
    draw_circle(at.x, at.y, radius * 0.66, BRASS_DARK);
    draw_circle(at.x - radius * 0.1, at.y - radius * 0.14, radius * 0.5, GOLD);
    draw_circle(at.x - radius * 0.2, at.y - radius * 0.26, radius * 0.18, CREAM);
}

/// An L-shaped brass bracket hugging a corner; `(dx, dy)` point into the framed area.
fn bracket(corner: Vec2, dx: f32, dy: f32, arm: f32, thick: f32) {
    let bar = |w: f32, h: f32| {
        let x = if dx > 0.0 { corner.x } else { corner.x - w };
        let y = if dy > 0.0 { corner.y } else { corner.y - h };
        let r = Rect::new(x, y, w, h);
        round_rect(inset(r, -1.0), thick * 0.3, OUTLINE, OUTLINE);
        round_rect(r, thick * 0.3, BRASS_LIGHT, BRASS_DARK);
    };
    bar(arm, thick);
    bar(thick, arm);
    stud(corner + vec2(dx, dy) * thick * 0.62, thick * 0.72);
}

/// A bevelled wooden moulding with brass and gold lines around `r`'s own edge, without
/// touching the middle.
pub fn frame(r: Rect, s: f32) {
    let b = border(r, s);
    let line = (b * 0.2).max(1.0);
    let (outer, middle) = (inset(r, 0.0), inset(r, b * 0.28));
    round_ring(outer, 2.0 * s, b * 0.28, rgb(40, 27, 18), OUTLINE);
    round_ring(middle, 1.5 * s, b * 0.52, rgb(104, 70, 42), rgb(54, 35, 22));
    round_ring(middle, 1.5 * s, line, BRASS_LIGHT, BRASS_DARK);
    round_ring(inset(r, b * 0.78), s, line, BRASS_DARK, BRASS_LIGHT);
    round_ring(inset(r, b * 0.98), s, (s * 1.2).max(1.0), faded(OUTLINE, 0.9), faded(OUTLINE, 0.6));
    // A fine gold thread set a little way in.
    if r.w > b * 6.0 && r.h > b * 6.0 {
        round_ring(inset(r, b * 1.45), 2.0 * s, s.max(1.0), faded(GOLD, 0.34), faded(GOLD, 0.16));
        let arm = (b * 2.6).min(r.h * 0.22).min(r.w * 0.22);
        let thick = b * 0.62;
        for (corner, dx, dy) in [
            (vec2(r.x + line, r.y + line), 1.0, 1.0),
            (vec2(r.right() - line, r.y + line), -1.0, 1.0),
            (vec2(r.x + line, r.bottom() - line), 1.0, -1.0),
            (vec2(r.right() - line, r.bottom() - line), -1.0, -1.0),
        ] {
            bracket(corner, dx, dy, arm, thick);
        }
    }
}

/// Parchment inside a carved frame.
pub fn panel(r: Rect, s: f32) {
    drop_shadow(r, 3.0 * s, 12.0 * s, 0.30);
    parchment(r, s);
    frame(r, s);
}

/// Dark walnut inside a carved frame.
pub fn wood_panel(r: Rect, s: f32) {
    drop_shadow(r, 3.0 * s, 12.0 * s, 0.38);
    wood(r, s);
    frame(r, s);
}

/// A recess in a panel: dark, with a shadowed upper lip and a lit lower one. `px` is about
/// two design units in screen pixels.
pub fn well(r: Rect, px: f32) {
    let radius = px * 3.0;
    round_rect(
        r,
        radius,
        Color::new(0.045, 0.026, 0.018, 0.80),
        Color::new(0.095, 0.058, 0.040, 0.68),
    );
    round_ring(r, radius, (px * 0.6).max(1.0), faded(OUTLINE, 0.95), faded(CREAM, 0.20));
    round_ring(inset(r, px * 0.6), radius, (px * 0.5).max(1.0), faded(BRASS_DARK, 0.30), faded(BRASS, 0.22));
}

/// A brass picture frame just inside `r`, about five `px` wide, with corner studs.
pub fn brass_frame(r: Rect, px: f32) {
    round_ring(r, px * 1.5, px, OUTLINE, OUTLINE);
    round_ring(inset(r, px), px, px * 2.0, BRASS_LIGHT, BRASS_DARK);
    round_ring(inset(r, px * 3.0), px * 0.5, px, BRASS_DARK, BRASS_LIGHT);
    round_ring(inset(r, px * 4.0), 0.0, px, OUTLINE, OUTLINE);
    if r.w > px * 24.0 {
        for x in [r.x + px * 2.5, r.right() - px * 2.5] {
            for y in [r.y + px * 2.5, r.bottom() - px * 2.5] {
                stud(vec2(x, y), px * 2.4);
            }
        }
    }
}

/// A glowing gold edge for something chosen or highlighted.
pub fn gold_edge(r: Rect, px: f32) {
    halo(r, px * 3.0, px * 3.0, faded(GOLD, 0.30));
    round_ring(r, px * 3.0, px * 1.3, GOLD, BRASS);
}

/// A raised, rounded button face.
pub fn plaque(r: Rect, look: Look, s: f32) {
    let radius = (r.h * 0.18).min(9.0 * s);
    match look {
        Look::Hover => halo(r, radius, 10.0 * s, faded(GOLD, 0.45)),
        Look::Pressed | Look::Chosen => {}
        _ => drop_shadow(r, radius, 5.0 * s, 0.40),
    }
    let (top, bottom) = match look {
        Look::Idle => (rgb(110, 73, 43), rgb(60, 38, 23)),
        Look::Hover => (rgb(150, 100, 52), rgb(86, 53, 27)),
        Look::Pressed => (rgb(48, 30, 18), rgb(82, 53, 31)),
        Look::Chosen => (rgb(168, 84, 34), rgb(104, 42, 18)),
        Look::Dull => (rgb(66, 56, 47), rgb(46, 38, 32)),
    };
    round_rect(r, radius, top, bottom);
    // The gloss across the upper half.
    if look != Look::Pressed {
        let gloss = Rect::new(r.x + 3.0 * s, r.y + 2.5 * s, r.w - 6.0 * s, r.h * 0.42);
        round_rect(gloss, radius * 0.7, faded(CREAM, 0.13), faded(CREAM, 0.02));
    }
    let (rim_top, rim_bottom) = match look {
        Look::Chosen | Look::Hover => (BRASS_LIGHT, BRASS),
        Look::Dull => (rgb(122, 108, 88), rgb(76, 66, 54)),
        _ => (rgb(216, 176, 100), BRASS_DARK),
    };
    round_ring(r, radius, (2.0 * s).max(1.0), rim_top, rim_bottom);
    round_ring(inset(r, (2.0 * s).max(1.0)), radius, (1.4 * s).max(1.0), faded(OUTLINE, 0.65), faded(OUTLINE, 0.35));
}

/// The soft shadow under a token; `radius` is its half-width.
pub fn ground_shadow(centre: Vec2, radius: f32) {
    soft_ellipse(centre, radius * 1.15, radius * 0.42, Color::new(0.02, 0.03, 0.0, 0.55));
}

/// A breathing gold halo for whatever is selected.
pub fn glow_ring(centre: Vec2, radius: f32, time: f32) {
    let breath = 1.0 + 0.05 * (time * 3.0).sin();
    for (grow, alpha) in [(1.22, 0.14), (1.12, 0.30), (1.02, 0.95), (0.94, 0.30)] {
        draw_circle_lines(centre.x, centre.y, radius * grow * breath, radius * 0.13, faded(GOLD, alpha));
    }
}

/// A rippling swallow-tailed cloth flying to the right from a pole; `top` is its upper
/// corner at the pole.
pub fn pennant(top: Vec2, length: f32, height: f32, color: Color, time: f32, phase: f32) {
    const PIECES: usize = 8;
    let edge = |i: usize| {
        let along = i as f32 / PIECES as f32;
        let lift = wave(along, time + phase) * length;
        let x = top.x + along * length;
        // The cloth narrows towards its end.
        let taper = along * height * 0.18;
        (vec2(x, top.y + lift + taper), vec2(x, top.y + lift + height - taper))
    };
    // Folds catch the light as the cloth moves.
    let lit = |i: usize| {
        let along = i as f32 / PIECES as f32;
        let fold = ((along * 6.0 - (time + phase) * 5.0).cos() * along.min(0.6)).clamp(-1.0, 1.0);
        if fold > 0.0 {
            mix(color, CREAM, fold * 0.35)
        } else {
            mix(color, OUTLINE, -fold * 0.55)
        }
    };
    let shade = |c: Color| mix(c, OUTLINE, 0.32);
    for i in 0..PIECES {
        let (a, b) = edge(i);
        let (c, d) = edge(i + 1);
        if i + 1 == PIECES {
            // The notch: both tips run on while the middle stays behind.
            let middle = (c + d) * 0.5 - vec2(length * 0.14, 0.0);
            draw_triangle(a, c, middle, lit(i));
            draw_triangle(b, d, middle, shade(lit(i)));
            draw_triangle(a, b, middle, lit(i));
        } else {
            quad([a, c, d, b], [lit(i), lit(i + 1), shade(lit(i + 1)), shade(lit(i))]);
        }
        let thread = (height * 0.07).max(1.0);
        draw_line(a.x, a.y, c.x, c.y, thread, BRASS_LIGHT);
        draw_line(b.x, b.y, d.x, d.y, thread, BRASS_DARK);
    }
}

/// Sideways ripple of a waving cloth at `along` (0 at the pole, 1 at the free end),
/// as a fraction of its length.
pub fn wave(along: f32, time: f32) -> f32 {
    let along = along.clamp(0.0, 1.0);
    (along * 6.0 - time * 5.0).sin() * 0.12 * along
}

/// Gentle idle bob in -1..1; `phase` keeps neighbours out of step.
pub fn bob(time: f32, phase: f32) -> f32 {
    (time * 2.2 + phase).sin()
}

/// How a button plaque should look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Idle,
    Hover,
    Pressed,
    Chosen,
    Dull,
}

pub fn button_look(lit: bool, hovered: bool, held: bool, chosen: bool) -> Look {
    match (lit, chosen, hovered, held) {
        (_, true, _, _) => Look::Chosen,
        (false, ..) => Look::Dull,
        (true, false, true, true) => Look::Pressed,
        (true, false, true, false) => Look::Hover,
        _ => Look::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloth_is_still_at_the_pole_and_ripples_within_bounds_further_out() {
        for step in 0..100 {
            let t = step as f32 * 0.13;
            assert_eq!(wave(0.0, t), 0.0);
            assert!(wave(1.0, t).abs() <= 0.2);
        }
        assert_ne!(wave(1.0, 0.0), wave(1.0, 0.4));
    }

    #[test]
    fn bob_stays_in_range_and_depends_on_phase() {
        assert!((0..100).all(|i| bob(i as f32 * 0.1, 1.0).abs() <= 1.0));
        assert_ne!(bob(1.0, 0.0), bob(1.0, 2.0));
    }

    #[test]
    fn button_looks() {
        assert_eq!(button_look(true, false, false, false), Look::Idle);
        assert_eq!(button_look(true, true, false, false), Look::Hover);
        assert_eq!(button_look(true, true, true, false), Look::Pressed);
        // Holding the mouse elsewhere does not press this button.
        assert_eq!(button_look(true, false, true, false), Look::Idle);
        assert_eq!(button_look(true, true, false, true), Look::Chosen);
        assert_eq!(button_look(false, true, true, false), Look::Dull);
    }

    #[test]
    fn a_rounded_outline_stays_inside_its_rectangle() {
        let r = Rect::new(10.0, 20.0, 40.0, 12.0);
        let path = round_path(r, 100.0);
        assert!(path.iter().all(|p| p.x >= 9.99 && p.x <= 50.01 && p.y >= 19.99 && p.y <= 32.01));
        // Outlines with different radii pair up point for point.
        assert_eq!(path.len(), round_path(r, 0.0).len());
    }

    #[test]
    fn mixing_runs_between_the_two_colours() {
        assert_eq!(mix(BLACK, WHITE, 0.0), BLACK);
        assert_eq!(mix(BLACK, WHITE, 2.0), WHITE);
    }
}
