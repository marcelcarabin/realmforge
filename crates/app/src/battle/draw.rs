//! Renders the battle screen. Reads state only; all input is handled elsewhere.

use super::missile::{self, missile_of, Missile};
use super::particles;
use super::siege;
use super::walls;
use super::anim::{Tone, FLOAT_SECONDS};
use super::ground;
use super::hud;
use super::ink::{Face, Pen};
use super::input::Mode;
use super::layout::HexLayout;
use super::paint::{faded, fan, rgb};
use super::skin;
use super::text::spell_name;
use super::theme::Theme;
use super::token::{active_ring, draw_body, draw_plaque, TokenPose};
use super::View;
use macroquad::prelude::*;
use realm_combat::field::all_hexes;
use realm_combat::{Action, AttackKind, BattleEvent, BattleStack, Side};
use realm_core::{Ability, Hex};

const OUTLINE: Color = rgb(20, 11, 6);
const STRIKE: Color = rgb(255, 128, 48);

/// A hex lit from its rim: `heart` in the middle shading to `rim` at the edge.
fn glow_hex(layout: &HexLayout, hex: Hex, heart: Color, rim: Color) {
    let centre = layout.center(hex);
    let edge = layout.corners(hex).map(|p| (p.lerp(centre, 0.07), rim));
    fan(centre, heart, &edge);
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

/// The colours of the grid and of reachable hexes on a kind of ground.
struct Marks {
    grid: Color,
    /// Middle, rim and edge line of a reachable hex.
    reach: [Color; 3],
}

fn marks(theme: Theme) -> Marks {
    if theme.pale() {
        Marks {
            grid: Color::new(0.10, 0.10, 0.16, 0.17),
            reach: [
                Color::new(1.0, 0.76, 0.20, 0.06),
                Color::new(0.96, 0.62, 0.06, 0.34),
                Color::new(0.52, 0.30, 0.0, 0.52),
            ],
        }
    } else {
        Marks {
            grid: Color::new(1.0, 0.97, 0.86, 0.19),
            reach: [
                Color::new(1.0, 0.95, 0.70, 0.08),
                Color::new(1.0, 0.91, 0.55, 0.38),
                Color::new(1.0, 0.95, 0.72, 0.56),
            ],
        }
    }
}

/// Thin faint lines, so that the painted ground shows through.
fn grid(layout: &HexLayout, marks: &Marks) {
    for hex in all_hexes() {
        ring_hex(layout, hex, 0.015, 1.0, Color::new(0.0, 0.0, 0.0, 0.15));
        ring_hex(layout, hex, 0.055, 1.0, marks.grid);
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
        let [heart, rim, line] = marks(view.theme).reach;
        for (hex, front) in covered {
            let strength = if front { 1.0 } else { 0.45 };
            glow_hex(layout, hex, faded(heart, strength), faded(rim, strength));
            ring_hex(layout, hex, 0.085, 1.0, faded(line, strength));
        }
    }
    if view.idle {
        let pulse = 0.7 + 0.3 * (get_time() as f32 * 4.0).sin().abs();
        for hex in active.footprint() {
            glow_hex(
                layout,
                hex,
                faded(skin::GOLD, 0.10 * pulse),
                faded(skin::GOLD, 0.46 * pulse),
            );
            ring_hex(layout, hex, 0.06, 2.0, faded(skin::GOLD_PALE, 0.9 * pulse));
        }
    }
}

/// A bright outline over a dark one, readable on any ground.
fn bold_ring(layout: &HexLayout, hex: Hex, color: Color) {
    let thick = (layout.radius * 0.09).max(2.0);
    ring_hex(layout, hex, 0.05, thick + 2.5, faded(OUTLINE, 0.8));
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
        // Violet where the spell may land, red where it may not, each with an edge that
        // shows on any ground.
        let (fill, edge) = if view.intent.is_some() {
            (rgb(168, 104, 255), rgb(214, 180, 255))
        } else {
            (rgb(224, 40, 28), rgb(255, 112, 88))
        };
        let around = hovered
            .neighbors()
            .into_iter()
            .filter(|&hex| area && realm_combat::field::in_bounds(hex));
        for hex in std::iter::once(hovered).chain(around) {
            glow_hex(layout, hex, faded(fill, 0.34), faded(fill, 0.66));
            ring_hex(layout, hex, 0.07, 2.0, faded(edge, 0.95));
        }
        bold_ring(layout, hovered, edge);
        return;
    }
    glow_hex(
        layout,
        hovered,
        faded(skin::IVORY, 0.08),
        faded(skin::IVORY, 0.30),
    );
    bold_ring(layout, hovered, skin::IVORY);
    let Some(active) = view.active() else {
        return;
    };
    match view.intent {
        Some(Action::Move(front)) => {
            for hex in active.footprint_at(*front) {
                bold_ring(layout, hex, Color::new(0.65, 0.93, 1.0, 1.0));
            }
        }
        Some(Action::Attack { from, .. }) | Some(Action::Batter { from, .. }) => {
            // Where the attacker will stand to strike, lit so it shows through the crowd.
            for hex in active.footprint_at(*from) {
                glow_hex(layout, hex, faded(STRIKE, 0.16), faded(STRIKE, 0.5));
                bold_ring(layout, hex, STRIKE);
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
        Some(Action::Attack { from, .. }) | Some(Action::Batter { from, .. }) => {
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
                draw_circle(p.x, p.y, layout.radius * 0.1, OUTLINE);
                draw_circle(p.x, p.y, layout.radius * 0.065, skin::GOLD);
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
    for (grow, color) in [(2.5, OUTLINE), (0.0, STRIKE)] {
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
    // Lunge towards the target while striking; rock back while shooting.
    if let Some(playing) = view.animator.current() {
        if let BattleEvent::Battered { stack: striker, segment, .. } = playing.event {
            let wall = view.battle.siege().and_then(|s| s.segments().get(segment));
            if let (true, Some(wall)) = (striker == stack.id, wall) {
                let swing = (playing.progress() * std::f32::consts::PI).sin();
                let goal = layout.center(wall.hex);
                front += (goal - front).normalize_or_zero() * swing * layout.radius * 0.7;
            }
        }
        if let BattleEvent::Attacked {
            attacker,
            target,
            kind,
        } = playing.event
        {
            if attacker == stack.id {
                if let Some(goal) = view.animator.front_pixel(target, layout) {
                    let swing = (playing.progress() * std::f32::consts::PI).sin();
                    let reach = if kind == AttackKind::Shot {
                        -0.22
                    } else {
                        0.85
                    };
                    front += (goal - front).normalize_or_zero() * swing * layout.radius * reach;
                }
            }
        }
    }
    // A dying stack sinks as it fades.
    front.y += view.animator.sinking(stack.id) * layout.radius * 0.5;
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
        flash: view.animator.flash(stack.id),
    })
}

/// Something that stands on the field and may hide what is behind it.
enum Standing<'a> {
    Rock(Hex),
    /// A segment of a siege wall, by index.
    Segment(usize),
    Tower(usize),
    Catapult,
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
    // Masonry sorts just ahead of a creature on the same row.
    let mut masonry = Vec::new();
    if let Some(s) = view.battle.siege() {
        let depth = |hex: Hex| layout.center(hex).y - 0.5;
        masonry = siege::masonry(s, |i| view.animator.segment_hp(i).unwrap_or(0));
        all.extend(s.segments().iter().enumerate().map(|(i, x)| (depth(x.hex), Standing::Segment(i))));
        all.extend(s.towers().iter().enumerate().map(|(i, t)| (depth(t.hex), Standing::Tower(i))));
        all.push((depth(s.catapult()), Standing::Catapult));
    }
    all.extend(view.battle.stacks().iter().filter_map(|s| {
        let pose = pose(view, s)?;
        Some((pose.front.y, Standing::Creature(s, pose)))
    }));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let acting = view.battle.active().filter(|_| view.idle);
    for (_, thing) in &all {
        match thing {
            Standing::Rock(hex) if view.battle.walls().contains(hex) => {
                walls::draw(view.theme, layout, view.battle.walls(), *hex);
            }
            Standing::Rock(hex) => ground::obstacle(view.pictures, view.theme, layout, *hex),
            Standing::Segment(i) => siege::segment(view, &masonry, *i),
            Standing::Tower(i) => siege::tower(view, &masonry, *i),
            Standing::Catapult => siege::catapult(view),
            Standing::Creature(stack, pose) => {
                let is_acting = acting == Some(stack.id);
                if is_acting {
                    active_ring(pose, time);
                }
                draw_body(view.pictures, stack, pose, is_acting, time);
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
        draw_plaque(view.pictures, stack, pose, color, shown.count(), health);
        status_marks(stack, pose);
    }
    projectile(view);
    siege::missiles(view);
}

/// Small marks above a creature: defending, stunned, and spell effects.
fn status_marks(stack: &BattleStack, pose: &TokenPose) {
    if !stack.alive() {
        return;
    }
    let r = pose.radius;
    let mut x = pose.front.x - r * 0.75;
    let y = pose.front.y - r * 0.9;
    let outline = OUTLINE;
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
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 20.0, skin::GOLD);
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 65.0, skin::GOLD);
        x += r * 0.38;
    }
    for buff in &stack.buffs {
        let color = if buff.amount < 0 { RED } else { VIOLET };
        draw_circle(x, y + r * 0.05, r * 0.13, outline);
        draw_circle(x, y + r * 0.05, r * 0.09, color);
        x += r * 0.28;
    }
}

/// A shot in the air, drawn as the creature's missile.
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
        let kind = view
            .battle
            .stack(attacker)
            .map_or(Missile::Arrow, |s| missile_of(&s.stats));
        missile::draw(kind, a, b, playing.progress(), layout.radius);
    }
}

