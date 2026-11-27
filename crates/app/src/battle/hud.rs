//! The wooden interface around the battleground: top bar, turn order, orders, log, tooltips
//! and dialogs.

use super::digits;
use super::ink::{Face, Pen};
use super::input::Mode;
use super::layout::ScreenLayout;
use super::panels::{Button, Dialog};
use super::text::{buff_word, spell_name, stack_label};
use super::token::{faded, mirrored, stand};
use super::turns::{upcoming, Slot};
use super::View;
use crate::sprites::{ButtonState, Sprites};
use crate::style;
use macroquad::prelude::*;
use realm_combat::{BattleStack, Side, StackId};

/// A strip of planking with a brass edge.
fn plank(r: Rect, s: f32) {
    style::wood(r, s);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0 * s.max(1.0), style::BRASS_DARK);
}

fn header(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.header;
    plank(area, u);
    let name_pen = Pen::new(view.sprites, Face::Title, 40.0 * u);
    let flag_scale = (3.0 * u).round().max(1.0);
    for side in [Side::Attacker, Side::Defender] {
        let art = &view.sides[side.index()];
        let line = view.names.side(side);
        let width = name_pen.width(line);
        let flag = 16.0 * flag_scale;
        let (flag_x, name_x) = match side {
            Side::Attacker => (area.x + 14.0 * u, area.x + 22.0 * u + flag),
            Side::Defender => (
                area.right() - 14.0 * u - flag,
                area.right() - 22.0 * u - flag - width,
            ),
        };
        stand(
            view.sprites,
            &view.sprites.flag(),
            vec2(flag_x + flag * 0.5, area.y + (area.h + flag) * 0.5),
            flag_scale,
            side == Side::Defender,
            get_time() as f32,
            art.color,
        );
        name_pen.shadowed(line, name_x, area.y + area.h * 0.69, style::CREAM);
        if let Some(focus) = view.battle.focus(side) {
            let pen = Pen::new(view.sprites, Face::Body, 18.0 * u);
            let label = format!("Focus {focus}");
            let x = match side {
                Side::Attacker => name_x + width + 18.0 * u,
                Side::Defender => name_x - 18.0 * u - pen.width(&label),
            };
            pen.shadowed(&label, x, area.y + area.h * 0.65, style::GOLD);
        }
    }
    let middle = area.x + area.w * 0.5;
    Pen::new(view.sprites, Face::Title, 36.0 * u).centered_shadowed(
        &format!("Round {}", view.battle.round()),
        middle,
        area.y + 28.0 * u,
        style::GOLD,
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
    Pen::new(view.sprites, Face::Body, 17.0 * u).centered_shadowed(
        &turn,
        middle,
        area.y + 47.0 * u,
        style::CREAM,
    );
}

/// One entry of the turn order: the creature, its owner's colour and its count.
fn turn_card(view: &View, id: StackId, card: Rect, current: bool) {
    let u = view.screen.unit;
    let Some(stack) = view.battle.stack(id) else {
        return;
    };
    let color = view.sides[stack.side.index()].color;
    draw_rectangle(
        card.x - 2.0,
        card.y - 2.0,
        card.w + 4.0,
        card.h + 4.0,
        style::OUTLINE,
    );
    style::parchment(card, u);
    draw_rectangle(card.x, card.y, card.w, card.h, faded(color, 0.22));
    draw_rectangle(card.x, card.bottom() - 5.0 * u, card.w, 5.0 * u, color);
    let scale = (card.w / 22.0).floor().max(1.0);
    stand(
        view.sprites,
        &view.sprites.unit(&stack.stats.id),
        vec2(card.x + card.w * 0.5, card.y + 1.0 * u + 16.0 * scale),
        scale,
        mirrored(stack.side),
        0.0,
        WHITE,
    );
    let count = view
        .animator
        .view(id)
        .map_or(i64::from(stack.count), |v| v.count());
    digits::draw(
        count,
        vec2(card.x + card.w * 0.5, card.bottom() - 11.0 * u),
        (2.0 * u).round().max(1.0),
        style::INK,
    );
    let (edge, thick) = if current {
        (style::GOLD, 3.0)
    } else {
        (style::BRASS_DARK, 1.5)
    };
    draw_rectangle_lines(
        card.x,
        card.y,
        card.w,
        card.h,
        thick * 2.0 * u.max(0.8),
        edge,
    );
}

/// The stacks about to act, left to right.
fn turn_strip(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.turns;
    plank(area, u);
    let title = Pen::new(view.sprites, Face::Title, 32.0 * u);
    title.shadowed(
        "Turn order",
        area.x + 16.0 * u,
        area.y + area.h * 0.67,
        style::GOLD,
    );
    if view.battle.outcome().is_some() {
        Pen::new(view.sprites, Face::Body, 18.0 * u).shadowed(
            "The battle is over.",
            area.x + 40.0 * u + title.width("Turn order"),
            area.y + area.h * 0.62,
            style::CREAM,
        );
    }
    let (card_w, gap) = ((48.0 * u).round(), (8.0 * u).round());
    let mut x = area.x + 40.0 * u + title.width("Turn order");
    for (i, slot) in upcoming(view.battle, 24).into_iter().enumerate() {
        let wide = match slot {
            Slot::Turn(_) => card_w,
            Slot::Round(_) => (28.0 * u).round(),
        };
        if x + wide > area.right() - 12.0 * u {
            break;
        }
        match slot {
            Slot::Turn(id) => {
                let card = Rect::new(
                    x.round(),
                    (area.y + 5.0 * u).round(),
                    card_w,
                    area.h - (10.0 * u).round(),
                );
                turn_card(view, id, card, i == 0);
            }
            Slot::Round(round) => {
                let middle = (x + wide * 0.5).round();
                draw_rectangle(middle - 1.0, area.y + 8.0 * u, 2.0, 24.0 * u, style::BRASS);
                Pen::new(view.sprites, Face::Body, 15.0 * u).centered_shadowed(
                    &format!("R{round}"),
                    middle,
                    area.bottom() - 12.0 * u,
                    style::GOLD,
                );
            }
        }
        x += wide + gap;
    }
}

fn button(sprites: &Sprites, b: &Button, unit: f32, pointer: Vec2, live: bool) {
    let enabled = b.enabled && live;
    let hot = enabled && b.rect.contains(pointer);
    let state = match (hot, is_mouse_button_down(MouseButton::Left)) {
        (true, true) => ButtonState::Pressed,
        (true, false) => ButtonState::Hover,
        _ => ButtonState::Normal,
    };
    let r = b.rect;
    sprites.draw_button(r, state);
    if !enabled {
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.16, 0.10, 0.06, 0.45));
    }
    if hot {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, style::GOLD);
    }
    let sunk = if state == ButtonState::Pressed {
        1.0
    } else {
        0.0
    };
    let ink = if enabled {
        style::INK
    } else {
        faded(style::INK, 0.65)
    };
    let width = r.w - 14.0 * unit;
    let middle = r.x + r.w * 0.5;
    let label = Pen::new(sprites, Face::Body, 20.0 * unit);
    label.centered(
        &label.fitted(&b.label, width),
        middle,
        r.y + r.h * 0.46 + sunk,
        ink,
    );
    let detail = Pen::new(sprites, Face::Body, 14.0 * unit);
    detail.centered(
        &detail.fitted(&b.detail, width),
        middle,
        r.y + r.h * 0.76 + sunk,
        faded(ink, 0.8),
    );
}

