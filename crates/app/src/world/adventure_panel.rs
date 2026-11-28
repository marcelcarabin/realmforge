//! The adventure screen's side panel: the chosen hero, their army, your holdings and the
//! commands.

use super::adventure::AdventureState;
use super::cards::{self, Count};
use super::gear_slot;
use super::inspect;
use super::paint;
use super::theme::player_color;
use super::widgets::{snap, Ui, BODY, HEADING, SMALL, TINY};
use crate::art::draw_fit;
use crate::style::{self, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_adventure::daily_movement;
use realm_core::{ArtifactId, Bonus, Hero, HeroDefId, Slot, TownId};
use realm_game::GameSession;

/// Rows of the hero and town lists that fit between the army and the buttons.
const LIST_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    OpenTown(TownId),
    Spellbook,
    Realm,
    /// The Whisper Ledger, once a Rumor Hall stands.
    Ledger,
    Save,
    Menu,
    EndTurn,
    /// Select the next hero who can still move (Tab), or the one before (Shift+Tab).
    NextHero { back: bool },
    /// Put the chosen hero to sleep, or wake them (Z).
    Sleep,
    /// Take back the last walk (U).
    Undo,
    /// The chosen hero's own screen: treasures, attributes and skills (H).
    HeroScreen,
}

/// A box of the panel in design units, measured from the panel's top-left corner.
fn at(ui: &Ui, area: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    snap(Rect::new(area.x + ui.s(x), area.y + ui.s(y), ui.s(w), ui.s(h)))
}

