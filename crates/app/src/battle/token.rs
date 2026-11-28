//! Creatures standing on the field: picture, shadow, selection ring, count plaque and health.

use super::figures::{Figure, Pictures};
use super::fx::Effect;
use super::ink::{Face, Pen};
use super::paint::{ellipse_ring, faded, mix, rgb, rounded, soft_ellipse};
use super::skin;
use macroquad::prelude::*;
use realm_combat::{BattleStack, Side};
use realm_core::{Ability, PlayerId};

/// The colour a side flies: its owner's, matching the adventure map, or grey for the wild.
pub fn banner_color(owner: Option<PlayerId>) -> Color {
    match owner.map(|p| p.0 % 4) {
        Some(0) => rgb(205, 48, 52),
        Some(1) => rgb(52, 118, 232),
        Some(2) => rgb(232, 162, 28),
        Some(_) => rgb(150, 78, 208),
        None => rgb(150, 148, 140),
    }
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
    /// 1 the moment a blow lands, fading to 0.
    pub flash: f32,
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
        let one = self.radius * 0.70;
        if self.rear.is_some() {
            one + self.radius * 0.8
        } else {
            one
        }
    }

    pub fn hex_width(&self) -> f32 {
        self.radius * 1.732
    }
}

/// How high a flyer hangs above its shadow.
fn hover(stack: &BattleStack, pose: &TokenPose, time: f32) -> f32 {
    if !stack.stats.has(Ability::Flying) {
        return 0.0;
    }
    let swell = (time * 2.1 + stack.id.0 as f32 * 1.3).sin();
    pose.radius * (0.26 + 0.05 * swell)
}

pub fn figure<'a>(stack: &'a BattleStack, pose: &TokenPose) -> Figure<'a> {
    Figure {
        id: &stack.stats.id,
        side: stack.side,
        large: stack.stats.has(Ability::Large),
        hex_width: pose.hex_width(),
        machine: stack.machine,
    }
}

/// The gold ring around the feet of the stack that is to act.
pub fn active_ring(pose: &TokenPose, time: f32) {
    let c = pose.feet() - vec2(0.0, pose.radius * 0.06);
    let breath = 1.0 + 0.05 * (time * 3.5).sin();
    let r = vec2(pose.half_width() * 1.22, pose.radius * 0.46) * breath;
    soft_ellipse(c, r * 1.45, 0.45, faded(skin::GOLD, 0.34));
    ellipse_ring(
        c,
        r * 1.04,
        r * 0.88,
        faded(skin::GOLD_PALE, 0.95),
        faded(skin::GOLD, 0.95),
    );
    ellipse_ring(c, r * 0.88, r * 0.55, faded(skin::GOLD, 0.45), BLANK);
}

/// Draws the creature and its shadow.
pub fn draw_body(
    pictures: Pictures,
    stack: &BattleStack,
    pose: &TokenPose,
    acting: bool,
    time: f32,
) {
    let a = pose.opacity;
    let feet = pose.feet();
    let lift = hover(stack, pose, time);
    // The higher it hangs, the smaller and fainter its shadow.
    let high = (lift / pose.radius).min(1.0);
    soft_ellipse(
        feet - vec2(0.0, pose.radius * 0.04),
        vec2(pose.half_width() * 1.15, pose.radius * 0.40) * (1.0 - 0.3 * high),
        0.45,
        Color::new(0.02, 0.01, 0.0, (0.58 - 0.2 * high) * a),
    );
    // A dying stack sinks as it fades.
    let sink = (1.0 - a) * pose.radius * 0.7;
    // A struck creature shudders.
    let shake = (time * 70.0).sin() * pose.radius * 0.07 * pose.flash;
    let foot = feet + vec2(shake, sink - lift);
    // Out of step with its neighbours, so the ranks do not breathe as one.
    let breath = 1.0 + 0.01 * (1.0 + (time * 1.9 + stack.id.0 as f32 * 0.9).sin());
    let stretch = (foot.y, breath);
    let figure = figure(stack, pose);
    // A rim round the figure lifts it off the painted ground; gold marks whose turn it is.
    let (rim, reach) = if acting {
        let pulse = 0.75 + 0.25 * (time * 4.0).sin();
        (faded(skin::GOLD_PALE, 0.42 * pulse), 2.2)
    } else {
        (Color::new(0.04, 0.02, 0.0, 0.18), 1.3)
    };
    let reach = reach * (pose.radius / 31.0).max(0.6);
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_4;
        let offset = vec2(angle.cos(), angle.sin());
        let outline = Effect {
            stretch,
            ..Effect::silhouette(faded(rim, a))
        };
        figure.draw(pictures, foot + offset * reach, outline);
    }
    // Death drains it towards a dark ember colour; a blow flashes it red.
    let wash = if pose.flash > 0.0 {
        Color::new(1.0, 0.10, 0.04, 0.72 * pose.flash)
    } else {
        Color::new(0.12, 0.04, 0.02, 0.7 * (1.0 - a))
    };
    let look = Effect {
        wash,
        fade: a,
        stretch,
        disc: None,
    };
    figure.draw(pictures, foot, look);
}

