//! The interface around the battleground: top bar, turn order, orders, log, tooltips and
//! dialogs.

use super::figures::{creature_bust, Pictures};
use super::ink::{Face, Pen};
use super::input::Mode;
use super::layout::ScreenLayout;
use super::paint::{diamond, disc, faded, gradient_v, metal_ring, mix, rgb, shrink, soft_ellipse};
use super::panels::{Button, Dialog};
use super::skin::{self, Press};
use super::text::{buff_word, spell_name, stack_label};
use super::turns::{upcoming, Slot};
use super::View;
use macroquad::prelude::*;
use realm_combat::{BattleStack, Side, StackId};

/// An enamel boss in a side's colour, set in brass.
fn boss(centre: Vec2, radius: f32, color: Color, u: f32) {
    metal_ring(
        centre,
        radius + 3.5 * u,
        radius,
        skin::GOLD_PALE,
        skin::BRASS_DEEP,
    );
    disc(
        centre,
        radius,
        mix(color, WHITE, 0.18),
        mix(color, skin::NIGHT, 0.45),
    );
    diamond(
        centre,
        Vec2::splat(radius * 0.55),
        skin::GOLD_PALE,
        skin::BRASS_DEEP,
    );
}

fn header(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.header;
    let pictures = view.pictures;
    skin::wood(pictures.art, area, u);
    skin::rail(
        Rect::new(area.x, area.bottom() - 5.0 * u, area.w, 5.0 * u),
        u,
    );
    let name_pen = Pen::new(pictures.fonts, Face::Title, 32.0 * u);
    for side in [Side::Attacker, Side::Defender] {
        let color = view.sides[side.index()].color;
        let line = view.names.side(side);
        let width = name_pen.width(line);
        let middle = area.y + area.h * 0.47;
        let (boss_x, name_x) = match side {
            Side::Attacker => (area.x + 30.0 * u, area.x + 56.0 * u),
            Side::Defender => (area.right() - 30.0 * u, area.right() - 56.0 * u - width),
        };
        boss(vec2(boss_x, middle), 14.0 * u, color, u);
        name_pen.shadowed(line, name_x, middle + 11.0 * u, skin::IVORY);
        // Plates run outwards from the name, towards the middle of the bar.
        let mut edge = match side {
            Side::Attacker => name_x + width,
            Side::Defender => name_x,
        };
        if let Some(focus) = view.battle.focus(side) {
            let pen = Pen::new(pictures.fonts, Face::Body, 18.0 * u);
            let label = format!("Focus {focus}");
            let w = pen.width(&label) + 36.0 * u;
            let x = match side {
                Side::Attacker => name_x + width + 18.0 * u,
                Side::Defender => name_x - 18.0 * u - w,
            };
            edge = match side {
                Side::Attacker => x + w,
                Side::Defender => x,
            };
            let plate = Rect::new(x, middle - 14.0 * u, w, 28.0 * u);
            skin::lacquer(plate, 12.0 * u, u, skin::BRASS);
            diamond(
                vec2(plate.x + 15.0 * u, middle),
                vec2(5.0, 7.0) * u,
                rgb(190, 232, 255),
                rgb(52, 96, 190),
            );
            pen.shadowed(&label, plate.x + 25.0 * u, middle + 6.0 * u, skin::IVORY);
        }
        spirit_plate(view, side, edge, middle);
    }
    let middle = area.x + area.w * 0.5;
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
    let small = Pen::new(pictures.fonts, Face::Body, 17.0 * u);
    let wide = (small.width(&turn) + 70.0 * u).max(300.0 * u);
    let plate = Rect::new(
        middle - wide * 0.5,
        area.y + 2.0 * u,
        wide,
        area.h - 5.0 * u,
    );
    skin::lacquer(plate, 11.0 * u, u, skin::GOLD);
    Pen::new(pictures.fonts, Face::Title, 26.0 * u).centered_shadowed(
        &format!("Round {}", view.battle.round()),
        middle,
        plate.y + if turn.is_empty() { 32.0 } else { 23.0 } * u,
        skin::GOLD_PALE,
    );
    small.centered(&turn, middle, plate.y + 40.0 * u, skin::IVORY);
    for x in [plate.x + 18.0 * u, plate.right() - 18.0 * u] {
        diamond(
            vec2(x, plate.y + 16.0 * u),
            vec2(5.0, 8.0) * u,
            skin::GOLD_PALE,
            skin::BRASS_DEEP,
        );
    }
}

