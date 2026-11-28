//! The adventure screen's side panel: the chosen hero, their army, your holdings and the
//! commands.

use super::adventure::AdventureState;
use super::paint;
use super::theme::player_color;
use super::widgets::{snap, Ui, BODY, HEADING, SMALL, TINY};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_adventure::daily_movement;
use realm_core::{Hero, HeroClass, HeroDefId, TownId};
use realm_game::GameSession;

/// Rows of the hero and town lists that fit between the army and the buttons.
const LIST_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    OpenTown(TownId),
    Spellbook,
    Realm,
    Save,
    Menu,
    EndTurn,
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
        Some(hero) => hero_details(ui, session, hero, area),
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
        if ui.button(at(ui, area, 16.0, 488.0, wide, 38.0), &label, true) {
            action = Some(PanelAction::Spellbook);
        }
    }
    if let Some(town) = town_here {
        if ui.button(at(ui, area, 177.0, 488.0, 151.0, 38.0), "Enter Town", true) {
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let (left, right) = (16.0, 177.0);
    let heading = at(ui, area, left, 556.0, 0.0, 0.0);
    ui.heading("Heroes", heading.x, heading.y, HEADING, ui.s(150.0));
    ui.heading("Towns", heading.x + ui.s(right - left), heading.y, HEADING, ui.s(150.0));
    let row = |ui: &Ui, x: f32, i: usize| at(ui, area, x, 568.0 + i as f32 * 42.0, 151.0, 38.0);

    let heroes: Vec<_> = session.world.heroes.iter().filter(|h| h.owner == me).collect();
    // As many rows as fit above the commands.
    let rows = (((area.h / ui.scale - 112.0 - 568.0) / 42.0).floor().max(1.0) as usize).min(LIST_ROWS);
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
    }
    if let Some(id) = picked {
        state.select(session, id);
    }
    let towns = session.towns.iter().filter(|t| t.owner == Some(me));
    for (i, town) in towns.take(rows).enumerate() {
        // "Name (Faction)": the picture already shows the faction.
        let short = town.name.split(" (").next().unwrap_or(&town.name);
        let picture = |ui: &Ui, square: Rect| paint::town_icon(ui, &town.faction, square);
        if ui.entry(row(ui, right, i), short, false, picture) {
            state.camera.center_on(town.position);
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let bottom = (area.h / ui.scale).round();
    if ui.button(at(ui, area, left, bottom - 108.0, 100.0, 38.0), "Save", true) {
        action = Some(PanelAction::Save);
    }
    if ui.button(at(ui, area, left + 106.0, bottom - 108.0, 100.0, 38.0), "Realm", true) {
        action = Some(PanelAction::Realm);
    }
    let menu_label = if state.leaving { "Leave?" } else { "Menu" };
    if ui.button(at(ui, area, left + 212.0, bottom - 108.0, 100.0, 38.0), menu_label, true) {
        action = Some(PanelAction::Menu);
    }
    let end = at(ui, area, left, bottom - 63.0, 312.0, 48.0);
    if ui.button(end, "End Turn  (E)", true) {
        action = Some(PanelAction::EndTurn);
    }
    style::gold_edge(end, ui.line(1.6));
    action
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
    let class = match session.content.hero(&hero.def).map(|d| d.class) {
        Some(HeroClass::Warden) => "Warden",
        Some(HeroClass::Mystic) => "Mystic",
        None => "Hero",
    };
    ui.text_fit(&format!("Level {} {class}", hero.level), text.x, area.y + ui.s(112.0), SMALL, TAN, text.w);
    ui.text_fit(&format!("{} experience", hero.experience), text.x, area.y + ui.s(133.0), SMALL, TAN, text.w);

    let a = hero.attributes;
    for (i, (label, value)) in
        [("Might", a.might), ("Ward", a.ward), ("Arcana", a.arcana), ("Lore", a.lore)].into_iter().enumerate()
    {
        let cell = at(ui, area, 16.0 + i as f32 * 79.0, 152.0, 75.0, 48.0);
        ui.row(cell);
        ui.text_centered(&value.to_string(), Rect::new(cell.x, cell.y + ui.s(2.0), cell.w, cell.h * 0.52), BODY, GOLD);
        ui.text_centered(label, Rect::new(cell.x, cell.y + cell.h * 0.50, cell.w, cell.h * 0.46), TINY, TAN);
    }

    let full = daily_movement(hero).max(1);
    let walk = format!("Movement {} / {full}", hero.movement);
    bar(ui, at(ui, area, 16.0, 207.0, 312.0, 22.0), hero.movement as f32 / full as f32, Color::from_rgba(66, 128, 40, 255), &walk);
    let focus_full = (a.lore * 10).max(1);
    let focus = format!("Focus {} / {}", hero.focus, a.lore * 10);
    bar(ui, at(ui, area, 16.0, 233.0, 312.0, 22.0), hero.focus as f32 / focus_full as f32, Color::from_rgba(64, 88, 170, 255), &focus);

    let title = at(ui, area, 16.0, 284.0, 312.0, 0.0);
    ui.heading("Army", title.x, title.y, HEADING, title.w);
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
        if ui.hovered(r) {
            let name = session.content.unit(&stack.unit).map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
            ui.tooltip(&[format!("{} x {name}", stack.count)], Rect::new(0.0, 0.0, screen_width(), screen_height()));
        }
    }
}