/// Draws the panel into `area`; selecting a hero happens here, other commands are returned.
pub fn draw(ui: &mut Ui, session: &GameSession, state: &mut AdventureState, area: Rect) -> Option<PanelAction> {
    let mut action = None;
    ui.panel(area);
    let me = session.current_player().id;

    match state.selected.and_then(|id| session.world.hero(id)) {
        Some(hero) => {
            hero_details(ui, session, hero, area);
            holdings(ui, session, hero, area);
            // The portrait or any treasure slot opens the hero screen.
            let portrait = ui.take_click(at(ui, area, 16.0, 18.0, 122.0, 122.0));
            if portrait || ui.take_click(at(ui, area, 16.0, 490.0, 312.0, 52.0)) {
                action = Some(PanelAction::HeroScreen);
            }
        }
        None => {
            let r = at(ui, area, 16.0, 18.0, 312.0, 96.0);
            ui.row(r);
            ui.text_centered("No hero selected.", r, SMALL, TAN);
        }
    }

    let town_here = state
        .selected
        .and_then(|id| session.world.hero(id))
        .and_then(|h| session.town_at(h.position))
        .filter(|t| t.owner == Some(me));
    if let Some(hero) = state.selected.and_then(|id| session.world.hero(id)) {
        let label = format!("Spellbook ({})", hero.spells.len());
        let wide = if town_here.is_some() { 151.0 } else { 312.0 };
        if ui.button(at(ui, area, 16.0, 606.0, wide, 30.0), &label, true) {
            action = Some(PanelAction::Spellbook);
        }
    }
    if let Some(town) = town_here {
        if ui.button(at(ui, area, 177.0, 606.0, 151.0, 30.0), "Enter Town", true) {
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let (left, right) = (16.0, 177.0);
    let heading = at(ui, area, left, 674.0, 0.0, 0.0);
    ui.heading("Heroes", heading.x, heading.y, HEADING, ui.s(150.0));
    ui.heading("Towns", heading.x + ui.s(right - left), heading.y, HEADING, ui.s(150.0));
    let row = |ui: &Ui, x: f32, i: usize| at(ui, area, x, 686.0 + i as f32 * 34.0, 151.0, 30.0);

    let heroes: Vec<_> = session.world.heroes.iter().filter(|h| h.owner == me).collect();
    // As many rows as fit above the commands.
    let rows = (((area.h / ui.scale - 128.0 - 686.0) / 34.0).floor().max(1.0) as usize).min(LIST_ROWS);
    // With more heroes than rows, the list follows the selection.
    let selected_at = heroes.iter().position(|h| Some(h.id) == state.selected).unwrap_or(0);
    let first = selected_at.saturating_sub(rows - 1);
    let mut picked = None;
    for (i, hero) in heroes.iter().skip(first).take(rows).enumerate() {
        let r = row(ui, left, i);
        let name = session.hero_name(hero.id);
        let short = name.split_whitespace().next().unwrap_or(&name);
        let face = |ui: &Ui, square: Rect| {
            paint::portrait(ui, &hero.def, square);
            style::round_ring(square, ui.s(3.0), ui.line(1.5), GOLD, style::BRASS_DARK);
        };
        if ui.entry(r, short, state.selected == Some(hero.id), face) {
            picked = Some(hero.id);
        }
        inspect::offer(ui, r, || Some(cards::hero(session, hero, me)));
        if session.is_asleep(hero.id) {
            super::hero_orders::sleeping_badge(ui, r);
        }
    }
    if let Some(id) = picked {
        state.select(session, id);
    }
    let towns = session.towns.iter().filter(|t| t.owner == Some(me));
    for (i, town) in towns.take(rows).enumerate() {
        // "Name (Faction)": the picture already shows the faction.
        let short = town.name.split(" (").next().unwrap_or(&town.name);
        let picture = |ui: &Ui, square: Rect| paint::town_icon(ui, &town.faction, square);
        inspect::offer(ui, row(ui, right, i), || Some(cards::town(session, town, me)));
        if ui.entry(row(ui, right, i), short, false, picture) {
            state.camera.center_on(town.position);
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let bottom = (area.h / ui.scale).round();
    let orders_row = |ui: &Ui, x: f32, w: f32| at(ui, area, left + x, bottom - 124.0, w, 30.0);
    if let Some(order) = super::hero_orders::buttons(ui, session, state.selected, orders_row) {
        action = Some(order);
    }
    // Four buttons share the row once the player owns a Rumor Hall.
    let owned = session.rumor_halls(me) > 0;
    let (width, slot) = if owned { (73.0, 79.0) } else { (100.0, 106.0) };
    let column = |n: usize| left + n as f32 * slot;
    if ui.button(at(ui, area, column(0), bottom - 88.0, width, 30.0), "Save", true) {
        action = Some(PanelAction::Save);
    }
    if ui.button(at(ui, area, column(1), bottom - 88.0, width, 30.0), "Realm", true) {
        action = Some(PanelAction::Realm);
    }
    let mut next = 2;
    if owned {
        if ui.button(at(ui, area, column(2), bottom - 88.0, width, 30.0), "Ledger", true) {
            action = Some(PanelAction::Ledger);
        }
        next = 3;
    }
    if ui.button(at(ui, area, column(next), bottom - 88.0, width, 30.0), "Menu", true) {
        action = Some(PanelAction::Menu);
    }
    let end = at(ui, area, left, bottom - 52.0, 312.0, 38.0);
    if ui.button(end, "End Turn  (E)", true) {
        action = Some(PanelAction::EndTurn);
    }
    style::gold_edge(end, ui.line(1.6));
    action
}

/// The hero's treasures (a row of its nine slots and a count of the backpack) and skills
/// (chips), under the army.
fn holdings(ui: &Ui, session: &GameSession, hero: &Hero, area: Rect) {
    let everywhere = Rect::new(0.0, 0.0, screen_width(), screen_height());
    let mut tip = None;
    for (i, slot) in Slot::ALL.into_iter().enumerate() {
        let r = gear_box(ui, area, i);
        let item = hero.gear.worn(slot);
        gear_slot::paint(ui, session, item, None, r);
        if let Some(item) = item {
            inspect::offer(ui, r, || Some(cards::artifact(&session.content, &item.id, item.bonus)));
        }
        if ui.hovered(r) {
            tip = Some(item.map_or_else(|| vec![format!("{}: nothing worn", slot.name())], |i| gear_slot::lines(session, hero, i)));
        }
    }
    let line = at(ui, area, 16.0, 524.0, 312.0, 18.0);
    let packed = format!("{} in the backpack  -  H: hero screen", hero.gear.pack().len());
    ui.text_centered(&packed, line, TINY, TAN);
    if let Some(lines) = tip {
        ui.tooltip(&lines, everywhere);
    }

    let (w, h) = (101.0, 24.0);
    if hero.skills.is_empty() {
        let r = at(ui, area, 16.0, 546.0, 312.0, h);
        ui.text_centered("No skills yet: each new level teaches one.", r, TINY, TAN);
    }
    for (i, skill) in hero.skills.iter().enumerate() {
        let (column, line) = ((i % 3) as f32, (i / 3) as f32);
        let r = at(ui, area, 16.0 + column * (w + 4.5), 546.0 + line * (h + 4.0), w, h);
        ui.row(r);
        let label = format!("{} {}", skill.kind.name(), super::spells::numeral(skill.rank));
        ui.text_centered(&label, r, TINY, CREAM);
        inspect::offer(ui, r, || Some(cards::skill(skill.kind, skill.rank)));
        if ui.hovered(r) {
            ui.tooltip(
                &[label.clone(), format!("{} per rank", skill.kind.effect()), format!("Rank {} of 3", skill.rank)],
                everywhere,
            );
        }
    }
}

/// The side panel's `i`th slot.
fn gear_box(ui: &Ui, area: Rect, i: usize) -> Rect {
    let side = 32.0;
    let gap = (312.0 - side * Slot::ALL.len() as f32) / (Slot::ALL.len() - 1) as f32;
    at(ui, area, 16.0 + i as f32 * (side + gap), 490.0, side, side)
}

/// A treasure's painted icon, ringed in the colour of its rarity; one without a painting is
/// a gem.
pub fn paint_artifact(ui: &Ui, id: &ArtifactId, bonus: Bonus, rarity: u8, r: Rect) {
    let Some(sprite) = ui.art.artifact(id) else {
        paint_gem(ui, bonus, rarity, r);
        return;
    };
    style::soft_ellipse(r.center(), r.w * 0.46, r.h * 0.46, style::faded(rarity_color(rarity), 0.30));
    let pad = r.w * 0.08;
    draw_fit(sprite, Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, r.h - 2.0 * pad));
    let gem = vec2(r.right() - r.w * 0.15, r.bottom() - r.h * 0.15);
    let size = (r.w * 0.09).max(ui.s(3.0));
    draw_poly(gem.x, gem.y, 4, size + ui.line(1.2), 0.0, style::OUTLINE);
    draw_poly(gem.x, gem.y, 4, size, 0.0, rarity_color(rarity));
}

fn rarity_color(rarity: u8) -> Color {
    match rarity {
        3 => GOLD,
        2 => Color::from_rgba(206, 214, 224, 255),
        _ => Color::from_rgba(176, 112, 62, 255),
    }
}

/// A gem in a gilt setting: its colour says what the treasure strengthens, the ring how rare
/// it is.
fn paint_gem(ui: &Ui, bonus: Bonus, rarity: u8, r: Rect) {
    let strongest = [
        (bonus.might * 2, Color::from_rgba(214, 64, 40, 255)),
        (bonus.ward * 2, Color::from_rgba(70, 130, 210, 255)),
        (bonus.arcana * 2, Color::from_rgba(160, 80, 214, 255)),
        (bonus.lore * 2, Color::from_rgba(40, 180, 170, 255)),
        (bonus.movement / 100, Color::from_rgba(90, 190, 70, 255)),
        (bonus.morale * 2, Color::from_rgba(236, 120, 40, 255)),
        (bonus.luck * 2, Color::from_rgba(60, 200, 110, 255)),
        ((bonus.gold / 100) as i32, Color::from_rgba(240, 196, 60, 255)),
    ]
    .into_iter()
    .max_by_key(|(weight, _)| *weight)
    .map_or(GOLD, |(_, c)| c);
    let c = r.center();
    let ring = rarity_color(rarity);
    let radius = r.w * 0.34;
    style::soft_ellipse(c, radius * 1.5, radius * 1.5, style::faded(strongest, 0.35));
    draw_poly(c.x, c.y, 6, radius + ui.s(3.0), 30.0, style::OUTLINE);
    draw_poly(c.x, c.y, 6, radius + ui.s(1.5), 30.0, ring);
    draw_poly(c.x, c.y, 6, radius - ui.s(1.0), 30.0, style::mix(strongest, style::OUTLINE, 0.35));
    draw_poly(c.x, c.y - ui.s(1.5), 6, radius * 0.62, 30.0, strongest);
    draw_poly(c.x - radius * 0.22, c.y - radius * 0.3, 3, radius * 0.22, 0.0, style::faded(CREAM, 0.7));
}

/// "+2 Might, +200 movement a day" and so on.
pub fn bonus_text(b: Bonus) -> String {
    let mut parts = Vec::new();
    for (n, what) in [(b.might, "Might"), (b.ward, "Ward"), (b.arcana, "Arcana"), (b.lore, "Lore")] {
        if n != 0 {
            parts.push(format!("{n:+} {what}"));
        }
    }
    if b.movement != 0 {
        parts.push(format!("{:+} movement a day", b.movement));
    }
    if b.gold != 0 {
        parts.push(format!("{:+} gold a day", b.gold));
    }
    if b.morale != 0 {
        parts.push(format!("{:+} morale", b.morale));
    }
    if b.luck != 0 {
        parts.push(format!("{:+} luck", b.luck));
    }
    parts.join(", ")
}

/// Morale, luck and war machines on one line beside the army's heading, explained on hover.
fn spirit(ui: &Ui, session: &GameSession, hero: &Hero, r: Rect) {
    let (morale, luck) = session.hero_spirit(hero);
    let shown = |n: i32| if n == 0 { "0".to_string() } else { format!("{n:+}") };
    let mut line = format!("Morale {}  Luck {}", shown(morale), shown(luck));
    if !hero.machines.is_empty() {
        line.push_str(&format!("  Engines {}", hero.machines.len()));
    }
    let tint = match morale.signum() {
        1 => GOOD,
        -1 => Color::from_rgba(230, 110, 90, 255),
        _ => TAN,
    };
    ui.text_right(&line, r.right(), r.y + ui.s(19.0), TINY, tint);
    if ui.hovered(r) {
        let mut lines = vec![
            format!("Morale {}: {} in 24 chance each round to act again", shown(morale), morale.max(0)),
            format!("Luck {}: {} in 24 chance a blow does double damage", shown(luck), luck),
            "One faction lifts morale; more than two lower it".to_string(),
        ];
        if morale < 0 {
            lines[0] = format!("Morale {}: {} in 24 chance each round to lose the turn", shown(morale), -morale);
        }
        for kind in &hero.machines {
            lines.push(format!("{}: {}", kind.name(), kind.effect()));
        }
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
}

/// A bar filled to `share`, labelled across its middle.
fn bar(ui: &Ui, r: Rect, share: f32, fill: Color, label: &str) {
    ui.row(r);
    let px = ui.line(3.0);
    let inner = Rect::new(r.x + px, r.y + px, ((r.w - 2.0 * px) * share.clamp(0.0, 1.0)).round(), r.h - 2.0 * px);
    if inner.w > 1.0 {
        let radius = ui.s(5.0);
        style::round_rect(inner, radius, style::mix(fill, CREAM, 0.22), style::mix(fill, style::OUTLINE, 0.35));
        let gloss = Rect::new(inner.x + px, inner.y + px * 0.5, inner.w - 2.0 * px, inner.h * 0.36);
        style::round_rect(gloss, radius, style::faded(CREAM, 0.24), style::faded(CREAM, 0.04));
    }
    ui.text_centered(label, r, TINY, CREAM);
}

/// A hero's face in a gilt frame with a little finial above.
fn framed_portrait(ui: &Ui, def: &HeroDefId, frame: Rect, owner: Color) {
    style::drop_shadow(frame, ui.s(5.0), ui.s(9.0), 0.5);
    let rim = ui.line(2.0);
    paint::portrait(ui, def, snap(Rect::new(frame.x + rim * 4.0, frame.y + rim * 4.0, frame.w - rim * 8.0, frame.h - rim * 8.0)));
    style::brass_frame(frame, rim);
    let gem = vec2(frame.center().x, frame.y + rim * 2.0);
    draw_poly(gem.x, gem.y, 4, ui.s(10.0), 0.0, style::OUTLINE);
    draw_poly(gem.x, gem.y, 4, ui.s(8.5), 0.0, GOLD);
    draw_poly(gem.x, gem.y, 4, ui.s(5.0), 0.0, owner);
}

fn hero_details(ui: &Ui, session: &GameSession, hero: &Hero, area: Rect) {
    let frame = at(ui, area, 16.0, 18.0, 122.0, 122.0);
    framed_portrait(ui, &hero.def, frame, player_color(Some(hero.owner)));

    let text = at(ui, area, 150.0, 0.0, 180.0, 0.0);
    let name = session.hero_name(hero.id);
    let (first, rest) = name.split_once(' ').unwrap_or((&name, ""));
    ui.heading(first, text.x, area.y + ui.s(54.0), HEADING, text.w);
    ui.heading(rest, text.x, area.y + ui.s(84.0), HEADING, text.w);
    let class = session.hero_class(hero.id).title;
    ui.text_fit(&format!("Level {} {class}", hero.level), text.x, area.y + ui.s(112.0), SMALL, TAN, text.w);
    // The specialty's title; hovering the portrait or the name tells the rest.
    let specialty = session.specialty_lines(&hero.def);
    match &specialty {
        Some([title, ..]) => ui.text_fit(title, text.x, area.y + ui.s(133.0), SMALL, GOLD, text.w),
        None => ui.text_fit(&format!("{} experience", hero.experience), text.x, area.y + ui.s(133.0), SMALL, TAN, text.w),
    }
    // Drawn last, over the army.
    let header_tip = ui.hovered(at(ui, area, 16.0, 18.0, 312.0, 122.0)).then(|| {
        let mut lines = vec![name.clone(), format!("{} experience, {} for the next level", hero.experience, realm_game::experience_for_level(hero.level))];
        if let Some([title, skill, perk]) = specialty {
            lines.push(format!("Specialty: {title}"));
            lines.push(skill);
            lines.push(perk);
        }
        lines
    });

    let a = hero.effective_attributes();
    let base = hero.attributes;
    for (i, (label, value, own)) in [
        ("Might", a.might, base.might),
        ("Ward", a.ward, base.ward),
        ("Arcana", a.arcana, base.arcana),
        ("Lore", a.lore, base.lore),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = at(ui, area, 16.0 + i as f32 * 79.0, 152.0, 75.0, 48.0);
        ui.row(cell);
        // Raised by treasures or skills: shown in green, with the split on hover.
        let tint = if value > own { GOOD } else { GOLD };
        ui.text_centered(&value.to_string(), Rect::new(cell.x, cell.y + ui.s(2.0), cell.w, cell.h * 0.52), BODY, tint);
        if value != own && ui.hovered(cell) {
            ui.tooltip(
                &[format!("{label} {value}"), format!("{own} own, {:+} from treasures and skills", value - own)],
                Rect::new(0.0, 0.0, screen_width(), screen_height()),
            );
        }
        ui.text_centered(label, Rect::new(cell.x, cell.y + cell.h * 0.50, cell.w, cell.h * 0.46), TINY, TAN);
    }

    let full = daily_movement(hero).max(1);
    let walk = format!("Movement {} / {full}", hero.movement);
    bar(ui, at(ui, area, 16.0, 207.0, 312.0, 22.0), hero.movement as f32 / full as f32, Color::from_rgba(66, 128, 40, 255), &walk);
    let focus_full = hero.max_focus().max(1);
    let focus = format!("Focus {} / {}", hero.focus, hero.max_focus());
    bar(ui, at(ui, area, 16.0, 233.0, 312.0, 22.0), hero.focus as f32 / focus_full as f32, Color::from_rgba(64, 88, 170, 255), &focus);

    // The portrait, the figures and the bars: the hero's card.
    inspect::offer(ui, at(ui, area, 16.0, 18.0, 312.0, 237.0), || Some(cards::hero(session, hero, session.world.current_player)));
    let title = at(ui, area, 16.0, 284.0, 312.0, 0.0);
    ui.heading("Army", title.x, title.y, HEADING, title.w);
    spirit(ui, session, hero, at(ui, area, 120.0, 262.0, 208.0, 28.0));
    // Six places in two rows of three.
    for (i, slot) in hero.army.slots.iter().enumerate().take(6) {
        let (column, line) = ((i % 3) as f32, (i / 3) as f32);
        let r = at(ui, area, 16.0 + column * 105.0, 294.0 + line * 94.0, 101.0, 90.0);
        ui.row(r);
        let Some(stack) = slot else { continue };
        let picture = Rect::new(r.x + ui.s(4.0), r.y + ui.s(3.0), r.w - ui.s(8.0), r.h - ui.s(8.0));
        paint::unit(ui, &stack.unit, picture);
        let count = stack.count.to_string();
        let w = ui.width_of(&count, SMALL) + ui.s(14.0);
        let plate = Rect::new(r.right() - w - ui.s(3.0), r.bottom() - ui.s(25.0), w, ui.s(22.0));
        style::round_rect(plate, ui.s(6.0), Color::new(0.06, 0.035, 0.025, 0.90), Color::new(0.06, 0.035, 0.025, 0.90));
        style::round_ring(plate, ui.s(6.0), ui.line(1.2), style::BRASS, style::BRASS_DARK);
        ui.text_centered(&count, plate, SMALL, CREAM);
        inspect::offer(ui, r, || session.content.unit(&stack.unit).map(|u| cards::unit(&session.content, u, Count::Exact(stack.count))));
        if ui.hovered(r) {
            let name = session.content.unit(&stack.unit).map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
            ui.tooltip(&[format!("{} x {name}", stack.count)], Rect::new(0.0, 0.0, screen_width(), screen_height()));
        }
    }
    if let Some(lines) = header_tip {
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
}
