//! Short particle effects for spells, drawn on each stack a spell lands on.
//!
//! The content has no schools, so a spell's look comes from its effect and, for damage, from
//! its name: the fire spells burn, the rest of the damage spells crackle.

use super::layout::HexLayout;
use super::paint::{disc, faded, polyline, rgb, soft_ellipse};
use macroquad::prelude::*;
use realm_core::{Hex, SpellDef, SpellEffect};
use std::f32::consts::TAU;

/// How long a spell's effect shows on each stack it lands on, in playback seconds.
pub const BURST_SECONDS: f32 = 0.7;

/// What a spell looks like when it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Embers and a flash.
    Fire,
    /// Pale shards that spread out and freeze the target.
    Frost,
    /// A jagged streak down onto the target.
    Lightning,
    /// Motes rising from the target.
    Healing,
    /// A soft glow in one colour.
    Glow(Color),
}

/// The look of a spell. Damage spells with fire in their name burn; other damage crackles.
pub fn style_of(spell: &SpellDef) -> Style {
    match &spell.effect {
        SpellEffect::Damage { .. } if is_fire(spell.id.as_str()) => Style::Fire,
        SpellEffect::Damage { .. } => Style::Lightning,
        SpellEffect::Heal { .. } => Style::Healing,
        SpellEffect::Stun => Style::Frost,
        SpellEffect::BuffAttack { .. } => Style::Glow(rgb(255, 150, 70)),
        SpellEffect::BuffDefense { .. } => Style::Glow(rgb(120, 200, 255)),
        SpellEffect::BuffSpeed { .. } | SpellEffect::Map(_) => Style::Glow(rgb(240, 240, 200)),
    }
}

/// Whether a spell id names a fire spell.
fn is_fire(id: &str) -> bool {
    ["ember", "cinder", "ash", "molten"].iter().any(|word| id.contains(word))
}

/// A pseudo-random number in 0..1, the same for the same `seed` and `i`.
fn unit(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9).wrapping_add(i.wrapping_mul(0x85EB_CA6B));
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Draws the effect of a spell on the hex `at`. `t` runs from 0 at its start to 1 at its end.
pub fn draw(style: Style, layout: &HexLayout, at: Hex, seed: u32, t: f32) {
    let centre = layout.center(at);
    let r = layout.radius;
    let t = t.clamp(0.0, 1.0);
    match style {
        Style::Fire => fire(centre, r, seed, t),
        Style::Frost => frost(centre, r, seed, t),
        Style::Lightning => lightning(centre, r, seed, t),
        Style::Healing => healing(centre, r, seed, t),
        Style::Glow(colour) => glow(centre, r, seed, colour, t),
    }
}

/// A flash and embers that fly out and rise.
fn fire(c: Vec2, r: f32, seed: u32, t: f32) {
    let fade = 1.0 - t;
    soft_ellipse(c, Vec2::splat(r * (0.5 + 0.6 * t)), 0.25, faded(rgb(255, 160, 60), 0.55 * fade));
    for i in 0..12 {
        let angle = unit(seed, i) * TAU;
        let spread = 0.3 + 0.8 * unit(seed, i + 16);
        let rise = 0.5 + 0.9 * unit(seed, i + 32);
        let at = c + vec2(angle.cos(), angle.sin() * 0.6) * r * spread * t
            - vec2(0.0, r * rise * t * 1.3);
        let hot = unit(seed, i + 48);
        let middle = Color::new(1.0, 0.85 - 0.45 * hot, 0.35 * (1.0 - hot), fade);
        let rim = faded(rgb(150, 30, 10), fade);
        disc(at, r * 0.16 * (1.0 - 0.5 * t), middle, rim);
    }
}

/// Pale shards that fly out from the target, and a cold ring.
fn frost(c: Vec2, r: f32, seed: u32, t: f32) {
    let fade = 1.0 - t;
    let ice = faded(rgb(200, 240, 255), fade);
    draw_circle_lines(c.x, c.y, r * (0.35 + 0.5 * t), 2.0, faded(rgb(170, 225, 255), 0.7 * fade));
    for i in 0..8 {
        let turn = i as f32 / 8.0 * TAU + unit(seed, i) * 0.5;
        let dir = vec2(turn.cos(), turn.sin());
        let side = vec2(-dir.y, dir.x);
        let base = c + dir * r * (0.25 + 0.7 * t);
        let len = r * 0.34 * (1.0 - 0.4 * t);
        draw_triangle(
            base + dir * len,
            base + side * len * 0.32,
            base - side * len * 0.32,
            ice,
        );
    }
}

