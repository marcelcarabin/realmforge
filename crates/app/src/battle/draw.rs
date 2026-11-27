//! Renders the battle screen. Reads state only; all input is handled elsewhere.

use super::anim::{Tone, FLOAT_SECONDS};
use super::hud;
use super::ink::{Face, Pen};
use super::input::Mode;
use super::layout::HexLayout;
use super::scenery;
use super::text::spell_name;
use super::token::{active_ring, draw_body, draw_plaque, faded, TokenPose};
use super::View;
use crate::style;
use macroquad::prelude::*;
use realm_combat::field::all_hexes;
use realm_combat::{Action, AttackKind, BattleEvent, BattleStack, Side};
use realm_core::{Ability, Hex};

fn fill_hex(layout: &HexLayout, hex: Hex, color: Color) {
    let c = layout.center(hex);
    draw_poly(c.x, c.y, 6, layout.radius * 0.93, 30.0, color);
}

/// Outlines a hex, `inset` (a share of its radius) inside its edge.
fn ring_hex(layout: &HexLayout, hex: Hex, inset: f32, thickness: f32, color: Color) {
    let centre = layout.center(hex);
    let corners = layout.corners(hex).map(|p| p.lerp(centre, inset));
    for i in 0..6 {
        let (a, b) = (corners[i], corners[(i + 1) % 6]);
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}

/// Faint outlines, so that the meadow shows through.
fn grid(layout: &HexLayout) {
    for hex in all_hexes() {
        fill_hex(layout, hex, Color::new(0.03, 0.09, 0.02, 0.07));
        ring_hex(layout, hex, 0.045, 1.0, faded(style::CREAM, 0.20));
    }
}

fn highlights(view: &View) {
    let layout = &view.screen.hex;
    let Some(active) = view.active() else {
        return;
    };
    if view.human && *view.mode == Mode::Normal {
        let mut covered: Vec<(Hex, bool)> = Vec::new();
        for action in view.legal {
            if let Action::Move(front) = action {
                for (i, hex) in active.footprint_at(*front).enumerate() {
                    match covered.iter_mut().find(|(h, _)| *h == hex) {
                        Some(seen) => seen.1 |= i == 0,
                        None => covered.push((hex, i == 0)),
                    }
                }
            }
        }
        for (hex, front) in covered {
            let strength = if front { 1.0 } else { 0.4 };
            fill_hex(layout, hex, Color::new(0.93, 0.97, 0.72, 0.19 * strength));
            ring_hex(
                layout,
                hex,
                0.09,
                1.5,
                Color::new(0.97, 0.98, 0.80, 0.42 * strength),
            );
        }
    }
    if view.idle {
        let pulse = 0.65 + 0.35 * (get_time() as f32 * 4.0).sin().abs();
        for hex in active.footprint() {
            fill_hex(layout, hex, faded(style::GOLD, 0.20 * pulse));
            ring_hex(layout, hex, 0.06, 2.0, faded(style::GOLD, 0.8 * pulse));
        }
    }
}

/// A bright outline over a dark one, readable on any ground.
fn bold_ring(layout: &HexLayout, hex: Hex, color: Color) {
    let thick = (layout.radius * 0.09).max(2.0);
    ring_hex(layout, hex, 0.05, thick + 2.5, faded(style::OUTLINE, 0.8));
    ring_hex(layout, hex, 0.05, thick, color);
}

/// Outlines what the pointer is over and shows what a click would do.
fn aim(view: &View) {
    let layout = &view.screen.hex;
    let Some(hovered) = view.hovered else {
        return;
    };
    if let Mode::Targeting(id) = view.mode {
        let area = view
            .active()
            .and_then(|s| view.battle.spells(s.side).iter().find(|x| &x.id == id))
            .is_some_and(|s| s.target == realm_core::SpellTarget::Hex);
        let valid = view.intent.is_some();
        let color = if valid {
            Color::new(0.70, 0.45, 1.0, 0.45)
        } else {
            Color::new(0.85, 0.18, 0.12, 0.35)
        };
        fill_hex(layout, hovered, color);
        if area {
            for hex in hovered.neighbors() {
                if realm_combat::field::in_bounds(hex) {
                    fill_hex(layout, hex, color);
                }
            }
        }
    }
    fill_hex(layout, hovered, faded(style::CREAM, 0.14));
    bold_ring(layout, hovered, style::CREAM);
    let Some(active) = view.active() else {
        return;
    };
    match view.intent {
        Some(Action::Move(front)) => {
            for hex in active.footprint_at(*front) {
                bold_ring(layout, hex, Color::new(0.65, 0.93, 1.0, 1.0));
            }
        }
        Some(Action::Attack { from, .. }) => {
            for hex in active.footprint_at(*from) {
                bold_ring(layout, hex, ORANGE);
            }
            bold_ring(layout, hovered, Color::new(1.0, 0.35, 0.2, 1.0));
        }
        Some(Action::Shoot { .. }) => {
            bold_ring(layout, hovered, Color::new(1.0, 0.35, 0.2, 1.0));
        }
        _ => {}
    }
}

/// The arrow of a planned strike or the dotted path of a planned shot, drawn over the
/// creatures so that they do not hide it.
fn aim_line(view: &View) {
    let layout = &view.screen.hex;
    let (Some(hovered), Some(active)) = (view.hovered, view.active()) else {
        return;
    };
    match view.intent {
        Some(Action::Attack { from, .. }) => {
            let start = active
                .footprint_at(*from)
                .find(|h| h.distance(hovered) == 1)
                .unwrap_or(*from);
            arrow(layout.center(start), layout.center(hovered), layout.radius);
        }
        Some(Action::Shoot { .. }) => {
            let (a, b) = (layout.center(active.position), layout.center(hovered));
            let dots = (a.distance(b) / (layout.radius * 0.55)).max(2.0) as i32;
            for i in 1..dots {
                let p = a.lerp(b, i as f32 / dots as f32);
                draw_circle(p.x, p.y, layout.radius * 0.1, style::OUTLINE);
                draw_circle(p.x, p.y, layout.radius * 0.065, style::GOLD);
            }
        }
        _ => {}
    }
}

fn arrow(from: Vec2, to: Vec2, radius: f32) {
    let direction = (to - from).normalize_or_zero();
    let side = vec2(-direction.y, direction.x);
    let tail = from.lerp(to, 0.2);
    let neck = from.lerp(to, 0.55);
    let tip = from.lerp(to, 0.8);
    for (grow, color) in [(2.5, style::OUTLINE), (0.0, ORANGE)] {
        draw_line(tail.x, tail.y, neck.x, neck.y, radius * 0.16 + grow, color);
        draw_triangle(
            tip + direction * grow,
            neck + side * (radius * 0.3 + grow) - direction * grow,
            neck - side * (radius * 0.3 + grow) - direction * grow,
            color,
        );
    }
}

fn pose(view: &View, stack: &BattleStack) -> Option<TokenPose> {
    let layout = &view.screen.hex;
    let shown = view.animator.view(stack.id)?;
    if !shown.visible {
        return None;
    }
    let mut front = view.animator.front_pixel(stack.id, layout)?;
    // Lunge towards the target while striking.
    if let Some(playing) = view.animator.current() {
        if let BattleEvent::Attacked {
            attacker,
            target,
            kind,
        } = playing.event
        {
            if attacker == stack.id && kind != AttackKind::Shot {
                if let Some(goal) = view.animator.front_pixel(target, layout) {
                    let swing = (playing.progress() * std::f32::consts::PI).sin();
                    front += (goal - front).normalize_or_zero() * swing * layout.radius * 0.6;
                }
            }
        }
    }
    let rear = stack.stats.has(Ability::Large).then(|| {
        let step = layout.hex_width();
        match stack.side {
            Side::Attacker => front - vec2(step, 0.0),
            Side::Defender => front + vec2(step, 0.0),
        }
    });
    Some(TokenPose {
        front,
        rear,
        radius: layout.radius,
        opacity: view.animator.opacity(stack.id),
    })
}

/// Something that stands on the field and may hide what is behind it.
enum Standing<'a> {
    Rock(Hex),
    Creature(&'a BattleStack, TokenPose),
}

/// Obstacles and creatures, back to front.
fn standing(view: &View) {
    let layout = &view.screen.hex;
    let time = get_time() as f32;
    let mut all: Vec<(f32, Standing)> = view
        .battle
        .obstacles()
        .iter()
        .map(|&hex| (layout.center(hex).y, Standing::Rock(hex)))
        .collect();
    all.extend(view.battle.stacks().iter().filter_map(|s| {
        let pose = pose(view, s)?;
        Some((pose.front.y, Standing::Creature(s, pose)))
    }));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let acting = view.battle.active().filter(|_| view.idle);
    for (_, thing) in &all {
        match thing {
            Standing::Rock(hex) => scenery::obstacle(view.sprites, layout, *hex),
            Standing::Creature(stack, pose) => {
                let mut lift = 0.0;
                if acting == Some(stack.id) {
                    active_ring(pose, time);
                    lift = ((style::bob(time * 1.6, 0.0) + 1.0) * pose.radius * 0.07).round();
                }
                draw_body(view.sprites, stack, pose, lift, time);
            }
        }
    }
    // Plaques go on top so that no neighbour hides a count.
    for (_, thing) in &all {
        let Standing::Creature(stack, pose) = thing else {
            continue;
        };
        let Some(shown) = view.animator.view(stack.id) else {
            continue;
        };
        let full = i64::from(stack.initial_count) * shown.unit_hp;
        let health = shown.hp as f32 / full.max(1) as f32;
        let color = view.sides[stack.side.index()].color;
        draw_plaque(stack, pose, color, shown.count(), health);
        status_marks(stack, pose);
    }
    projectile(view);
}

/// Small marks above a creature: defending, stunned, and spell effects.
fn status_marks(stack: &BattleStack, pose: &TokenPose) {
    if !stack.alive() {
        return;
    }
    let r = pose.radius;
    let mut x = pose.front.x - r * 0.5;
    let y = pose.front.y - r * 0.9;
    let outline = style::OUTLINE;
    if stack.defending {
        for (grow, color) in [(2.0, outline), (0.0, LIGHTGRAY)] {
            draw_triangle(
                vec2(x - r * 0.14 - grow, y),
                vec2(x + r * 0.14 + grow, y),
                vec2(x, y + r * 0.26 + grow),
                color,
            );
            draw_rectangle(
                x - r * 0.14 - grow,
                y - r * 0.1 - grow,
                r * 0.28 + 2.0 * grow,
                r * 0.11 + grow,
                color,
            );
        }
        x += r * 0.38;
    }
    if stack.stunned {
        draw_poly(x, y + r * 0.05, 4, r * 0.22, 20.0, outline);
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 20.0, style::GOLD);
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 65.0, style::GOLD);
        x += r * 0.38;
    }
    for buff in &stack.buffs {
        let color = if buff.amount < 0 { RED } else { VIOLET };
        draw_circle(x, y + r * 0.05, r * 0.13, outline);
        draw_circle(x, y + r * 0.05, r * 0.09, color);
        x += r * 0.28;
    }
}