/// The lacquer count plaque and the health bar on it. `health` is the share of the stack's
/// starting hit points still left.
pub fn draw_plaque(
    pictures: Pictures,
    stack: &BattleStack,
    pose: &TokenPose,
    color: Color,
    count: i64,
    health: f32,
) {
    let u = (pose.radius / 31.0).max(0.55);
    let a = pose.opacity;
    if stack.is_machine() {
        // A machine is always one: no count, only a slim health bar once it is damaged.
        let health = health.clamp(0.0, 1.0);
        if health < 1.0 {
            let w = (pose.radius * 1.2).round();
            let bar = Rect::new(
                (pose.middle().x - w * 0.5).round(),
                (pose.front.y + pose.radius * 0.55).round(),
                w,
                (4.0 * u).round(),
            );
            draw_rectangle(bar.x - u, bar.y - u, bar.w + 2.0 * u, bar.h + 2.0 * u, faded(Color::new(0.0, 0.0, 0.0, 0.75), a));
            let fill = Color::new(0.95 - 0.55 * health, 0.24 + 0.60 * health, 0.20, a);
            draw_rectangle(bar.x, bar.y, bar.w * health, bar.h, fill);
        }
        return;
    }
    let pen = Pen::new(pictures.fonts, Face::Title, 18.0 * u);
    let text = count.to_string();
    let width = (pen.width(&text) + 18.0 * u).max(34.0 * u).round();
    let height = (21.0 * u).round();
    // Towards the enemy for one-hex creatures; under the middle of a two-hex one.
    let lean = match stack.side {
        _ if pose.rear.is_some() => 0.0,
        Side::Attacker => pose.radius * 0.46,
        Side::Defender => -pose.radius * 0.46,
    };
    let x = (pose.middle().x + lean - width * 0.5).round();
    let y = (pose.front.y + pose.radius * 0.48).round();
    let plate = Rect::new(x, y, width, height);
    skin::lacquer(plate, 5.0 * u, u, faded(skin::GOLD, a));
    // The owner's colour as an enamel strip on the side facing home.
    let strip_x = match stack.side {
        Side::Attacker => plate.x - 3.0 * u,
        Side::Defender => plate.right() - 2.0 * u,
    };
    rounded(
        Rect::new(strip_x, plate.y + 2.0 * u, 5.0 * u, plate.h - 4.0 * u),
        2.0 * u,
        faded(mix(color, WHITE, 0.25), a),
        faded(color, a),
    );
    pen.centered_shadowed(
        &text,
        plate.x + plate.w * 0.5,
        plate.y + 14.5 * u,
        faded(skin::GOLD_PALE, a),
    );

    let health = health.clamp(0.0, 1.0);
    let bar = Rect::new(
        plate.x + 5.0 * u,
        plate.bottom() - 4.0 * u,
        plate.w - 10.0 * u,
        2.0 * u,
    );
    draw_rectangle(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        Color::new(0.0, 0.0, 0.0, 0.7 * a),
    );
    let fill = Color::new(0.95 - 0.55 * health, 0.24 + 0.60 * health, 0.20, a);
    draw_rectangle(bar.x, bar.y, bar.w * health, bar.h, fill);

    // Ready to strike back this round: a small shield on the plaque's far bottom corner.
    if stack.can_retaliate() {
        let at = match stack.side {
            Side::Attacker => vec2(plate.right() + 1.0 * u, plate.bottom() - 2.0 * u),
            Side::Defender => vec2(plate.x - 1.0 * u, plate.bottom() - 2.0 * u),
        };
        guard_shield(at, 6.5 * u, a);
    }

    // An upgraded creature: a gold chevron on the plaque's far end.
    if crate::art::upgraded_from(&stack.stats.id).is_some() {
        let tip = vec2(plate.right() + 1.0 * u, plate.y + 1.0 * u);
        let tip = match stack.side {
            Side::Attacker => tip,
            Side::Defender => vec2(plate.x - 1.0 * u, tip.y),
        };
        draw_circle(tip.x, tip.y, 7.0 * u, faded(Color::new(0.08, 0.04, 0.03, 1.0), a));
        draw_circle(tip.x, tip.y, 5.8 * u, faded(Color::new(0.34, 0.11, 0.06, 1.0), a));
        for dy in [-1.6 * u, 1.8 * u] {
            let y = tip.y + dy;
            draw_line(tip.x - 3.2 * u, y + 1.6 * u, tip.x, y - 1.0 * u, 1.4 * u, faded(skin::GOLD, a));
            draw_line(tip.x, y - 1.0 * u, tip.x + 3.2 * u, y + 1.6 * u, 1.4 * u, faded(skin::GOLD, a));
        }
    }
}

/// A heater shield centred on `at`, `half` wide each way: "can still strike back".
fn guard_shield(at: Vec2, half: f32, alpha: f32) {
    let outline = Color::new(0.08, 0.04, 0.03, alpha);
    for (grow, top, bottom) in [
        (1.4, outline, outline),
        (0.0, rgb(150, 186, 222), rgb(54, 86, 132)),
    ] {
        let (w, h) = (half * 0.8 + grow, half + grow);
        let top_y = at.y - h * 0.85;
        rounded(
            Rect::new(at.x - w, top_y, w * 2.0, h * 0.95),
            w * 0.25,
            faded(top, alpha),
            faded(mix(top, bottom, 0.5), alpha),
        );
        draw_triangle(
            vec2(at.x - w, top_y + h * 0.9),
            vec2(at.x + w, top_y + h * 0.9),
            vec2(at.x, at.y + h * 0.95),
            faded(bottom, alpha),
        );
    }
    // A pale boss in the middle.
    draw_circle(at.x, at.y - half * 0.15, half * 0.22, faded(skin::GOLD_PALE, alpha));
}
