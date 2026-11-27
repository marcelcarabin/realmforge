//! Renders the battle screen. Reads state only; all input is handled elsewhere.

use super::anim::{Tone, FLOAT_SECONDS};
use super::input::Mode;
use super::layout::{HexLayout, ScreenLayout};
use super::panels::{Button, Dialog};
use super::text::{buff_word, spell_name, stack_label};
use super::token::{draw_badge, draw_body, side_colors, TokenPose};
use super::View;
use macroquad::prelude::*;
use realm_combat::field::{all_hexes, to_offset};
use realm_combat::{Action, AttackKind, BattleEvent, BattleStack, Side};
use realm_core::{Ability, Hex};

const BACKDROP: Color = Color::new(0.075, 0.07, 0.11, 1.0);
const PANEL: Color = Color::new(0.13, 0.12, 0.18, 1.0);
const PANEL_EDGE: Color = Color::new(0.42, 0.36, 0.50, 1.0);
const INK: Color = Color::new(0.93, 0.90, 0.82, 1.0);
const DIM: Color = Color::new(0.62, 0.59, 0.66, 1.0);
const GOLD_EDGE: Color = Color::new(1.0, 0.82, 0.32, 1.0);

fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(s, x, y, size, color);
}

fn centered(s: &str, x: f32, y: f32, size: f32, color: Color) {
    let width = measure_text(s, None, size as u16, 1.0).width;
    draw_text(s, x - width * 0.5, y, size, color);
}

/// Cuts `s` short with dots so that it fits in `width`.
fn fitted(s: &str, size: f32, width: f32) -> String {
    let fits = |t: &str| measure_text(t, None, size as u16, 1.0).width <= width;
    if fits(s) {
        return s.to_owned();
    }
    let mut short = s.to_owned();
    while !short.is_empty() && !fits(&format!("{short}...")) {
        short.pop();
    }
    format!("{short}...")
}

fn panel(rect: Rect) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, PANEL);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, PANEL_EDGE);
}

pub fn backdrop() {
    clear_background(BACKDROP);
}

fn fill_hex(layout: &HexLayout, hex: Hex, color: Color) {
    let c = layout.center(hex);
    draw_poly(c.x, c.y, 6, layout.radius * 0.95, 30.0, color);
}