/// The effects of spells on the stacks they land on.
fn spell_effects(view: &View) {
    let layout = &view.screen.hex;
    for burst in view.animator.bursts() {
        let Some(spell) = view
            .battle
            .spells(burst.side)
            .iter()
            .find(|s| s.id == burst.spell)
        else {
            continue;
        };
        particles::draw(
            particles::style_of(spell),
            layout,
            burst.at,
            burst.seed,
            burst.progress(),
        );
    }
}

fn floats(view: &View) {
    let layout = &view.screen.hex;
    let u = view.screen.unit;
    let pen = Pen::new(view.pictures.fonts, Face::Title, 28.0 * u);
    for (i, float) in view.animator.floats().iter().enumerate() {
        let life = float.age / FLOAT_SECONDS;
        let at = layout.center(float.at);
        let base = match float.tone {
            Tone::Harm => rgb(255, 122, 88),
            Tone::Help => rgb(170, 255, 138),
            Tone::Info => skin::IVORY,
        };
        let color = faded(base, (2.0 * (1.0 - life)).min(1.0));
        // Neighbouring labels are staggered so they do not sit on each other.
        let y = at.y - layout.radius * (1.3 + life) - (i % 3) as f32 * 18.0 * u;
        pen.outlined(&float.text, at.x, y, color);
    }
}