/// A jagged streak that flickers down onto the target.
fn lightning(c: Vec2, r: f32, seed: u32, t: f32) {
    let fade = (1.0 - 1.3 * t).max(0.0);
    if fade <= 0.0 {
        return;
    }
    // The bolt is redrawn in a new shape every few frames, as lightning flickers.
    let flicker = seed.wrapping_add((t * 10.0) as u32);
    let top = c - vec2(0.0, r * 2.4);
    let steps = 6;
    let points: Vec<Vec2> = (0..=steps)
        .map(|k| {
            let frac = k as f32 / steps as f32;
            let jag = (unit(flicker, k) - 0.5) * r * 0.7 * (1.0 - frac * 0.5);
            top.lerp(c, frac) + vec2(jag, 0.0)
        })
        .collect();
    soft_ellipse(c, Vec2::splat(r * 0.6), 0.2, faded(rgb(160, 230, 255), 0.6 * fade));
    polyline(&points, r * 0.09, faded(rgb(90, 160, 255), fade));
    polyline(&points, r * 0.04, faded(rgb(245, 252, 255), fade));
}

/// Gold and green motes rising from the target.
fn healing(c: Vec2, r: f32, seed: u32, t: f32) {
    let fade = 1.0 - t;
    soft_ellipse(c, Vec2::splat(r * 0.7), 0.3, faded(rgb(150, 255, 160), 0.3 * fade));
    for i in 0..7 {
        let x = (unit(seed, i) - 0.5) * r * 1.1;
        let rise = r * (0.3 + 1.5 * t) * (0.6 + 0.4 * unit(seed, i + 9));
        disc(
            c + vec2(x, -rise),
            r * 0.075,
            faded(rgb(255, 240, 170), fade),
            faded(rgb(120, 230, 120), fade),
        );
    }
}

/// A soft glow that swells, with sparks rising from it.
fn glow(c: Vec2, r: f32, seed: u32, colour: Color, t: f32) {
    let fade = 1.0 - t;
    soft_ellipse(c, Vec2::splat(r * (0.6 + 0.5 * t)), 0.35, faded(colour, 0.5 * fade));
    for i in 0..4 {
        let x = (unit(seed, i) - 0.5) * r * 1.2;
        let rise = r * (0.2 + 1.2 * t) * (0.7 + 0.3 * unit(seed, i + 5));
        disc(c + vec2(x, -rise), r * 0.07, faded(WHITE, fade), faded(colour, fade));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::{SpellId, SpellTarget};

    fn spell(id: &str, effect: SpellEffect) -> SpellDef {
        SpellDef {
            id: SpellId::new(id),
            name: id.to_owned(),
            level: 1,
            focus_cost: 1,
            target: SpellTarget::Enemy,
            effect,
            description: String::new(),
        }
    }

    #[test]
    fn damage_spells_burn_when_named_for_fire_and_crackle_otherwise() {
        let fire = spell("ember_spark", SpellEffect::Damage { base: 8, per_arcana: 2 });
        let water = spell("undertow", SpellEffect::Damage { base: 6, per_arcana: 1 });
        assert_eq!(style_of(&fire), Style::Fire);
        assert_eq!(style_of(&water), Style::Lightning);
    }

    #[test]
    fn healing_stuns_and_buffs_have_their_own_looks() {
        let heal = spell("tidal_salve", SpellEffect::Heal { base: 10, per_arcana: 3 });
        let stun = spell("thorn_snare", SpellEffect::Stun);
        let buff = spell("bark_sheath", SpellEffect::BuffDefense { amount: 3, rounds: 2 });
        assert_eq!(style_of(&heal), Style::Healing);
        assert_eq!(style_of(&stun), Style::Frost);
        assert!(matches!(style_of(&buff), Style::Glow(_)));
    }

    #[test]
    fn noise_stays_in_the_unit_range_and_repeats() {
        for seed in 0..50 {
            for i in 0..20 {
                let x = unit(seed, i);
                assert!((0.0..1.0).contains(&x));
                assert_eq!(x, unit(seed, i));
            }
        }
    }
}