/// Morale and luck of a side's creatures (they all share them), on a plate beside `edge`.
fn spirit_plate(view: &View, side: Side, edge: f32, middle: f32) {
    let u = view.screen.unit;
    let Some(first) = view
        .battle
        .stacks()
        .iter()
        .find(|s| s.side == side && !s.is_machine())
    else {
        return;
    };
    let pen = Pen::new(view.pictures.fonts, Face::Body, 18.0 * u);
    let label = format!("Morale {}   Luck {}", signed(first.morale), signed(first.luck));
    let w = pen.width(&label) + 24.0 * u;
    let x = match side {
        Side::Attacker => edge + 12.0 * u,
        Side::Defender => edge - 12.0 * u - w,
    };
    let plate = Rect::new(x, middle - 14.0 * u, w, 28.0 * u);
    let tint = match first.morale.signum() {
        1 => rgb(150, 220, 120),
        -1 => rgb(240, 130, 110),
        _ => skin::IVORY,
    };
    skin::lacquer(plate, 12.0 * u, u, skin::BRASS);
    pen.shadowed(&label, plate.x + 12.0 * u, middle + 6.0 * u, tint);
}

/// One entry of the turn order: the creature's head in a ring of its owner's colour, with
/// its count below.
fn turn_card(view: &View, id: StackId, centre: Vec2, radius: f32, current: bool) {
    let u = view.screen.unit;
    let Some(stack) = view.battle.stack(id) else {
        return;
    };
    let color = view.sides[stack.side.index()].color;
    if current {
        soft_ellipse(
            centre,
            Vec2::splat(radius * 1.75),
            0.55,
            faded(skin::GOLD_PALE, 0.65),
        );
    }
    disc(
        centre + vec2(0.0, 2.0 * u),
        radius + 4.5 * u,
        faded(skin::NIGHT, 0.7),
        faded(skin::NIGHT, 0.7),
    );
    disc(
        centre,
        radius,
        mix(color, rgb(236, 222, 190), 0.45),
        mix(color, skin::NIGHT, 0.55),
    );
    creature_bust(view.pictures, &stack.stats.id, stack.side, centre, radius);
    metal_ring(
        centre,
        radius + 3.5 * u,
        radius - 0.5 * u,
        mix(color, WHITE, 0.35),
        mix(color, skin::NIGHT, 0.35),
    );
    let (lit, dim) = if current {
        (skin::GOLD_PALE, skin::GOLD)
    } else {
        (skin::GOLD, skin::BRASS_DEEP)
    };
    metal_ring(centre, radius + 5.0 * u, radius + 3.0 * u, lit, dim);

    let count = view
        .animator
        .view(id)
        .map_or(i64::from(stack.count), |v| v.count())
        .to_string();
    let pen = Pen::new(view.pictures.fonts, Face::Title, 15.0 * u);
    let wide = (pen.width(&count) + 12.0 * u).max(26.0 * u);
    let plate = Rect::new(
        centre.x - wide * 0.5,
        centre.y + radius - 7.0 * u,
        wide,
        17.0 * u,
    );
    skin::lacquer(plate, 6.0 * u, u, skin::GOLD);
    pen.centered(&count, centre.x, plate.y + 13.0 * u, skin::GOLD_PALE);
}