fn ring_hex(layout: &HexLayout, hex: Hex, thickness: f32, color: Color) {
    let corners = layout.corners(hex);
    for i in 0..6 {
        let (a, b) = (corners[i], corners[(i + 1) % 6]);
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}

fn ground(layout: &HexLayout) {
    for hex in all_hexes() {
        let (col, row) = to_offset(hex);
        // Three close shades of ashen heath, scattered but fixed.
        let shade = match (col * 7 + row * 13).rem_euclid(3) {
            0 => Color::new(0.20, 0.23, 0.19, 1.0),
            1 => Color::new(0.22, 0.24, 0.19, 1.0),
            _ => Color::new(0.19, 0.22, 0.20, 1.0),
        };
        fill_hex(layout, hex, shade);
        ring_hex(layout, hex, 1.0, Color::new(0.36, 0.39, 0.31, 0.7));
    }
}

/// A heap of angular boulders, shaped by its position.
fn rock(layout: &HexLayout, hex: Hex) {
    let c = layout.center(hex);
    let r = layout.radius;
    let seed = (hex.q * 31 + hex.r * 17).rem_euclid(97) as f32;
    draw_ellipse(
        c.x,
        c.y + r * 0.4,
        r * 0.7,
        r * 0.22,
        0.0,
        Color::new(0.0, 0.0, 0.0, 0.35),
    );
    let stones = [
        (-0.28, 0.14, 0.36, 5),
        (0.30, 0.18, 0.32, 6),
        (0.02, -0.10, 0.48, 7),
    ];
    for (i, &(dx, dy, size, sides)) in stones.iter().enumerate() {
        let turn = seed * 11.0 + i as f32 * 47.0;
        let at = c + vec2(dx, dy) * r;
        let tone = 0.34 + 0.05 * i as f32;
        draw_poly(
            at.x,
            at.y,
            sides,
            r * size,
            turn,
            Color::new(tone, tone * 0.96, tone * 1.05, 1.0),
        );
        draw_poly_lines(
            at.x,
            at.y,
            sides,
            r * size,
            turn,
            1.5,
            Color::new(0.12, 0.11, 0.14, 1.0),
        );
        draw_poly(
            at.x - r * size * 0.22,
            at.y - r * size * 0.28,
            3,
            r * size * 0.36,
            turn,
            Color::new(tone + 0.16, tone + 0.15, tone + 0.18, 1.0),
        );
    }
}

fn highlights(view: &View) {
    let layout = &view.screen.hex;
    let Some(active) = view.active() else {
        return;
    };
    if view.human && *view.mode == Mode::Normal {
        for action in view.legal {
            if let Action::Move(front) = action {
                for (i, hex) in active.footprint_at(*front).enumerate() {
                    let alpha = if i == 0 { 0.17 } else { 0.05 };
                    fill_hex(layout, hex, Color::new(0.75, 0.9, 1.0, alpha));
                }
            }
        }
    }
    if view.idle {
        let pulse = 0.65 + 0.35 * (get_time() as f32 * 4.0).sin().abs();
        for hex in active.footprint() {
            fill_hex(layout, hex, Color::new(1.0, 0.8, 0.3, 0.18 * pulse));
            ring_hex(
                layout,
                hex,
                3.5 * view.screen.unit,
                Color {
                    a: pulse,
                    ..GOLD_EDGE
                },
            );
        }
    }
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
            Color::new(0.75, 0.55, 1.0, 0.35)
        } else {
            Color::new(0.8, 0.2, 0.2, 0.25)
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
    ring_hex(layout, hovered, 2.0 * view.screen.unit, INK);
    let Some(active) = view.active() else {
        return;
    };
    match view.intent {
        Some(Action::Move(front)) => {
            for hex in active.footprint_at(*front) {
                ring_hex(layout, hex, 2.5 * view.screen.unit, SKYBLUE);
            }
        }
        Some(Action::Attack { from, .. }) => {
            for hex in active.footprint_at(*from) {
                ring_hex(layout, hex, 3.0 * view.screen.unit, ORANGE);
            }
            let start = active
                .footprint_at(*from)
                .find(|h| h.distance(hovered) == 1)
                .unwrap_or(*from);
            arrow(
                layout.center(start),
                layout.center(hovered),
                layout.radius,
                ORANGE,
            );
        }
        Some(Action::Shoot { .. }) => {
            let (a, b) = (layout.center(active.position), layout.center(hovered));
            for i in 0..14 {
                let (from, to) = (i as f32 / 14.0, (i as f32 + 0.55) / 14.0);
                let (p, q) = (a.lerp(b, from), a.lerp(b, to));
                draw_line(p.x, p.y, q.x, q.y, 2.5, YELLOW);
            }
        }
        _ => {}
    }
}

fn arrow(from: Vec2, to: Vec2, radius: f32, color: Color) {
    let direction = (to - from).normalize_or_zero();
    let side = vec2(-direction.y, direction.x);
    let tail = from.lerp(to, 0.2);
    let neck = from.lerp(to, 0.55);
    draw_line(tail.x, tail.y, neck.x, neck.y, radius * 0.16, color);
    draw_triangle(
        from.lerp(to, 0.78),
        neck + side * radius * 0.3,
        neck - side * radius * 0.3,
        color,
    );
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

fn stacks(view: &View) {
    let mut posed: Vec<(&BattleStack, TokenPose)> = view
        .battle
        .stacks()
        .iter()
        .filter_map(|s| Some((s, pose(view, s)?)))
        .collect();
    posed.sort_by(|a, b| a.1.front.y.total_cmp(&b.1.front.y));
    for (stack, pose) in &posed {
        draw_body(stack, pose);
    }
    // Badges go on top so that no neighbour hides a count.
    for (stack, pose) in &posed {
        let Some(shown) = view.animator.view(stack.id) else {
            continue;
        };
        let full = i64::from(stack.initial_count) * shown.unit_hp;
        let health = shown.hp as f32 / full.max(1) as f32;
        draw_badge(stack, pose, shown.count(), health);
        status_marks(stack, pose);
    }
    projectile(view);
}

/// Small flags above a token: defending, stunned, and spell effects.
fn status_marks(stack: &BattleStack, pose: &TokenPose) {
    if !stack.alive() {
        return;
    }
    let r = pose.radius;
    let mut x = pose.front.x - r * 0.45;
    let y = pose.front.y - r * 0.82;
    if stack.defending {
        draw_triangle(
            vec2(x - r * 0.14, y),
            vec2(x + r * 0.14, y),
            vec2(x, y + r * 0.26),
            LIGHTGRAY,
        );
        draw_rectangle(x - r * 0.14, y - r * 0.1, r * 0.28, r * 0.11, LIGHTGRAY);
        x += r * 0.38;
    }
    if stack.stunned {
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 20.0, YELLOW);
        draw_poly(x, y + r * 0.05, 4, r * 0.17, 65.0, YELLOW);
        x += r * 0.38;
    }
    for buff in &stack.buffs {
        let color = if buff.amount < 0 { RED } else { VIOLET };
        draw_circle(x, y + r * 0.05, r * 0.1, color);
        x += r * 0.25;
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
        draw_line(tail.x, tail.y, head.x, head.y, layout.radius * 0.1, YELLOW);
        draw_circle(head.x, head.y, layout.radius * 0.11, WHITE);
    }
}

fn floats(view: &View) {
    let layout = &view.screen.hex;
    for (i, float) in view.animator.floats().iter().enumerate() {
        let life = float.age / FLOAT_SECONDS;
        let at = layout.center(float.at);
        let base = match float.tone {
            Tone::Harm => Color::new(1.0, 0.42, 0.34, 1.0),
            Tone::Help => Color::new(0.55, 1.0, 0.55, 1.0),
            Tone::Info => INK,
        };
        let color = Color {
            a: (2.0 * (1.0 - life)).min(1.0),
            ..base
        };
        // Neighbouring labels are staggered so they do not sit on each other.
        let y = at.y - layout.radius * (0.6 + life) - (i % 3) as f32 * 12.0 * view.screen.unit;
        let size = 28.0 * view.screen.unit;
        let shade = Color::new(0.0, 0.0, 0.0, color.a);
        centered(&float.text, at.x + 2.0, y + 2.0, size, shade);
        centered(&float.text, at.x, y, size, color);
    }
}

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
    let x = view.screen.header.w * 0.5;
    let y = view.screen.header.bottom() + 40.0 * u;
    let width = measure_text(&line, None, (32.0 * u) as u16, 1.0).width + 40.0 * u;
    panel(Rect::new(x - width * 0.5, y - 30.0 * u, width, 44.0 * u));
    centered(&line, x, y + 2.0 * u, 32.0 * u, GOLD_EDGE);
}

