//! Creature tokens, drawn from shapes: a banner-coloured body whose crest shows the tier,
//! with wings for flyers, a bow for shooters and a long oval for two-hex creatures.

use macroquad::prelude::*;
use realm_combat::{BattleStack, Side};
use realm_core::Ability;

fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

/// Body, rim and crest colours of a side: kiln red for the attacker, deep teal for the
/// defender.
pub fn side_colors(side: Side) -> (Color, Color, Color) {
    match side {
        Side::Attacker => (
            Color::from_rgba(166, 62, 44, 255),
            Color::from_rgba(244, 163, 92, 255),
            Color::from_rgba(208, 96, 58, 255),
        ),
        Side::Defender => (
            Color::from_rgba(34, 96, 112, 255),
            Color::from_rgba(126, 214, 205, 255),
            Color::from_rgba(52, 134, 146, 255),
        ),
    }
}

/// "Forge Thrower" becomes "FT", "Sprout" becomes "Sp".
fn monogram(name: &str) -> String {
    let mut words = name.split_whitespace();
    match (words.next(), words.next()) {
        (Some(a), Some(b)) => a.chars().take(1).chain(b.chars().take(1)).collect(),
        (Some(a), None) => a.chars().take(2).collect(),
        _ => String::new(),
    }
}

/// The inner shape that marks a tier, from a disc (1) to an eight-point sun (7).
fn crest(center: Vec2, radius: f32, tier: u8, color: Color) {
    let poly = |sides, r, turn| draw_poly(center.x, center.y, sides, r, turn, color);
    match tier {
        0 | 1 => poly(24, radius * 0.85, 0.0),
        2 => poly(3, radius * 1.15, -90.0),
        3 => poly(4, radius, 45.0),
        4 => poly(4, radius * 1.15, 0.0),
        5 => poly(5, radius * 1.05, -90.0),
        6 => poly(6, radius, 0.0),
        _ => {
            poly(4, radius * 1.2, 0.0);
            poly(4, radius * 1.2, 45.0);
        }
    }
}

fn wings(center: Vec2, half_width: f32, radius: f32, color: Color) {
    for side in [-1.0, 1.0] {
        let root = center + vec2(side * half_width * 0.8, 0.0);
        // Three feathers fanning outwards and up.
        for (i, (reach, lift)) in [(0.62, -0.62), (0.58, -0.28), (0.46, 0.04)]
            .iter()
            .enumerate()
        {
            let y = (i as f32 - 1.0) * radius * 0.2;
            draw_triangle(
                root + vec2(0.0, y - radius * 0.16),
                root + vec2(side * radius * reach, radius * lift),
                root + vec2(0.0, y + radius * 0.12),
                color,
            );
        }
    }
}

fn bow(center: Vec2, radius: f32, facing: f32, color: Color) {
    let point = |step: i32| {
        let angle = (step as f32 * 16.0).to_radians();
        center + vec2(facing * angle.cos(), angle.sin()) * radius
    };
    let thick = (radius * 0.18).max(1.5);
    for step in -4..4 {
        let (a, b) = (point(step), point(step + 1));
        draw_line(a.x, a.y, b.x, b.y, thick, color);
    }
    let (top, bottom) = (point(-4), point(4));
    draw_line(top.x, top.y, bottom.x, bottom.y, thick * 0.4, color);
    let tail = center - vec2(facing * radius * 0.2, 0.0);
    let tip = center + vec2(facing * radius * 1.5, 0.0);
    draw_line(tail.x, tail.y, tip.x, tip.y, thick * 0.6, color);
    draw_triangle(
        tip + vec2(facing * radius * 0.35, 0.0),
        tip + vec2(0.0, -radius * 0.25),
        tip + vec2(0.0, radius * 0.25),
        color,
    );
}

/// How a token looks right now.
pub struct TokenPose {
    /// Pixel centre of the front hex.
    pub front: Vec2,
    /// Pixel centre of the rear hex of a two-hex creature.
    pub rear: Option<Vec2>,
    /// Hex radius in pixels.
    pub radius: f32,
    pub opacity: f32,
}