/// The stacks about to act, left to right.
fn turn_strip(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.turns;
    let fonts = view.pictures.fonts;
    skin::wood(view.pictures.art, area, u);
    skin::rail(Rect::new(area.x, area.y, area.w, 4.0 * u), u);
    let title = Pen::new(fonts, Face::Title, 24.0 * u);
    title.shadowed(
        "Turn order",
        area.x + 18.0 * u,
        area.y + area.h * 0.65,
        skin::GOLD,
    );
    let mut x = area.x + 42.0 * u + title.width("Turn order");
    if view.battle.outcome().is_some() {
        Pen::new(fonts, Face::Body, 19.0 * u).shadowed(
            "The battle is over.",
            x,
            area.y + area.h * 0.63,
            skin::IVORY,
        );
    }
    let middle_y = (area.y + area.h * 0.47).round();
    let mut first = true;
    // Set from the waiting marker to the next round: those stacks act last.
    let mut waited = false;
    for slot in upcoming(view.battle, 24) {
        let current = first && matches!(slot, Slot::Turn(_));
        let radius = if current { 25.0 } else { 22.0 } * u;
        let wide = match slot {
            Slot::Turn(_) => radius * 2.0 + 10.0 * u,
            Slot::Round(_) => 32.0 * u,
            Slot::Waiting => 30.0 * u,
        };
        if x + wide > area.right() - 16.0 * u {
            break;
        }
        match slot {
            Slot::Turn(id) => {
                first = false;
                let centre = vec2(x + wide * 0.5, middle_y);
                turn_card(view, id, centre, radius, current);
                if waited {
                    let corner = centre + vec2(radius * 0.78, -radius * 0.78);
                    disc(corner, 9.0 * u, skin::NIGHT, skin::GOLD);
                    hourglass(corner, 5.5 * u, skin::GOLD_PALE);
                }
            }
            Slot::Round(round) => {
                waited = false;
                let at = x + wide * 0.5;
                diamond(
                    vec2(at, area.y + area.h * 0.38),
                    vec2(6.0, 13.0) * u,
                    skin::GOLD_PALE,
                    skin::BRASS_DEEP,
                );
                Pen::new(fonts, Face::Title, 15.0 * u).centered_shadowed(
                    &format!("R{round}"),
                    at,
                    area.bottom() - 11.0 * u,
                    skin::GOLD,
                );
            }
            Slot::Waiting => {
                waited = true;
                let at = x + wide * 0.5;
                hourglass(vec2(at, area.y + area.h * 0.38), 10.0 * u, skin::GOLD_PALE);
                Pen::new(fonts, Face::Title, 15.0 * u).centered_shadowed(
                    "Wait",
                    at,
                    area.bottom() - 11.0 * u,
                    skin::GOLD,
                );
            }
        }
        x += wide + 8.0 * u;
    }
}

/// A small hourglass, `half` tall above and below `centre`: the mark of a stack that waited.
fn hourglass(centre: Vec2, half: f32, color: Color) {
    let w = half * 0.75;
    let dark = skin::NIGHT;
    for (grow, c) in [(1.5, dark), (0.0, color)] {
        let (t, b) = (centre.y - half - grow, centre.y + half + grow);
        draw_triangle(vec2(centre.x - w - grow, t), vec2(centre.x + w + grow, t), vec2(centre.x, centre.y + grow * 0.5), c);
        draw_triangle(vec2(centre.x - w - grow, b), vec2(centre.x + w + grow, b), vec2(centre.x, centre.y - grow * 0.5), c);
    }
    // Sand in the lower bulb.
    draw_triangle(
        vec2(centre.x - w * 0.55, centre.y + half * 0.85),
        vec2(centre.x + w * 0.55, centre.y + half * 0.85),
        vec2(centre.x, centre.y + half * 0.3),
        rgb(214, 150, 60),
    );
}

fn button(pictures: Pictures, b: &Button, unit: f32, pointer: Vec2, live: bool) {
    let enabled = b.enabled && live;
    let hot = enabled && b.rect.contains(pointer);
    let press = match (enabled, hot, is_mouse_button_down(MouseButton::Left)) {
        (false, ..) => Press::Off,
        (true, true, true) => Press::Down,
        (true, true, false) => Press::Hover,
        _ => Press::Idle,
    };
    let r = b.rect;
    let sunk = skin::brass_button(r, press, unit);
    let (ink, glint) = if enabled {
        (skin::INK, faded(skin::GOLD_PALE, 0.65))
    } else {
        (rgb(200, 188, 164), faded(skin::NIGHT, 0.8))
    };
    let width = r.w - 28.0 * unit;
    let middle = r.x + r.w * 0.5;
    // Embossed lettering: a glint just under the ink.
    let write = |pen: Pen, text: &str, y: f32, color: Color| {
        let text = pen.fitted(text, width);
        pen.centered(&text, middle, y + (1.2 * unit).max(1.0), glint);
        pen.centered(&text, middle, y, color);
    };
    // Key caps are small; a spell's description is something to read.
    let detail = if b.detail.starts_with('[') {
        14.5
    } else {
        16.5
    };
    write(
        Pen::new(pictures.fonts, Face::Title, 20.0 * unit),
        &b.label,
        r.y + r.h * 0.50 + sunk,
        ink,
    );
    write(
        Pen::new(pictures.fonts, Face::Body, detail * unit),
        &b.detail,
        r.y + r.h * 0.80 + sunk,
        faded(ink, 0.85),
    );
}

