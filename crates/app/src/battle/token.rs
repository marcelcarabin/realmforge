//! Creatures standing on the field: sprite, shadow, selection ring, count plaque and health.

use super::digits;
use crate::sprites::{SpriteRef, Sprites};
use crate::style;
use macroquad::prelude::*;
use realm_combat::{BattleStack, Side};
use realm_core::{Ability, PlayerId};

/// Seconds each idle frame lasts, matching [`Sprites::draw_sprite`].
const FRAME_SECONDS: f32 = 0.5;

/// A colour with its alpha scaled.
pub fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

/// The colour a side flies: its owner's, matching the adventure map, or grey for the wild.
pub fn banner_color(owner: Option<PlayerId>) -> Color {
    match owner.map(|p| p.0 % 4) {
        Some(0) => Color::new(0.82, 0.18, 0.22, 1.0),
        Some(1) => Color::new(0.20, 0.46, 0.92, 1.0),
        Some(2) => Color::new(0.93, 0.64, 0.10, 1.0),
        Some(_) => Color::new(0.58, 0.30, 0.82, 1.0),
        None => Color::new(0.62, 0.62, 0.60, 1.0),
    }
}

/// The atlas draws creatures facing left, so the attacker, on the left, is mirrored.
pub fn mirrored(side: Side) -> bool {
    side == Side::Attacker
}

/// Whole screen pixels per source pixel for a creature on hexes of `radius`. Two-hex
/// creatures are drawn two steps larger.
pub fn creature_scale(radius: f32, large: bool) -> f32 {
    let normal = (radius * 1.732 * 1.1 / 16.0).round().clamp(1.0, 8.0);
    if large {
        normal + (normal * 0.5).round().max(1.0)
    } else {
        normal
    }
}

/// Draws a sprite with its bottom centre at `feet`, optionally mirrored.
pub fn stand(
    sprites: &Sprites,
    art: &SpriteRef<'_>,
    feet: Vec2,
    scale: f32,
    flip: bool,
    time: f32,
    tint: Color,
) {
    let size = art.size * scale;
    let at = vec2(feet.x - size.x * 0.5, feet.y - size.y).round();
    if !flip {
        sprites.draw_sprite(art, at.x, at.y, scale, time, tint);
        return;
    }
    let frame = (time.max(0.0) / FRAME_SECONDS) as usize % 2;
    draw_texture_ex(
        art.texture,
        at.x,
        at.y,
        tint,
        DrawTextureParams {
            dest_size: Some(size),
            source: Some(art.frames[frame]),
            flip_x: true,
            ..Default::default()
        },
    );
}

/// A soft oval on the ground.
pub fn shadow(centre: Vec2, half_width: f32, opacity: f32) {
    draw_ellipse(
        centre.x,
        centre.y,
        half_width,
        half_width * 0.34,
        0.0,
        Color::new(0.03, 0.05, 0.01, 0.42 * opacity),
    );
}

/// How a creature looks right now.
pub struct TokenPose {
    /// Pixel centre of the front hex.
    pub front: Vec2,
    /// Pixel centre of the rear hex of a two-hex creature.
    pub rear: Option<Vec2>,
    /// Hex radius in pixels.
    pub radius: f32,
    pub opacity: f32,
}

impl TokenPose {
    /// Middle of everything the creature covers.
    pub fn middle(&self) -> Vec2 {
        self.rear
            .map_or(self.front, |rear| (self.front + rear) * 0.5)
    }

    /// Where its feet touch the ground.
    pub fn feet(&self) -> Vec2 {
        self.middle() + vec2(0.0, self.radius * 0.40)
    }

    fn half_width(&self) -> f32 {
        let one = self.radius * 0.62;
        if self.rear.is_some() {
            one + self.radius * 0.8
        } else {
            one
        }
    }
}

/// The gold ring around the feet of the stack that is to act.
pub fn active_ring(pose: &TokenPose, time: f32) {
    let c = pose.feet() - vec2(0.0, pose.radius * 0.08);
    let breath = 1.0 + 0.06 * (time * 3.5).sin();
    let (w, h) = (
        pose.half_width() * 1.3 * breath,
        pose.radius * 0.42 * breath,
    );
    let r = pose.radius;
    draw_ellipse(c.x, c.y, w, h, 0.0, faded(style::GOLD, 0.30));
    draw_ellipse_lines(
        c.x,
        c.y,
        w * 1.08,
        h * 1.12,
        0.0,
        r * 0.2,
        faded(style::GOLD, 0.28),
    );
    draw_ellipse_lines(c.x, c.y, w, h, 0.0, r * 0.1 + 1.0, style::OUTLINE);
    draw_ellipse_lines(c.x, c.y, w, h, 0.0, r * 0.07, style::GOLD);
}