/// Draws the creature itself, without its count or health.
pub fn draw_body(stack: &BattleStack, pose: &TokenPose) {
    let r = pose.radius;
    let a = pose.opacity;
    let (body, rim, inner) = side_colors(stack.side);
    let facing = match stack.side {
        Side::Attacker => 1.0,
        Side::Defender => -1.0,
    };
    let center = pose
        .rear
        .map_or(pose.front, |rear| (pose.front + rear) * 0.5);
    let (half_w, half_h) = match pose.rear {
        Some(_) => (r * 1.52, r * 0.62),
        None => (r * 0.62, r * 0.62),
    };
    let shadow = Color::new(0.0, 0.0, 0.0, 0.35 * a);
    draw_ellipse(center.x, center.y + r * 0.5, half_w, r * 0.24, 0.0, shadow);
    if stack.stats.has(Ability::Flying) {
        // A long body would hide side wings, so its wings are bigger and sit higher.
        let (root, spread, size) = match pose.rear {
            Some(_) => (center - vec2(0.0, r * 0.4), r * 0.9, r * 1.2),
            None => (center, half_w, r),
        };
        wings(root, spread, size, faded(rim, 0.9 * a));
    }
    draw_ellipse(center.x, center.y, half_w, half_h, 0.0, faded(rim, a));
    let edge = r * 0.08;
    draw_ellipse(
        center.x,
        center.y,
        half_w - edge,
        half_h - edge,
        0.0,
        faded(body, a),
    );
    crest(center, r * 0.44, stack.stats.tier, faded(inner, a));
    if pose.rear.is_some() {
        // Haunch studs along a long body.
        for offset in [-0.95, 0.95] {
            draw_circle(
                center.x + offset * r,
                center.y,
                r * 0.13,
                faded(rim, 0.7 * a),
            );
        }
    }
    let text = monogram(&stack.stats.name);
    let size = (r * 0.62).max(10.0);
    let measured = measure_text(&text, None, size as u16, 1.0);
    draw_text(
        &text,
        center.x - measured.width * 0.5,
        center.y + measured.offset_y * 0.5,
        size,
        faded(WHITE, a),
    );
    if stack.stats.has(Ability::Ranged) {
        let ammo = if stack.can_shoot() {
            Color::from_rgba(250, 232, 170, 255)
        } else {
            GRAY
        };
        let at = center + vec2(-facing * half_w * 0.55, -r * 0.52);
        bow(at, r * 0.24, facing, faded(ammo, a));
    }
}

/// Draws the count badge and health bar under the front of a token. `health` is the share of
/// the stack's starting hit points still left.
pub fn draw_badge(stack: &BattleStack, pose: &TokenPose, count: i64, health: f32) {
    let r = pose.radius;
    let a = pose.opacity;
    let (_, rim, _) = side_colors(stack.side);
    let text = count.to_string();
    let size = (r * 0.55).max(11.0);
    let measured = measure_text(&text, None, size as u16, 1.0);
    let width = (measured.width + r * 0.22).max(r * 0.6);
    let lean = match stack.side {
        Side::Attacker => r * 0.3,
        Side::Defender => -r * 0.3,
    };
    let x = pose.front.x + lean - width * 0.5;
    let y = pose.front.y + r * 0.24;
    draw_rectangle(
        x,
        y,
        width,
        r * 0.48,
        Color::new(0.07, 0.06, 0.09, 0.92 * a),
    );
    draw_rectangle_lines(x, y, width, r * 0.48, 2.0, faded(rim, a));
    draw_text(
        &text,
        x + (width - measured.width) * 0.5,
        y + r * 0.24 + size * 0.28,
        size,
        faded(WHITE, a),
    );
    let health = health.clamp(0.0, 1.0);
    let bar = Rect::new(
        pose.front.x - r * 0.55,
        pose.front.y + r * 0.75,
        r * 1.1,
        r * 0.13,
    );
    draw_rectangle(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        Color::new(0.0, 0.0, 0.0, 0.7 * a),
    );
    let fill = Color::new(0.9 - 0.6 * health, 0.25 + 0.55 * health, 0.22, a);
    draw_rectangle(bar.x, bar.y, bar.w * health, bar.h, fill);
}

#[cfg(test)]
mod tests {
    use super::monogram;

    #[test]
    fn monograms_take_two_initials_or_two_letters() {
        assert_eq!(monogram("Forge Thrower"), "FT");
        assert_eq!(monogram("Sprout"), "Sp");
        assert_eq!(monogram(""), "");
    }
}