/// A stack's name, its traits and its numbers as label and value pairs.
fn stack_lines(view: &View, stack: &BattleStack) -> (String, String, Vec<(&'static str, String)>) {
    let s = &stack.stats;
    let name = format!(
        "{}  x{}",
        stack_label(view.battle, stack.id, view.names),
        stack.count
    );
    let mut numbers = vec![
        ("Health", format!("{}/{}", stack.top_hp, s.hit_points)),
        ("Attack", s.attack.to_string()),
        ("Defense", s.defense.to_string()),
        ("Damage", format!("{}-{}", s.damage_min, s.damage_max)),
        ("Speed", stack.speed().to_string()),
    ];
    if let Some(kind) = stack.machine {
        // A machine's work is its whole description.
        let numbers = vec![
            ("Health", format!("{}/{}", stack.top_hp, s.hit_points)),
            ("Defense", s.defense.to_string()),
        ];
        return (stack_label(view.battle, stack.id, view.names), kind.effect().to_owned(), numbers);
    }
    if s.has(realm_core::Ability::Ranged) {
        let supplied = view
            .battle
            .has_machine(stack.side, realm_core::MachineKind::QuiverWagon);
        let shots = if supplied { "no end".to_owned() } else { stack.shots_left.to_string() };
        numbers.push(("Shots", shots));
    }
    numbers.push(("Morale", signed(stack.morale)));
    numbers.push(("Luck", signed(stack.luck)));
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
    (name, traits.join(", "), numbers)
}

/// "+2", "-1", "0".
pub fn signed(n: i32) -> String {
    if n == 0 {
        "0".to_owned()
    } else {
        format!("{n:+}")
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
        _ if view.legal.iter().any(|a| matches!(a, realm_combat::Action::Batter { .. }))
            && view.hovered.is_some_and(|h| {
                view.battle.siege().and_then(|s| s.segment_at(h)).is_some()
            }) =>
        {
            "Click the wall or the gate beside you to batter it; the catapult hits it every round."
                .to_owned()
        }
        _ if view.active().is_some_and(BattleStack::can_shoot) => {
            "Click a lit hex to move, an enemy to shoot, Shift-click an enemy to strike.".to_owned()
        }
        _ => "Click a lit hex to move. Click an enemy near one of its sides to attack from there."
            .to_owned(),
    }
}

/// The black card under the buttons describing the stack under the pointer, or the one to
/// act.
fn stack_card(view: &View, card: Rect) {
    let u = view.screen.unit;
    let fonts = view.pictures.fonts;
    let focus = view
        .hovered
        .and_then(|h| view.battle.stack_at(h))
        .or_else(|| view.active());
    let Some(stack) = focus else {
        return;
    };
    skin::lacquer(card, 8.0 * u, u, skin::BRASS);
    let color = view.sides[stack.side.index()].color;
    let radius = card.h * 0.5 - 7.0 * u;
    let face = vec2(card.x + radius + 11.0 * u, card.y + card.h * 0.5);
    disc(
        face,
        radius,
        mix(color, rgb(236, 222, 190), 0.4),
        mix(color, skin::NIGHT, 0.55),
    );
    creature_bust(view.pictures, &stack.stats.id, stack.side, face, radius);
    metal_ring(
        face,
        radius + 3.0 * u,
        radius - 0.5 * u,
        mix(color, WHITE, 0.35),
        mix(color, skin::NIGHT, 0.35),
    );
    let left = face.x + radius + 14.0 * u;
    let width = card.right() - left - 12.0 * u;
    let (name, traits, numbers) = stack_lines(view, stack);
    let pen = Pen::new(fonts, Face::Title, 21.0 * u);
    let name = pen.fitted(&name, width);
    pen.shadowed(&name, left, card.y + 25.0 * u, skin::GOLD_PALE);
    let after = left + pen.width(&name) + 16.0 * u;
    let pen = Pen::new(fonts, Face::Body, 16.0 * u);
    pen.left(
        &pen.fitted(&traits, (card.right() - 12.0 * u - after).max(0.0)),
        after,
        card.y + 24.0 * u,
        skin::IVORY_DIM,
    );
    let label = Pen::new(fonts, Face::Body, 16.0 * u);
    let value = Pen::new(fonts, Face::Title, 20.0 * u);
    let mut x = left;
    for (word, number) in numbers {
        let wide = label.width(word) + value.width(&number) + 5.0 * u;
        if x + wide > card.right() - 8.0 * u {
            break;
        }
        let y = card.y + 49.0 * u;
        label.left(word, x, y, skin::IVORY_DIM);
        value.shadowed(&number, x + label.width(word) + 5.0 * u, y, skin::IVORY);
        x += wide + 17.0 * u;
    }
}

fn command_panel(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.actions;
    skin::wood(view.pictures.art, area, u);
    skin::rail(Rect::new(area.x, area.y, area.w, 4.0 * u), u);
    for b in view.buttons {
        button(view.pictures, b, u, view.pointer, view.dialog.is_none());
    }
    stack_card(
        view,
        Rect::new(
            area.x + 10.0 * u,
            area.y + 61.0 * u,
            area.w - 20.0 * u,
            62.0 * u,
        ),
    );
    let color = if view.error.is_some() {
        rgb(255, 160, 88)
    } else {
        skin::IVORY
    };
    let pen = Pen::new(view.pictures.fonts, Face::Body, 17.0 * u);
    pen.shadowed(
        &pen.fitted(&hint(view), area.w - 32.0 * u),
        area.x + 18.0 * u,
        area.y + 142.0 * u,
        color,
    );
}

fn log_panel(view: &View) {
    let u = view.screen.unit;
    let area = view.screen.log;
    let fonts = view.pictures.fonts;
    skin::wood(view.pictures.art, area, u);
    skin::rail(Rect::new(area.x, area.y, area.w, 4.0 * u), u);
    let page = Rect::new(
        area.x + 12.0 * u,
        area.y + 12.0 * u,
        area.w - 22.0 * u,
        area.h - 19.0 * u,
    );
    skin::parchment(view.pictures.art, page, u);
    skin::moulding(shrink(page, -5.0 * u), 5.0 * u);
    let title = Pen::new(fonts, Face::Title, 22.0 * u);
    let middle = page.x + page.w * 0.5;
    title.centered("Battle log", middle, page.y + 22.0 * u, skin::RUBRIC);
    let half = title.width("Battle log") * 0.5 + 14.0 * u;
    for (from, to) in [
        (page.x + 22.0 * u, middle - half),
        (middle + half, page.right() - 22.0 * u),
    ] {
        draw_line(
            from,
            page.y + 16.0 * u,
            to,
            page.y + 16.0 * u,
            1.4 * u,
            faded(skin::BRASS_DEEP, 0.7),
        );
    }
    let pen = Pen::new(fonts, Face::Body, 16.5 * u);
    let lines = view.log.len();
    let left = page.x + 18.0 * u;
    if lines == 0 {
        pen.left(
            "The armies face each other.",
            left,
            page.y + 48.0 * u,
            skin::INK_SOFT,
        );
    }
    for (i, line) in view.log.iter().enumerate() {
        let color = if i + 1 == lines {
            skin::INK
        } else {
            skin::INK_SOFT
        };
        pen.left(
            &pen.fitted(line, page.w - 34.0 * u),
            left,
            page.y + (42.0 + 18.5 * i as f32) * u,
            color,
        );
    }
}

/// A sword (melee) or an arrow (shot) under the pointer's tip while an attack is planned.
fn strike_cursor(view: &View) {
    let shot = match view.intent {
        Some(realm_combat::Action::Attack { .. }) => false,
        Some(realm_combat::Action::Shoot { .. }) => true,
        _ => return,
    };
    // Drawn on a slightly larger unit than the HUD so it reads at a glance.
    let u = view.screen.unit * 1.35;
    let tip = view.pointer + vec2(3.0, 3.0) * u;
    // Pointing up and to the left, at the pointer, like an arrow cursor.
    let along = vec2(1.0, 1.0).normalize();
    let across = vec2(-along.y, along.x);
    let at = |t: f32, side: f32| tip + along * (t * u) + across * (side * u);
    let outline = skin::NIGHT;
    if shot {
        for (grow, c) in [(1.6, outline), (0.0, skin::IVORY)] {
            let g = grow * u;
            draw_line(at(4.0, 0.0).x, at(4.0, 0.0).y, at(24.0, 0.0).x, at(24.0, 0.0).y, 2.2 * u + 2.0 * g, c);
            draw_triangle(at(-grow, 0.0), at(8.0, 4.0 + grow), at(8.0, -4.0 - grow), c);
            for side in [-1.0, 1.0] {
                draw_line(at(19.0, 0.0).x, at(19.0, 0.0).y, at(25.0, 4.0 * side).x, at(25.0, 4.0 * side).y, 1.8 * u + 2.0 * g, c);
            }
        }
        return;
    }
    for (grow, blade, metal) in [(1.6, outline, outline), (0.0, skin::IVORY, skin::GOLD)] {
        // Blade from the point to the guard.
        draw_triangle(at(-grow, 0.0), at(4.0, 2.6 + grow), at(4.0, -2.6 - grow), blade);
        quad_strip(at(4.0, 2.6 + grow), at(4.0, -2.6 - grow), at(17.0, -2.6 - grow), at(17.0, 2.6 + grow), blade);
        // Cross-guard, grip and pommel.
        let (g0, g1) = (at(17.0, -6.5 - grow), at(17.0, 6.5 + grow));
        draw_line(g0.x, g0.y, g1.x, g1.y, 2.8 * u + 2.0 * grow * u, metal);
        let (h0, h1) = (at(17.0, 0.0), at(23.0, 0.0));
        draw_line(h0.x, h0.y, h1.x, h1.y, 2.6 * u + 2.0 * grow * u, metal);
        let pommel = at(24.5, 0.0);
        draw_circle(pommel.x, pommel.y, 2.4 * u + grow * u, metal);
    }
    let (r0, r1) = (at(3.0, 0.0), at(16.0, 0.0));
    draw_line(r0.x, r0.y, r1.x, r1.y, 0.9 * u, skin::IVORY_DIM);
}

fn quad_strip(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

/// The attack preview beside the pointer: damage and kills in gold, then the rest.
fn tooltip(view: &View) {
    let Some(tip) = view.tooltip.filter(|t| !t.is_empty()) else {
        return;
    };
    let u = view.screen.unit;
    let head = Pen::new(view.pictures.fonts, Face::Title, 19.0 * u);
    let body = Pen::new(view.pictures.fonts, Face::Body, 16.0 * u);
    let row = 21.0 * u;
    let width = tip
        .iter()
        .enumerate()
        .map(|(i, line)| if i == 0 { head.width(&line.text) } else { body.width(&line.text) })
        .fold(0.0, f32::max)
        + 28.0 * u;
    let height = 14.0 * u + row * tip.len() as f32;
    // Beside the sword cursor, kept on screen and above the turn strip.
    let x = (view.pointer.x + 34.0 * u).min(view.screen.size.x - view.screen.edge - width);
    let y = (view.pointer.y + 24.0 * u).min(view.screen.turns.y - height - 4.0 * u);
    let r = Rect::new(x.round(), y.round(), width.round(), height.round());
    skin::lacquer(r, 8.0 * u, u, skin::GOLD);
    for (i, line) in tip.iter().enumerate() {
        let baseline = r.y + 22.0 * u + row * i as f32;
        if i == 0 {
            head.left(&line.text, r.x + 14.0 * u, baseline, skin::GOLD_PALE);
        } else {
            let color = if line.warning { rgb(255, 170, 140) } else { skin::IVORY };
            body.left(&line.text, r.x + 14.0 * u, baseline, color);
        }
    }
}

/// Dims the screen and draws a dialog's page and heading.
fn dialog_frame(pictures: Pictures, screen: &ScreenLayout, dialog: &Dialog) {
    let u = screen.unit;
    draw_rectangle(
        0.0,
        0.0,
        screen.size.x,
        screen.size.y,
        Color::new(0.03, 0.02, 0.0, 0.55),
    );
    let r = dialog.rect;
    let outer = shrink(r, -12.0 * u);
    super::paint::rounded_glow(outer, 14.0 * u, 26.0 * u, Color::new(0.0, 0.0, 0.0, 0.6));
    skin::wood(pictures.art, outer, u);
    skin::parchment(pictures.art, shrink(r, 4.0 * u), u);
    skin::moulding(outer, 9.0 * u);
    skin::filigree(shrink(r, 4.0 * u), u);
    let pen = Pen::new(pictures.fonts, Face::Title, 34.0 * u);
    pen.centered(
        &pen.fitted(&dialog.title, r.w - 76.0 * u),
        r.x + r.w * 0.5,
        r.y + 43.0 * u,
        skin::RUBRIC,
    );
}

/// A dialog with lines of text above its buttons. Lines marked `-- like this --` are
/// sub-headings.
pub fn message_box(
    pictures: Pictures,
    screen: &ScreenLayout,
    dialog: &Dialog,
    lines: &[String],
    pointer: Vec2,
) {
    dialog_frame(pictures, screen, dialog);
    let u = screen.unit;
    let r = dialog.rect;
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + (78.0 + 24.0 * i as f32) * u;
        let heading = line.strip_prefix("-- ").and_then(|l| l.strip_suffix(" --"));
        let (text, face, size, color) = match heading {
            Some(text) => (text, Face::Title, 21.0, skin::RUBRIC),
            None => (line.as_str(), Face::Body, 19.0, skin::INK),
        };
        let pen = Pen::new(pictures.fonts, face, size * u);
        let text = pen.fitted(text, r.w - 40.0 * u);
        pen.centered(&text, r.x + r.w * 0.5, y, color);
        if heading.is_some() {
            let half = pen.width(&text) * 0.5 + 14.0 * u;
            let middle = r.x + r.w * 0.5;
            for (from, to) in [
                (r.x + 44.0 * u, middle - half),
                (middle + half, r.right() - 44.0 * u),
            ] {
                draw_line(from, y - 6.0 * u, to, y - 6.0 * u, 1.5, skin::BRASS);
            }
        }
    }
    for b in &dialog.buttons {
        button(pictures, b, u, pointer, true);
    }
}

/// Height in pixels that [`message_box`] needs for its lines.
pub fn lines_height(lines: usize, screen: &ScreenLayout) -> f32 {
    lines as f32 * 24.0 * screen.unit
}

/// The frame around the window.
pub fn window_frame(pictures: Pictures, screen: &ScreenLayout) {
    let (w, h, e) = (screen.size.x, screen.size.y, screen.edge);
    let u = screen.unit;
    for strip in [
        Rect::new(0.0, 0.0, w, e),
        Rect::new(0.0, h - e, w, e),
        Rect::new(0.0, e, e, h - 2.0 * e),
        Rect::new(w - e, e, e, h - 2.0 * e),
    ] {
        skin::wood(pictures.art, strip, u);
    }
    // Fine gold rules on both sides of the walnut.
    for (inset, thick, color) in [
        (0.0, 2.0 * u, skin::NIGHT),
        (2.0 * u, 1.5 * u, skin::BRASS),
        (e - 3.0 * u, 2.0 * u, skin::GOLD),
        (e - u, u.max(1.0), skin::NIGHT),
    ] {
        let r = Rect::new(inset, inset, w - 2.0 * inset, h - 2.0 * inset);
        super::paint::rounded_ring(r, 3.0 * u, thick, color, mix(color, skin::BRASS_DEEP, 0.35));
    }
    for x in [e * 0.85, w - e * 0.85] {
        for y in [e * 0.85, h - e * 0.85] {
            let at = vec2(x, y);
            diamond(at, Vec2::splat(e * 1.05), skin::NIGHT, skin::NIGHT);
            diamond(at, Vec2::splat(e * 0.85), skin::GOLD_PALE, skin::BRASS_DEEP);
            disc(at, e * 0.27, skin::IVORY, skin::BRASS);
        }
    }
}

/// The bars and panels around the battleground.
pub fn chrome(view: &View) {
    header(view);
    turn_strip(view);
    command_panel(view);
    log_panel(view);
    // A soft shadow cast by the bars onto the field.
    let ground = view.screen.ground;
    let u = view.screen.unit;
    let (dark, clear) = (Color::new(0.0, 0.0, 0.0, 0.45), BLANK);
    gradient_v(
        Rect::new(ground.x, ground.y, ground.w, 12.0 * u),
        dark,
        clear,
    );
    gradient_v(
        Rect::new(ground.x, ground.bottom() - 12.0 * u, ground.w, 12.0 * u),
        clear,
        dark,
    );
    window_frame(view.pictures, view.screen);
}

/// An open dialog, or the tooltip.
pub fn overlay(view: &View) {
    let Some(open) = view.dialog else {
        strike_cursor(view);
        tooltip(view);
        return;
    };
    dialog_frame(view.pictures, view.screen, open);
    for b in &open.buttons {
        button(view.pictures, b, view.screen.unit, view.pointer, true);
    }
}