fn header(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.header;
    panel(area);
    for side in [Side::Attacker, Side::Defender] {
        let (body, rim, _) = side_colors(side);
        let focus = view
            .battle
            .focus(side)
            .map_or_else(String::new, |f| format!("   focus {f}"));
        let line = format!("{}{focus}", view.names.side(side));
        let size = 26.0 * u;
        let width = measure_text(&line, None, size as u16, 1.0).width;
        let (swatch, x) = match side {
            Side::Attacker => (16.0 * u, 48.0 * u),
            Side::Defender => (area.w - 36.0 * u, area.w - 48.0 * u - width),
        };
        draw_rectangle(swatch, 16.0 * u, 20.0 * u, 24.0 * u, body);
        draw_rectangle_lines(swatch, 16.0 * u, 20.0 * u, 24.0 * u, 3.0, rim);
        text(&line, x, 36.0 * u, size, INK);
    }
    let middle = area.w * 0.5;
    centered(
        &format!("Round {}", view.battle.round()),
        middle,
        24.0 * u,
        26.0 * u,
        GOLD_EDGE,
    );
    let turn = match view.active() {
        Some(stack) if view.idle => {
            let name = stack_label(view.battle, stack.id, view.names);
            if view.human {
                format!("Your order: {name}")
            } else {
                format!("{name} is deciding...")
            }
        }
        _ => String::new(),
    };
    centered(&turn, middle, 47.0 * u, 21.0 * u, INK);
}

