//! The adventure screen's side panel: the chosen hero, their army, your holdings and the
//! commands.

use super::adventure::AdventureState;
use super::widgets::{snap, Ui, BODY, HEADING, SMALL};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_adventure::daily_movement;
use realm_core::{Hero, HeroClass, TownId};
use realm_game::GameSession;

/// Rows of the hero and town lists that fit between the army and the buttons.
const LIST_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    OpenTown(TownId),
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
            let r = at(ui, area, 14.0, 14.0, 316.0, 96.0);
            ui.row(r);
            ui.text_centered("No hero selected.", r, SMALL, TAN);
        }
    }

    let town_here = state
        .selected
        .and_then(|id| session.world.hero(id))
        .and_then(|h| session.town_at(h.position))
        .filter(|t| t.owner == Some(me));
    if let Some(town) = town_here {
        if ui.button(at(ui, area, 14.0, 484.0, 316.0, 36.0), "Enter Town", true) {
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let (left, right) = (14.0, 176.0);
    let heading = at(ui, area, left, 550.0, 0.0, 0.0);
    ui.heading("Heroes", heading.x, heading.y, HEADING, ui.s(150.0));
    ui.heading("Towns", heading.x + ui.s(right - left), heading.y, HEADING, ui.s(150.0));
    let row = |ui: &Ui, x: f32, i: usize| at(ui, area, x, 560.0 + i as f32 * 40.0, 154.0, 37.0);

    let heroes: Vec<_> = session.world.heroes.iter().filter(|h| h.owner == me).collect();
    // With more heroes than rows, the list follows the selection.
    let selected_at = heroes.iter().position(|h| Some(h.id) == state.selected).unwrap_or(0);
    let first = selected_at.saturating_sub(LIST_ROWS - 1);
    let mut picked = None;
    for (i, hero) in heroes.iter().skip(first).take(LIST_ROWS).enumerate() {
        let r = row(ui, left, i);
        let sprite = ui.art.hero(&hero.def);
        let name = session.hero_name(hero.id);
        let short = name.split_whitespace().next().unwrap_or(&name);
        if ui.entry(r, &sprite, short, state.selected == Some(hero.id)) {
            picked = Some(hero.id);
        }
    }
    if let Some(id) = picked {
        state.select(session, id);
    }
    let towns = session.towns.iter().filter(|t| t.owner == Some(me));
    for (i, town) in towns.take(LIST_ROWS).enumerate() {
        let sprite = ui.art.town(&town.faction);
        // "Name (Faction)": the picture already shows the faction.
        let short = town.name.split(" (").next().unwrap_or(&town.name);
        if ui.entry(row(ui, right, i), &sprite, short, false) {
            state.camera.center_on(town.position);
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let bottom = (area.h / ui.scale).round();
    if ui.button(at(ui, area, left, bottom - 106.0, 154.0, 38.0), "Save (S)", true) {
        action = Some(PanelAction::Save);
    }
    let menu_label = if state.leaving { "Really leave?" } else { "Menu" };
    if ui.button(at(ui, area, right, bottom - 106.0, 154.0, 38.0), menu_label, true) {
        action = Some(PanelAction::Menu);
    }
    let end = at(ui, area, left, bottom - 62.0, 316.0, 48.0);
    if ui.button(end, "End Turn  (Enter)", true) {
        action = Some(PanelAction::EndTurn);
    }
    style::gold_edge(end, ui.art_scale(2.0));
    action
}

/// A bar filled to `share`, labelled across its middle.
fn bar(ui: &Ui, r: Rect, share: f32, fill: Color, label: &str) {
    ui.row(r);
    let px = ui.art_scale(2.0);
    let inner = Rect::new(r.x + px, r.y + px, ((r.w - 2.0 * px) * share.clamp(0.0, 1.0)).round(), r.h - 2.0 * px);
    draw_rectangle(inner.x, inner.y, inner.w, inner.h, fill);
    draw_rectangle(inner.x, inner.y, inner.w, px * 2.0, Color::new(1.0, 1.0, 0.85, 0.22));
    draw_rectangle(inner.x, inner.bottom() - px * 2.0, inner.w, px * 2.0, Color::new(0.0, 0.0, 0.0, 0.22));
    ui.text_centered(label, r, SMALL, CREAM);
}

fn hero_details(ui: &Ui, session: &GameSession, hero: &Hero, area: Rect) {
    // The portrait.
    let frame = at(ui, area, 14.0, 14.0, 96.0, 96.0);
    draw_rectangle(frame.x, frame.y, frame.w, frame.h, Color::new(0.20, 0.13, 0.20, 1.0));
    draw_rectangle(frame.x, frame.y + frame.h * 0.70, frame.w, frame.h * 0.30, Color::new(0.30, 0.19, 0.16, 1.0));
    ui.standing(&ui.art.hero(&hero.def), vec2(frame.center().x, frame.bottom() - ui.s(8.0)), 5.0, get_time() as f32);
    style::brass_frame(frame, ui.art_scale(2.0));

    let text = at(ui, area, 120.0, 0.0, 212.0, 0.0);
    let name = session.hero_name(hero.id);
    let (first, rest) = name.split_once(' ').unwrap_or((&name, ""));
    ui.heading(first, text.x, area.y + ui.s(42.0), HEADING, text.w);
    ui.heading(rest, text.x, area.y + ui.s(70.0), HEADING, text.w);
    let class = match session.content.hero(&hero.def).map(|d| d.class) {
        Some(HeroClass::Warden) => "Warden",
        Some(HeroClass::Mystic) => "Mystic",
        None => "Hero",
    };
    ui.text_fit(&format!("Level {} {class}", hero.level), text.x, area.y + ui.s(91.0), SMALL, TAN, text.w);
    ui.text_fit(&format!("{} experience", hero.experience), text.x, area.y + ui.s(109.0), SMALL, TAN, text.w);

    let a = hero.attributes;
    for (i, (label, value)) in
        [("Might", a.might), ("Ward", a.ward), ("Arcana", a.arcana), ("Lore", a.lore)].into_iter().enumerate()
    {
        let cell = at(ui, area, 14.0 + i as f32 * 80.0, 120.0, 76.0, 50.0);
        ui.row(cell);
        ui.text_centered(&value.to_string(), Rect::new(cell.x, cell.y + ui.s(1.0), cell.w, cell.h * 0.55), BODY, GOLD);
        ui.text_centered(label, Rect::new(cell.x, cell.y + cell.h * 0.50, cell.w, cell.h * 0.46), SMALL, TAN);
    }

    let full = daily_movement(hero).max(1);
    let walk = format!("Movement {} / {full}", hero.movement);
    bar(ui, at(ui, area, 14.0, 176.0, 316.0, 24.0), hero.movement as f32 / full as f32, Color::from_rgba(64, 122, 38, 255), &walk);
    let focus_full = (a.lore * 10).max(1);
    let focus = format!("Focus {} / {}", hero.focus, a.lore * 10);
    bar(ui, at(ui, area, 14.0, 204.0, 316.0, 24.0), hero.focus as f32 / focus_full as f32, Color::from_rgba(66, 82, 160, 255), &focus);

    let title = at(ui, area, 14.0, 258.0, 316.0, 0.0);
    ui.heading("Army", title.x, title.y, HEADING, title.w);
    for (i, slot) in hero.army.slots.iter().enumerate() {
        let r = at(ui, area, 14.0, 268.0 + i as f32 * 35.0, 316.0, 33.0);
        ui.row(r);
        let Some(stack) = slot else { continue };
        let sprite = ui.art.unit(&stack.unit);
        ui.icon(&sprite, vec2(r.x + ui.s(22.0), r.center().y), 2.0, get_time() as f32 + i as f32 * 0.17);
        let unit = session.content.unit(&stack.unit);
        let name = unit.map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
        ui.text_fit(&name, r.x + ui.s(46.0), r.y + ui.s(22.0), SMALL, CREAM, r.w - ui.s(110.0));
        ui.text_right(&stack.count.to_string(), r.right() - ui.s(12.0), r.y + ui.s(23.0), BODY, GOLD);
    }
}