/// The two lines describing a stack.
fn stack_lines(view: &View, stack: &BattleStack) -> [String; 2] {
    let s = &stack.stats;
    let first = format!(
        "{}  x{}",
        stack_label(view.battle, stack.id, view.names),
        stack.count
    );
    let mut second = format!(
        "Health {}/{}   Attack {}   Defense {}   Damage {}-{}   Speed {}",
        stack.top_hp,
        s.hit_points,
        s.attack,
        s.defense,
        s.damage_min,
        s.damage_max,
        stack.speed(),
    );
    if s.has(realm_core::Ability::Ranged) {
        second.push_str(&format!("   Shots {}", stack.shots_left));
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
    if traits.is_empty() {
        [first, second]
    } else {
        [format!("{first}   -   {}", traits.join(", ")), second]
    }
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
    view.sprites.draw_panel(area);
    for b in view.buttons {
        button(view.sprites, b, u, view.pointer, view.dialog.is_none());
    }
    // A parchment slip under the buttons describes a stack.
    let slip = Rect::new(
        area.x + 8.0 * u,
        area.y + 60.0 * u,
        area.w - 16.0 * u,
        56.0 * u,
    );
    style::parchment(slip, u);
    draw_rectangle_lines(slip.x, slip.y, slip.w, slip.h, 2.0, style::BRASS_DARK);
    let focus = view
        .hovered
        .and_then(|h| view.battle.stack_at(h))
        .or_else(|| view.active());
    let width = slip.w - 24.0 * u;
    if let Some(stack) = focus {
        let [name, numbers] = stack_lines(view, stack);
        let color = view.sides[stack.side.index()].color;
        draw_rectangle(slip.x, slip.y, 6.0 * u, slip.h, color);
        let pen = Pen::new(view.sprites, Face::Body, 19.0 * u);
        pen.left(
            &pen.fitted(&name, width),
            slip.x + 16.0 * u,
            slip.y + 24.0 * u,
            style::RUBRIC,
        );
        let pen = Pen::new(view.sprites, Face::Body, 17.0 * u);
        pen.left(
            &pen.fitted(&numbers, width),
            slip.x + 16.0 * u,
            slip.y + 46.0 * u,
            style::INK,
        );
    }
    let color = if view.error.is_some() {
        Color::new(1.0, 0.62, 0.30, 1.0)
    } else {
        style::CREAM
    };
    let pen = Pen::new(view.sprites, Face::Body, 16.0 * u);
    pen.shadowed(
        &pen.fitted(&hint(view), area.w - 28.0 * u),
        area.x + 16.0 * u,
        area.y + 137.0 * u,
        color,
    );
}

fn log_panel(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.log;
    style::panel(area, u * 1.2);
    Pen::new(view.sprites, Face::Title, 30.0 * u).left(
        "Battle log",
        area.x + 20.0 * u,
        area.y + 34.0 * u,
        style::RUBRIC,
    );
    let rule = area.y + 42.0 * u;
    draw_line(
        area.x + 20.0 * u,
        rule,
        area.right() - 20.0 * u,
        rule,
        1.5,
        faded(style::BRASS_DARK, 0.6),
    );
    let pen = Pen::new(view.sprites, Face::Body, 16.0 * u);
    let lines = view.log.len();
    if lines == 0 {
        pen.left(
            "The armies face each other.",
            area.x + 20.0 * u,
            area.y + 59.0 * u,
            style::INK_FAINT,
        );
    }
    for (i, line) in view.log.iter().enumerate() {
        let color = if i + 1 == lines {
            style::INK
        } else {
            style::INK_FAINT
        };
        pen.left(
            &pen.fitted(line, area.w - 40.0 * u),
            area.x + 20.0 * u,
            area.y + (57.0 + 15.0 * i as f32) * u,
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
    let pen = Pen::new(view.sprites, Face::Body, 19.0 * u);
    let width = pen.width(tip) + 28.0 * u;
    let x = (view.pointer.x + 18.0 * u).min(view.screen.size.x - view.screen.edge - width);
    let y = (view.pointer.y + 22.0 * u).min(view.screen.turns.y - 40.0 * u);
    let r = Rect::new(x.round(), y.round(), width.round(), 36.0 * u);
    draw_rectangle(
        r.x + 3.0,
        r.y + 4.0,
        r.w,
        r.h,
        Color::new(0.0, 0.0, 0.0, 0.35),
    );
    style::parchment(r, u);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, style::BRASS_DARK);
    pen.left(tip, r.x + 14.0 * u, r.y + 24.0 * u, style::INK);
}

/// Dims the screen and draws a dialog's parchment and heading.
fn dialog_frame(sprites: &Sprites, screen: &ScreenLayout, dialog: &Dialog) {
    let u = screen.unit;
    draw_rectangle(
        0.0,
        0.0,
        screen.size.x,
        screen.size.y,
        Color::new(0.03, 0.02, 0.0, 0.45),
    );
    let r = dialog.rect;
    draw_rectangle(
        r.x + 7.0 * u,
        r.y + 9.0 * u,
        r.w,
        r.h,
        Color::new(0.0, 0.0, 0.0, 0.45),
    );
    style::panel(r, u * 1.8);
    let pen = Pen::new(sprites, Face::Title, 38.0 * u);
    pen.centered(
        &pen.fitted(&dialog.title, r.w - 36.0 * u),
        r.x + r.w * 0.5,
        r.y + 45.0 * u,
        style::RUBRIC,
    );
}

/// A dialog with lines of text above its buttons. Lines marked `-- like this --` are
/// sub-headings.
pub fn message_box(
    sprites: &Sprites,
    screen: &ScreenLayout,
    dialog: &Dialog,
    lines: &[String],
    pointer: Vec2,
) {
    dialog_frame(sprites, screen, dialog);
    let u = screen.unit;
    let r = dialog.rect;
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + (78.0 + 24.0 * i as f32) * u;
        let heading = line.strip_prefix("-- ").and_then(|l| l.strip_suffix(" --"));
        let (text, size, color) = match heading {
            Some(text) => (text, 20.0, style::RUBRIC),
            None => (line.as_str(), 18.0, style::INK),
        };
        let pen = Pen::new(sprites, Face::Body, size * u);
        let text = pen.fitted(text, r.w - 40.0 * u);
        pen.centered(&text, r.x + r.w * 0.5, y, color);
        if heading.is_some() {
            let half = pen.width(&text) * 0.5 + 14.0 * u;
            let middle = r.x + r.w * 0.5;
            for (from, to) in [
                (r.x + 40.0 * u, middle - half),
                (middle + half, r.right() - 40.0 * u),
            ] {
                draw_line(from, y - 6.0 * u, to, y - 6.0 * u, 1.5, style::BRASS);
            }
        }
    }
    for b in &dialog.buttons {
        button(sprites, b, u, pointer, true);
    }
}

/// Height in pixels that [`message_box`] needs for its lines.
pub fn lines_height(lines: usize, screen: &ScreenLayout) -> f32 {
    lines as f32 * 24.0 * screen.unit
}

/// The frame around the window.
pub fn window_frame(screen: &ScreenLayout) {
    let whole = Rect::new(0.0, 0.0, screen.size.x, screen.size.y);
    style::frame(whole, screen.edge / 8.0);
}

/// The bars and panels around the battleground.
pub fn chrome(view: &View) {
    header(view);
    turn_strip(view);
    command_panel(view);
    log_panel(view);
    window_frame(view.screen);
}

/// An open dialog, or the tooltip.
pub fn overlay(view: &View) {
    let Some(open) = view.dialog else {
        tooltip(view);
        return;
    };
    dialog_frame(view.sprites, view.screen, open);
    for b in &open.buttons {
        button(view.sprites, b, view.screen.unit, view.pointer, true);
    }
}