fn button(b: &Button, unit: f32, pointer: Vec2, live: bool) {
    let enabled = b.enabled && live;
    let hot = enabled && b.rect.contains(pointer);
    let fill = if hot {
        Color::new(0.36, 0.28, 0.46, 1.0)
    } else if enabled {
        Color::new(0.25, 0.21, 0.33, 1.0)
    } else {
        Color::new(0.16, 0.15, 0.19, 1.0)
    };
    let r = b.rect;
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle_lines(
        r.x,
        r.y,
        r.w,
        r.h,
        2.0,
        if hot { GOLD_EDGE } else { PANEL_EDGE },
    );
    let ink = if enabled { INK } else { DIM };
    let width = r.w - 12.0 * unit;
    let label = fitted(&b.label, 22.0 * unit, width);
    centered(&label, r.x + r.w * 0.5, r.y + r.h * 0.46, 22.0 * unit, ink);
    let detail = fitted(&b.detail, 16.0 * unit, width);
    centered(&detail, r.x + r.w * 0.5, r.y + r.h * 0.84, 16.0 * unit, DIM);
}

/// The two lines describing a stack.
fn stack_lines(view: &View, stack: &BattleStack) -> [String; 2] {
    let s = &stack.stats;
    let mut first = format!(
        "{}  x{}   health {}/{}   attack {}  defense {}  damage {}-{}  speed {}",
        stack_label(view.battle, stack.id, view.names),
        stack.count,
        stack.top_hp,
        s.hit_points,
        s.attack,
        s.defense,
        s.damage_min,
        s.damage_max,
        stack.speed(),
    );
    if s.has(Ability::Ranged) {
        first.push_str(&format!("  shots {}", stack.shots_left));
    }
    let mut traits: Vec<String> = s.abilities.iter().map(|a| format!("{a:?}")).collect();
    traits.extend(stack.buffs.iter().map(|b| {
        format!(
            "{:+} {} ({} rounds)",
            b.amount,
            buff_word(b.kind),
            b.rounds_left
        )
    }));
    if stack.defending {
        traits.push("defending".to_owned());
    }
    if stack.stunned {
        traits.push("stunned".to_owned());
    }
    [first, traits.join(", ")]
}

fn hint(view: &View) -> String {
    if let Some(error) = view.error {
        return error.to_owned();
    }
    if view.battle.outcome().is_some() {
        return String::new();
    }
    if !view.human {
        return "The computer is playing. Press A to finish the battle at once.".to_owned();
    }
    match view.mode {
        Mode::Targeting(id) => {
            let name = view
                .active()
                .map_or_else(String::new, |s| spell_name(view.battle, s.side, id));
            format!("Choose a target for {name}. [Esc] cancels.")
        }
        _ if view.active().is_some_and(BattleStack::can_shoot) => {
            "Click a lit hex to move, an enemy to shoot, Shift-click an enemy to strike.".to_owned()
        }
        _ => "Click a lit hex to move. Click an enemy near one of its sides to attack from there."
            .to_owned(),
    }
}

