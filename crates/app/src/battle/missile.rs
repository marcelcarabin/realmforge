//! Shots in flight, drawn to suit the creature that fires them: arrows, sling stones, and
//! bolts of fire or arcane light. Each flies on an arc and leaves a trail.

use super::paint::{disc, faded, rgb, soft_ellipse};
use macroquad::prelude::*;
use realm_core::UnitStats;
use std::f32::consts::PI;

/// What a ranged creature throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missile {
    Arrow,
    /// A stone from a sling.
    Stone,
    /// A ball of fire.
    Fire,
    /// A bolt of arcane light.
    Arcane,
}

/// What a shooter throws. Creatures not listed here shoot arrows.
pub fn missile_of(stats: &UnitStats) -> Missile {
    match stats.id.as_str() {
        "emberkin.forge_thrower" => Missile::Fire,
        "thornfolk.hollow_slinger" => Missile::Stone,
        "thornfolk.wyrdbough_warden" => Missile::Arcane,
        _ => Missile::Arrow,
    }
}

/// Where a shot is in the air: `t` 0 at `from`, 1 at `to`, lifted on an arc of about `r`.
pub fn arc_point(from: Vec2, to: Vec2, t: f32, r: f32) -> Vec2 {
    let lift = r * 0.7 + (t * PI).sin() * r * 0.9;
    from.lerp(to, t) - vec2(0.0, lift)
}

/// Draws a shot at `t` along its arc from `from` to `to`, `r` being the hex radius.
pub fn draw(kind: Missile, from: Vec2, to: Vec2, t: f32, r: f32) {
    let t = t.clamp(0.0, 1.0);
    // The shadow stays on the ground while the shot rises above it.
    let ground = from.lerp(to, t);
    let height = (t * PI).sin();
    soft_ellipse(
        ground + vec2(0.0, r * 0.12),
        Vec2::splat(r * (0.14 + 0.1 * (1.0 - height))),
        0.3,
        faded(rgb(20, 14, 8), 0.35),
    );
    let head = arc_point(from, to, t, r);
    let ahead = arc_point(from, to, (t + 0.02).min(1.0), r);
    let back = arc_point(from, to, (t - 0.02).max(0.0), r);
    let heading = if (ahead - head).length_squared() > 1e-6 {
        (ahead - head).normalize()
    } else {
        (head - back).normalize_or_zero()
    };
    trail(kind, from, to, t, r);
    match kind {
        Missile::Arrow => arrow(head, heading, r),
        Missile::Stone => stone(head, t, r),
        Missile::Fire => ember(head, r),
        Missile::Arcane => orb(head, t, r),
    }
}

/// Puffs, sparks or streaks left behind the shot.
fn trail(kind: Missile, from: Vec2, to: Vec2, t: f32, r: f32) {
    for i in 1..=8 {
        let share = 1.0 - i as f32 / 9.0;
        let p = arc_point(from, to, (t - i as f32 * 0.03).max(0.0), r);
        match kind {
            Missile::Arrow => {
                draw_circle(p.x, p.y, r * 0.03 * share + 0.6, faded(rgb(230, 230, 220), 0.5 * share));
            }
            Missile::Stone => {
                soft_ellipse(p, Vec2::splat(r * 0.2 * share), 0.2, faded(rgb(200, 190, 170), 0.45 * share));
            }
            Missile::Fire => {
                soft_ellipse(p, Vec2::splat(r * 0.24 * share), 0.2, Color::new(1.0, 0.45, 0.12, 0.7 * share));
            }
            Missile::Arcane => {
                soft_ellipse(p, Vec2::splat(r * 0.2 * share), 0.2, Color::new(0.7, 0.45, 1.0, 0.6 * share));
            }
        }
    }
}

/// A shaft with fletching at the tail and a steel head, pointing along `heading`.
fn arrow(head: Vec2, heading: Vec2, r: f32) {
    let side = vec2(-heading.y, heading.x);
    let tail = head - heading * r * 0.55;
    let shaft = rgb(150, 104, 56);
    draw_line(tail.x, tail.y, head.x, head.y, r * 0.05, OUTLINE);
    draw_line(tail.x, tail.y, head.x, head.y, r * 0.025, shaft);
    for sign in [-1.0, 1.0] {
        let feather = tail + side * sign * r * 0.13 - heading * r * 0.1;
        draw_triangle(tail, feather, tail + heading * r * 0.12, rgb(236, 232, 214));
    }
    let tip = head + heading * r * 0.12;
    draw_triangle(
        tip,
        head + side * r * 0.07 - heading * r * 0.02,
        head - side * r * 0.07 - heading * r * 0.02,
        rgb(214, 222, 230),
    );
}

/// A grey sling stone, turning as it flies.
fn stone(at: Vec2, t: f32, r: f32) {
    let turn = t * 14.0;
    disc(at, r * 0.13, rgb(176, 168, 152), rgb(72, 66, 58));
    let mark = at + vec2(turn.cos(), turn.sin()) * r * 0.06;
    draw_circle(mark.x, mark.y, r * 0.025, rgb(96, 88, 78));
}

/// A ball of fire with a flame at its heart.
fn ember(at: Vec2, r: f32) {
    soft_ellipse(at, Vec2::splat(r * 0.5), 0.2, Color::new(1.0, 0.5, 0.15, 0.7));
    disc(at, r * 0.14, rgb(255, 236, 150), rgb(255, 110, 30));
}

/// A glowing arcane bolt with sparks around it.
fn orb(at: Vec2, t: f32, r: f32) {
    soft_ellipse(at, Vec2::splat(r * 0.46), 0.15, Color::new(0.75, 0.55, 1.0, 0.7));
    disc(at, r * 0.12, rgb(246, 236, 255), rgb(150, 96, 230));
    for i in 0..3 {
        let a = t * 18.0 + i as f32 * 2.1;
        let spark = at + vec2(a.cos(), a.sin()) * r * 0.2;
        draw_circle(spark.x, spark.y, r * 0.035, rgb(220, 200, 255));
    }
}

const OUTLINE: Color = rgb(20, 11, 6);

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::{Ability, FactionId, UnitId};

    fn stats(id: &str) -> UnitStats {
        UnitStats {
            id: UnitId::new(id),
            name: id.to_owned(),
            faction: FactionId::new("x"),
            tier: 1,
            attack: 1,
            defense: 1,
            damage_min: 1,
            damage_max: 1,
            hit_points: 1,
            speed: 1,
            shots: 5,
            weekly_growth: 1,
            cost: Default::default(),
            abilities: vec![Ability::Ranged],
        }
    }

    #[test]
    fn each_shooter_throws_its_own_missile() {
        assert_eq!(missile_of(&stats("emberkin.forge_thrower")), Missile::Fire);
        assert_eq!(missile_of(&stats("thornfolk.hollow_slinger")), Missile::Stone);
        assert_eq!(missile_of(&stats("thornfolk.wyrdbough_warden")), Missile::Arcane);
        assert_eq!(missile_of(&stats("tidewardens.reed_archer")), Missile::Arrow);
    }

    #[test]
    fn a_shot_starts_and_ends_on_the_ground_and_rises_between() {
        let (from, to) = (vec2(0.0, 0.0), vec2(100.0, 0.0));
        assert!(arc_point(from, to, 0.0, 10.0).distance(from - vec2(0.0, 7.0)) < 1e-3);
        assert!(arc_point(from, to, 1.0, 10.0).distance(to - vec2(0.0, 7.0)) < 1e-3);
        let middle = arc_point(from, to, 0.5, 10.0);
        assert!(middle.y < -7.0, "the shot is higher in the middle");
    }
}