fn projectile(view: &View) {
    let Some(playing) = view.animator.current() else {
        return;
    };
    if let BattleEvent::Attacked {
        attacker,
        target,
        kind: AttackKind::Shot,
    } = playing.event
    {
        let layout = &view.screen.hex;
        let (Some(a), Some(b)) = (
            view.animator.front_pixel(attacker, layout),
            view.animator.front_pixel(target, layout),
        ) else {
            return;
        };
        let t = playing.progress();
        let head = a.lerp(b, t);
        let tail = a.lerp(b, (t - 0.12).max(0.0));
        let r = layout.radius;
        draw_line(tail.x, tail.y, head.x, head.y, r * 0.18, style::OUTLINE);
        draw_line(tail.x, tail.y, head.x, head.y, r * 0.09, style::GOLD);
        draw_circle(head.x, head.y, r * 0.11, style::CREAM);
    }
}

fn floats(view: &View) {
    let layout = &view.screen.hex;
    let u = view.screen.unit;
    let pen = Pen::new(view.sprites, Face::Body, 24.0 * u);
    for (i, float) in view.animator.floats().iter().enumerate() {
        let life = float.age / FLOAT_SECONDS;
        let at = layout.center(float.at);
        let base = match float.tone {
            Tone::Harm => Color::new(1.0, 0.48, 0.36, 1.0),
            Tone::Help => Color::new(0.65, 1.0, 0.55, 1.0),
            Tone::Info => style::CREAM,
        };
        let color = faded(base, (2.0 * (1.0 - life)).min(1.0));
        // Neighbouring labels are staggered so they do not sit on each other.
        let y = at.y - layout.radius * (0.7 + life) - (i % 3) as f32 * 14.0 * u;
        pen.centered_shadowed(&float.text, at.x, y, color);
    }
}