fn command_panel(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.actions;
    panel(area);
    for b in view.buttons {
        button(b, u, view.pointer, view.dialog.is_none());
    }
    let width = area.w - 20.0 * u;
    let focus = view
        .hovered
        .and_then(|h| view.battle.stack_at(h))
        .or_else(|| view.active());
    if let Some(stack) = focus {
        for (i, line) in stack_lines(view, stack).iter().enumerate() {
            let size = 19.0 * u;
            let y = area.y + (82.0 + 24.0 * i as f32) * u;
            let color = if i == 0 { INK } else { DIM };
            text(
                &fitted(line, size, width),
                area.x + 10.0 * u,
                y,
                size,
                color,
            );
        }
    }
    let color = if view.error.is_some() {
        ORANGE
    } else {
        SKYBLUE
    };
    let line = fitted(&hint(view), 19.0 * u, width);
    text(
        &line,
        area.x + 10.0 * u,
        area.y + 150.0 * u,
        19.0 * u,
        color,
    );
}

fn log_panel(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.log;
    panel(area);
    text(
        "Battle log",
        area.x + 12.0 * u,
        area.y + 24.0 * u,
        22.0 * u,
        GOLD_EDGE,
    );
    let lines = view.log.len();
    for (i, line) in view.log.iter().enumerate() {
        let size = 19.0 * u;
        let color = if i + 1 == lines { INK } else { DIM };
        let y = area.y + (48.0 + 21.0 * i as f32) * u;
        text(
            &fitted(line, size, area.w - 24.0 * u),
            area.x + 12.0 * u,
            y,
            size,
            color,
        );
    }
}

/// A damage estimate beside the pointer.
fn tooltip(view: &View) {
    let Some(tip) = view.tooltip else {
        return;
    };
    let u = view.screen.unit;
    let size = 21.0 * u;
    let width = measure_text(tip, None, size as u16, 1.0).width + 20.0 * u;
    let x = (view.pointer.x + 18.0 * u).min(view.screen.header.w - width);
    let y = (view.pointer.y + 22.0 * u).min(view.screen.log.y - 32.0 * u);
    panel(Rect::new(x, y, width, 32.0 * u));
    text(tip, x + 10.0 * u, y + 22.0 * u, size, INK);
}

fn dialog_frame(dialog: &Dialog, unit: f32) {
    panel(dialog.rect);
    centered(
        &dialog.title,
        dialog.rect.x + dialog.rect.w * 0.5,
        dialog.rect.y + 32.0 * unit,
        28.0 * unit,
        GOLD_EDGE,
    );
}

/// A dialog with lines of text above its buttons.
pub fn message_box(dialog: &Dialog, lines: &[String], unit: f32, pointer: Vec2) {
    let r = dialog.rect;
    draw_rectangle(
        r.x + 8.0,
        r.y + 8.0,
        r.w,
        r.h,
        Color::new(0.0, 0.0, 0.0, 0.45),
    );
    dialog_frame(dialog, unit);
    for (i, line) in lines.iter().enumerate() {
        let size = 21.0 * unit;
        centered(
            &fitted(line, size, r.w - 24.0 * unit),
            r.x + r.w * 0.5,
            r.y + (66.0 + 24.0 * i as f32) * unit,
            size,
            INK,
        );
    }
    for b in &dialog.buttons {
        button(b, unit, pointer, true);
    }
}

/// Height in pixels that `message_box` needs for its lines.
pub fn lines_height(lines: usize, screen: &ScreenLayout) -> f32 {
    lines as f32 * 24.0 * screen.unit
}

/// Draws the whole battle screen.
pub fn battlefield(view: &View) {
    backdrop();
    ground(&view.screen.hex);
    highlights(view);
    for &hex in view.battle.obstacles() {
        rock(&view.screen.hex, hex);
    }
    aim(view);
    stacks(view);
    floats(view);
    header(view);
    command_panel(view);
    log_panel(view);
    banner(view);
    if let Some(open) = view.dialog {
        dialog_frame(open, view.screen.unit);
        for b in &open.buttons {
            button(b, view.screen.unit, view.pointer, true);
        }
    } else {
        tooltip(view);
    }
}
