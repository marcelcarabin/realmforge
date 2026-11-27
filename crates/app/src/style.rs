//! Shared look: palette, wood-and-brass frames, parchment, plaque buttons, shadows. Used by every screen.
//!
//! The one place colours and ornaments are defined. Frames and wells here are drawn from
//! shapes in whole-pixel blocks so that they sit well beside the sprite art.

// Shared by the world and battle screens; neither uses all of it.
#![allow(dead_code)]

use macroquad::prelude::*;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

/// Behind everything.
pub const BACKDROP: Color = rgb(26, 17, 11);
pub const WOOD: Color = rgb(62, 35, 18);
pub const WOOD_DEEP: Color = rgb(36, 20, 10);
pub const WOOD_GRAIN: Color = rgb(98, 60, 30);
pub const BRASS: Color = rgb(190, 145, 62);
pub const BRASS_DARK: Color = rgb(104, 74, 28);
/// Highlights, and headings on dark ground.
pub const GOLD: Color = rgb(246, 200, 86);
/// Text on dark ground.
pub const CREAM: Color = rgb(245, 233, 196);
pub const PARCHMENT: Color = rgb(232, 217, 176);
/// Rows and wells set into parchment.
pub const PARCHMENT_SHADE: Color = rgb(214, 195, 150);
/// Text on parchment.
pub const INK: Color = rgb(58, 35, 17);
pub const INK_FAINT: Color = rgb(108, 81, 50);
/// Headings on parchment.
pub const RUBRIC: Color = rgb(134, 42, 20);
pub const LEAF: Color = rgb(38, 98, 30);
pub const WAX: Color = rgb(156, 30, 20);
pub const OUTLINE: Color = rgb(24, 14, 9);
const SHADOW: Color = Color::new(0.0, 0.0, 0.0, 0.34);

/// Secondary text on dark ground.
pub const TAN: Color = rgb(214, 188, 148);
/// "Yes" and "no" on dark ground.
pub const GOOD: Color = rgb(168, 218, 92);
pub const BAD: Color = rgb(250, 146, 122);
/// Laid over a wooden sprite panel to deepen it, so that light text reads well.
pub const PANEL_SHADE: Color = Color::new(0.10, 0.05, 0.04, 0.46);

/// A recess in a panel: dark, with a shadowed upper lip and a lit lower one. `px` is the
/// size of one art pixel.
pub fn well(r: Rect, px: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.08, 0.04, 0.03, 0.52));
    draw_rectangle(r.x, r.y, r.w, px, faded(OUTLINE, 0.85));
    draw_rectangle(r.x, r.y, px, r.h, faded(OUTLINE, 0.55));
    draw_rectangle(r.x, r.y + r.h - px, r.w, px, faded(CREAM, 0.22));
    draw_rectangle(r.x + r.w - px, r.y, px, r.h, faded(CREAM, 0.12));
}

/// The four bars of a rectangular ring `width` thick, just inside `r`.
fn ring(r: Rect, width: f32, color: Color) {
    draw_rectangle(r.x, r.y, r.w, width, color);
    draw_rectangle(r.x, r.y + r.h - width, r.w, width, color);
    draw_rectangle(r.x, r.y + width, width, r.h - 2.0 * width, color);
    draw_rectangle(r.x + r.w - width, r.y + width, width, r.h - 2.0 * width, color);
}

fn inset(r: Rect, by: f32) -> Rect {
    Rect::new(r.x + by, r.y + by, r.w - 2.0 * by, r.h - 2.0 * by)
}

/// A stepped brass picture frame just inside `r`, five art pixels wide, with corner rivets.
pub fn brass_frame(r: Rect, px: f32) {
    ring(r, px, OUTLINE);
    ring(inset(r, px), px, GOLD);
    ring(inset(r, 2.0 * px), px, BRASS);
    ring(inset(r, 3.0 * px), px, BRASS_DARK);
    ring(inset(r, 4.0 * px), px, OUTLINE);
    for x in [r.x, r.x + r.w - 5.0 * px] {
        for y in [r.y, r.y + r.h - 5.0 * px] {
            draw_rectangle(x, y, 5.0 * px, 5.0 * px, OUTLINE);
            draw_rectangle(x + px, y + px, 3.0 * px, 3.0 * px, BRASS);
            draw_rectangle(x + px, y + px, 2.0 * px, 2.0 * px, GOLD);
            draw_rectangle(x + px, y + px, px, px, CREAM);
        }
    }
}