/// A lacquer ribbon across the top of the field for spells, retreats and new rounds.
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
        BattleEvent::Breached { segment } => {
            let gate = view
                .battle
                .siege()
                .and_then(|s| s.segments().get(*segment))
                .is_some_and(|s| s.kind == realm_combat::SegmentKind::Gate);
            if gate { "The gate is broken!" } else { "The wall is breached!" }.to_owned()
        }
        _ => return,
    };
    let u = view.screen.unit;
    let pen = Pen::new(view.pictures.fonts, Face::Title, 38.0 * u);
    let x = view.screen.size.x * 0.5;
    let y = view.screen.ground.y + 14.0 * u;
    let width = pen.width(&line) + 96.0 * u;
    let rect = Rect::new((x - width * 0.5).round(), y, width.round(), 58.0 * u);
    skin::lacquer(rect, 10.0 * u, u, skin::GOLD);
    skin::filigree(rect, u);
    pen.centered_shadowed(&line, x, rect.y + 40.0 * u, skin::GOLD_PALE);
}

/// Draws the whole battle screen.
pub fn battlefield(view: &View) {
    clear_background(skin::NIGHT);
    let screen = view.screen;
    ground::backdrop(view.pictures, view.theme, screen);
    for side in [Side::Attacker, Side::Defender] {
        ground::commander(
            view.pictures,
            screen,
            side,
            &view.sides[side.index()],
            view.battle.focus(side),
            view.battle.fort_bonus(side),
        );
    }
    siege::ground(view);
    grid(&screen.hex, &marks(view.theme));
    highlights(view);
    aim(view);
    standing(view);
    spell_effects(view);
    aim_line(view);
    floats(view);
    hud::chrome(view);
    banner(view);
    hud::overlay(view);
}