/// Draws the creature and its shadow. `lift` raises the sprite, for the active stack's bob.
pub fn draw_body(sprites: &Sprites, stack: &BattleStack, pose: &TokenPose, lift: f32, time: f32) {
    let a = pose.opacity;
    let feet = pose.feet();
    shadow(
        feet - vec2(0.0, pose.radius * 0.06),
        pose.half_width() * 0.9,
        a,
    );
    let flying = stack.stats.has(Ability::Flying);
    let hover = if flying { pose.radius * 0.16 } else { 0.0 };
    let scale = creature_scale(pose.radius, stack.stats.has(Ability::Large));
    // Out of step with its neighbours, so the ranks do not twitch as one.
    let clock = time + stack.id.0 as f32 * 0.17;
    // A dying stack sinks as it fades.
    let sink = (1.0 - a) * pose.radius * 0.35;
    stand(
        sprites,
        &sprites.unit(&stack.stats.id),
        feet + vec2(0.0, sink - hover - lift),
        scale,
        mirrored(stack.side),
        clock,
        faded(WHITE, a),
    );
}

/// The parchment count plaque and the health bar below a creature. `health` is the share of
/// the stack's starting hit points still left.
pub fn draw_plaque(stack: &BattleStack, pose: &TokenPose, color: Color, count: i64, health: f32) {
    let r = pose.radius;
    let a = pose.opacity;
    let pixel = (r / 18.0).round().max(1.0);
    let number = digits::size(count, pixel);
    let stripe = 2.0 * pixel;
    let height = number.y + 2.0 * pixel + 2.0;
    let width = (number.x + stripe + 5.0 * pixel).max(r * 0.8).round();
    // Under the middle of a two-hex creature, so that it is clearly its own.
    let lean = match stack.side {
        _ if pose.rear.is_some() => 0.0,
        Side::Attacker => r * 0.26,
        Side::Defender => -r * 0.26,
    };
    let x = (pose.middle().x + lean - width * 0.5).round();
    let y = (pose.front.y + r * 0.48).round();
    draw_rectangle(
        x - 2.0,
        y - 2.0,
        width + 4.0,
        height + 4.0,
        faded(style::OUTLINE, a),
    );
    draw_rectangle(x, y, width, height, faded(style::PARCHMENT, a));
    // A stripe in the owner's colour on the side facing home.
    let (stripe_x, shift) = match stack.side {
        Side::Attacker => (x, stripe * 0.5),
        Side::Defender => (x + width - stripe, -stripe * 0.5),
    };
    draw_rectangle(stripe_x, y, stripe, height, faded(color, a));
    digits::draw(
        count,
        vec2(x + width * 0.5 + shift, y + height * 0.5),
        pixel,
        faded(style::INK, a),
    );

    let health = health.clamp(0.0, 1.0);
    let bar = Rect::new(x, y + height + 3.0, width, (r * 0.09).round().max(2.0));
    draw_rectangle(
        bar.x - 2.0,
        bar.y - 1.0,
        bar.w + 4.0,
        bar.h + 2.0,
        faded(style::OUTLINE, 0.9 * a),
    );
    let fill = Color::new(0.92 - 0.55 * health, 0.22 + 0.58 * health, 0.18, a);
    draw_rectangle(bar.x, bar.y, (bar.w * health).round(), bar.h, fill);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_scale_in_whole_steps_and_large_ones_are_bigger() {
        // A 1440x900 window has hexes of about 33 pixels radius.
        assert_eq!(creature_scale(33.0, false), 4.0);
        assert_eq!(creature_scale(33.0, true), 6.0);
        for radius in [1.0, 12.0, 20.0, 47.0, 200.0] {
            let (small, large) = (creature_scale(radius, false), creature_scale(radius, true));
            assert_eq!((small.fract(), large.fract()), (0.0, 0.0));
            assert!(small >= 1.0 && large > small, "{radius}");
        }
    }

    #[test]
    fn only_the_attacker_is_mirrored_to_face_the_enemy() {
        assert!(mirrored(Side::Attacker));
        assert!(!mirrored(Side::Defender));
    }
}