/// A two-line brass edge for something chosen or highlighted.
pub fn gold_edge(r: Rect, px: f32) {
    ring(r, px, GOLD);
    ring(inset(r, px), px, BRASS_DARK);
}

/// Width of a frame around a panel of this size.
fn border(r: Rect, s: f32) -> f32 {
    (8.0 * s).min(r.w.min(r.h) * 0.14)
}

fn faded(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

/// A plank surface with wavering grain.
pub fn wood(r: Rect, s: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, WOOD);
    let gap = (5.0 * s).max(3.0);
    let mut y = r.y + gap * 0.5;
    let mut i = 0u32;
    while y < r.y + r.h {
        let shift = (i.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
        let start = r.x + shift * r.w * 0.4;
        let length = (r.w - (start - r.x)) * (0.45 + shift * 0.55);
        let color = if i.is_multiple_of(3) { WOOD_DEEP } else { WOOD_GRAIN };
        draw_line(start, y, start + length, y + (shift - 0.5) * gap, s.max(1.0), faded(color, 0.55));
        y += gap;
        i += 1;
    }
}

/// Aged paper: flecks and darkened edges.
pub fn parchment(r: Rect, s: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, PARCHMENT);
    let flecks = ((r.w * r.h / (s * s).max(0.01)) / 2200.0).min(260.0) as u32;
    for i in 0..flecks {
        let a = i.wrapping_mul(2_654_435_761);
        let b = i.wrapping_mul(1_597_334_677).wrapping_add(0x9e37);
        let x = r.x + (a >> 16) as f32 / 65_536.0 * (r.w - 3.0 * s).max(0.0);
        let y = r.y + (b >> 16) as f32 / 65_536.0 * (r.h - 2.0 * s).max(0.0);
        draw_rectangle(x, y, (1.0 + (a % 3) as f32) * s, 1.4 * s, faded(INK_FAINT, 0.16));
    }
    for ring in 0..3 {
        let inset = ring as f32 * 2.0 * s;
        draw_rectangle_lines(
            r.x + inset,
            r.y + inset,
            r.w - 2.0 * inset,
            r.h - 2.0 * inset,
            4.0 * s,
            faded(BRASS_DARK, 0.20 - ring as f32 * 0.055),
        );
    }
}

/// A brass ornament in a corner; `(dx, dy)` point into the framed area.
fn flourish(corner: Vec2, dx: f32, dy: f32, size: f32) {
    let at = |x: f32, y: f32| corner + vec2(x * dx, y * dy) * size;
    draw_triangle(at(0.0, 0.0), at(1.9, 0.0), at(0.0, 1.9), BRASS_DARK);
    draw_triangle(at(0.15, 0.15), at(1.45, 0.15), at(0.15, 1.45), BRASS);
    // A curl running along each edge, ending in a bead.
    let curl = [(1.4, 0.55), (2.1, 0.95), (2.8, 0.85), (3.1, 0.45), (2.7, 0.25), (2.45, 0.5)];
    for pair in curl.windows(2) {
        let [(ax, ay), (bx, by)] = [pair[0], pair[1]];
        for (a, b) in [(at(ax, ay), at(bx, by)), (at(ay, ax), at(by, bx))] {
            draw_line(a.x, a.y, b.x, b.y, size * 0.2, GOLD);
        }
    }
    for bead in [at(3.6, 0.45), at(0.45, 3.6)] {
        draw_circle(bead.x, bead.y, size * 0.2, GOLD);
    }
    let stud = at(0.55, 0.55);
    draw_circle(stud.x, stud.y, size * 0.45, BRASS_DARK);
    draw_circle(stud.x, stud.y, size * 0.3, GOLD);
}

/// A brass-edged wooden frame around `r`'s own edge, without touching the middle.
pub fn frame(r: Rect, s: f32) {
    let b = border(r, s);
    for side in [
        Rect::new(r.x, r.y, r.w, b),
        Rect::new(r.x, r.y + r.h - b, r.w, b),
        Rect::new(r.x, r.y + b, b, r.h - 2.0 * b),
        Rect::new(r.x + r.w - b, r.y + b, b, r.h - 2.0 * b),
    ] {
        draw_rectangle(side.x, side.y, side.w, side.h, WOOD);
    }
    draw_line(r.x, r.y + b * 0.5, r.x + r.w, r.y + b * 0.5, s, faded(WOOD_GRAIN, 0.8));
    draw_line(r.x, r.y + r.h - b * 0.5, r.x + r.w, r.y + r.h - b * 0.5, s, faded(WOOD_GRAIN, 0.8));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0 * s, BRASS);
    draw_rectangle_lines(r.x + b - s, r.y + b - s, r.w - 2.0 * (b - s), r.h - 2.0 * (b - s), 2.5 * s, BRASS);
    let size = (b * 0.95).min(r.h * 0.12);
    flourish(vec2(r.x, r.y), 1.0, 1.0, size);
    flourish(vec2(r.x + r.w, r.y), -1.0, 1.0, size);
    flourish(vec2(r.x, r.y + r.h), 1.0, -1.0, size);
    flourish(vec2(r.x + r.w, r.y + r.h), -1.0, -1.0, size);
}