/// A scroll across the top of the field for spells, retreats and new rounds.
fn banner(view: &View) {
    let Some(playing) = view.animator.current() else {
        return;
    };
    let line = match &playing.event {
        BattleEvent::SpellCast { side, spell } => format!(
            "{} casts {}",
            view.names.side(*side),
            spell_name(view.battle, *side, spell)
        ),
        BattleEvent::Retreated { side } => format!("{} retreats!", view.names.side(*side)),
        BattleEvent::RoundStarted { round } => format!("Round {round}"),
        _ => return,
    };
    let u = view.screen.unit;
    let pen = Pen::new(view.sprites, Face::Title, 38.0 * u);
    let x = view.screen.size.x * 0.5;
    let y = view.screen.ground.y + 14.0 * u;
    let width = pen.width(&line) + 80.0 * u;
    let rect = Rect::new((x - width * 0.5).round(), y, width.round(), 58.0 * u);
    style::panel(rect, u);
    pen.centered(&line, x, rect.y + 40.0 * u, style::RUBRIC);
}

/// Draws the whole battle screen.
pub fn battlefield(view: &View) {
    clear_background(style::BACKDROP);
    let screen = view.screen;
    scenery::battleground(view.sprites, screen);
    for side in [Side::Attacker, Side::Defender] {
        scenery::hero_platform(
            view.sprites,
            screen,
            side,
            &view.sides[side.index()],
            view.battle.focus(side),
            get_time() as f32,
        );
    }
    grid(&screen.hex);
    highlights(view);
    aim(view);
    standing(view);
    aim_line(view);
    floats(view);
    hud::chrome(view);
    banner(view);
    hud::overlay(view);
}