/// Parchment inside a carved frame.
pub fn panel(r: Rect, s: f32) {
    parchment(r, s);
    frame(r, s);
}

/// A bevelled, gold-trimmed button face.
pub fn plaque(r: Rect, look: Look, s: f32) {
    if look == Look::Hover {
        for ring in 1..=3 {
            let grow = ring as f32 * 1.6 * s;
            let glow = faded(GOLD, 0.34 - ring as f32 * 0.09);
            draw_rectangle_lines(r.x - grow, r.y - grow, r.w + 2.0 * grow, r.h + 2.0 * grow, 3.0 * s, glow);
        }
    } else if look != Look::Pressed {
        draw_rectangle(r.x + 2.0 * s, r.y + 3.0 * s, r.w, r.h, SHADOW);
    }
    let (top, bottom) = match look {
        Look::Idle => (rgb(108, 64, 31), rgb(78, 44, 21)),
        Look::Hover => (rgb(138, 86, 40), rgb(98, 57, 26)),
        Look::Pressed => (rgb(60, 34, 17), rgb(88, 52, 25)),
        Look::Chosen => (rgb(128, 50, 22), rgb(160, 74, 30)),
        Look::Dull => (rgb(112, 98, 78), rgb(94, 82, 66)),
    };
    draw_rectangle(r.x, r.y, r.w, r.h * 0.5, top);
    draw_rectangle(r.x, r.y + r.h * 0.5, r.w, r.h * 0.5, bottom);
    let sunk = matches!(look, Look::Pressed | Look::Chosen);
    let (light, dark) = (faded(CREAM, 0.45), faded(OUTLINE, 0.7));
    let (upper, lower) = if sunk { (dark, light) } else { (light, dark) };
    let e = 3.0 * s;
    draw_rectangle(r.x, r.y, r.w, e, upper);
    draw_rectangle(r.x, r.y, e, r.h, upper);
    draw_rectangle(r.x, r.y + r.h - e, r.w, e, lower);
    draw_rectangle(r.x + r.w - e, r.y, e, r.h, lower);
    let trim = match look {
        Look::Chosen | Look::Hover => GOLD,
        Look::Dull => rgb(132, 120, 98),
        _ => BRASS,
    };
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.5 * s, trim);
    for x in [r.x + 6.0 * s, r.x + r.w - 6.0 * s] {
        draw_circle(x, r.y + r.h * 0.5, 1.8 * s, trim);
    }
}

/// The soft oval under a token; `radius` is its half-width.
pub fn ground_shadow(centre: Vec2, radius: f32) {
    draw_ellipse(centre.x, centre.y, radius, radius * 0.38, 0.0, SHADOW);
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
    const PIECES: usize = 6;
    let edge = |i: usize| {
        let along = i as f32 / PIECES as f32;
        let lift = wave(along, time + phase) * length;
        let x = top.x + along * length;
        // The cloth narrows towards its end.
        let taper = along * height * 0.18;
        (vec2(x, top.y + lift + taper), vec2(x, top.y + lift + height - taper))
    };
    for i in 0..PIECES {
        let (a, b) = edge(i);
        let (c, d) = edge(i + 1);
        if i + 1 == PIECES {
            // The notch: both tips run on while the middle stays behind.
            let middle = (c + d) * 0.5 - vec2(length * 0.14, 0.0);
            draw_triangle(a, c, middle, color);
            draw_triangle(b, d, middle, color);
            draw_triangle(a, b, middle, color);
        } else {
            draw_triangle(a, b, c, color);
            draw_triangle(b, d, c, color);
        }
        draw_line(a.x, a.y, c.x, c.y, height * 0.07, OUTLINE);
        draw_line(b.x, b.y, d.x, d.y, height * 0.07, OUTLINE);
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
}
