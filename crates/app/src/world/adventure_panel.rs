//! The adventure screen's side panel: calendar, treasury, heroes, towns and commands.

use super::adventure::{AdventureState, PANEL_W};
use super::style::{BRASS_DARK, CREAM, INK, INK_FAINT, LEAF, RUBRIC, WOOD_DEEP};
use super::theme::unit_badge;
use super::widgets::Ui;
use macroquad::prelude::*;
use realm_adventure::daily_movement;
use realm_core::{Hero, HeroClass, TownId};
use realm_game::GameSession;

/// Rows of the hero and town lists that fit between the details and the buttons.
const LIST_ROWS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    OpenTown(TownId),
    Save,
    Menu,
    EndTurn,
}

/// Draws the panel into `area`; selecting a hero happens here, other commands are returned.
pub fn draw(ui: &mut Ui, session: &GameSession, state: &mut AdventureState, area: Rect) -> Option<PanelAction> {
    let mut action = None;
    ui.panel(area);
    let x = area.x + ui.s(18.0);
    let inner = ui.s(PANEL_W - 36.0);
    let me = session.current_player().id;

    match state.selected.and_then(|id| session.world.hero(id)) {
        Some(hero) => hero_details(ui, session, hero, x, inner),
        None => ui.text("No hero selected.", x, ui.s(86.0), 22.0, INK_FAINT),
    }

    let town_here = state
        .selected
        .and_then(|id| session.world.hero(id))
        .and_then(|h| session.town_at(h.position))
        .filter(|t| t.owner == Some(me));
    if let Some(town) = town_here {
        if ui.button(Rect::new(x, ui.s(354.0), inner, ui.s(34.0)), "Enter Town", true) {
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let column = (inner - ui.s(8.0)) / 2.0;
    let right = x + column + ui.s(8.0);
    ui.heading("Heroes", x, ui.s(414.0), 26.0, column);
    ui.heading("Towns", right, ui.s(414.0), 26.0, column);
    let row = |ui: &Ui, cx: f32, i: usize| Rect::new(cx, ui.s(424.0 + i as f32 * 28.0), column, ui.s(25.0));

    let heroes: Vec<_> = session.world.heroes.iter().filter(|h| h.owner == me).collect();
    // With more heroes than rows, the list follows the selection.
    let selected_at = heroes.iter().position(|h| Some(h.id) == state.selected).unwrap_or(0);
    let first = selected_at.saturating_sub(LIST_ROWS - 1);
    let mut picked = None;
    for (i, hero) in heroes.iter().skip(first).take(LIST_ROWS).enumerate() {
        if ui.choice(row(ui, x, i), &session.hero_name(hero.id), state.selected == Some(hero.id)) {
            picked = Some(hero.id);
        }
    }
    if let Some(id) = picked {
        state.select(session, id);
    }
    let towns = session.towns.iter().filter(|t| t.owner == Some(me));
    for (i, town) in towns.take(LIST_ROWS).enumerate() {
        if ui.button(row(ui, right, i), &town.name, true) {
            state.camera.center_on(town.position);
            action = Some(PanelAction::OpenTown(town.id));
        }
    }

    let bottom = screen_height();
    let half = Rect::new(x, bottom - ui.s(108.0), column, ui.s(38.0));
    if ui.button(half, "Save (S)", true) {
        action = Some(PanelAction::Save);
    }
    let menu_label = if state.leaving { "Really leave?" } else { "Menu" };
    if ui.button(Rect::new(right, half.y, column, half.h), menu_label, true) {
        action = Some(PanelAction::Menu);
    }
    if ui.button(Rect::new(x, bottom - ui.s(62.0), inner, ui.s(46.0)), "End Turn (Enter)", true) {
        action = Some(PanelAction::EndTurn);
    }
    action
}

fn hero_details(ui: &Ui, session: &GameSession, hero: &Hero, x: f32, inner: f32) {
    ui.heading(&session.hero_name(hero.id), x, ui.s(86.0), 32.0, inner);
    let class = match session.content.hero(&hero.def).map(|d| d.class) {
        Some(HeroClass::Warden) => "Warden",
        Some(HeroClass::Mystic) => "Mystic",
        None => "Hero",
    };
    let rank = format!("Level {} {class}  -  {} experience", hero.level, hero.experience);
    ui.text_fit(&rank, x, ui.s(108.0), 18.0, INK_FAINT, inner);
    let a = hero.attributes;
    let attributes = format!("Might {}  Ward {}  Arcana {}  Lore {}", a.might, a.ward, a.arcana, a.lore);
    ui.text_fit(&attributes, x, ui.s(130.0), 20.0, INK, inner);
    ui.text(&format!("Focus {} / {}", hero.focus, a.lore * 10), x, ui.s(151.0), 20.0, RUBRIC);

    let full = daily_movement(hero).max(1);
    let share = (hero.movement as f32 / full as f32).clamp(0.0, 1.0);
    let bar = Rect::new(x, ui.s(160.0), inner, ui.s(18.0));
    draw_rectangle(bar.x, bar.y, bar.w, bar.h, WOOD_DEEP);
    draw_rectangle(bar.x, bar.y, bar.w * share, bar.h, LEAF);
    draw_rectangle(bar.x, bar.y, bar.w * share, bar.h * 0.35, Color::new(1.0, 1.0, 0.8, 0.18));
    draw_rectangle_lines(bar.x, bar.y, bar.w, bar.h, ui.s(2.0), BRASS_DARK);
    ui.title(&format!("Movement {} / {full}", hero.movement), bar, 17.0, CREAM);

    for (i, slot) in hero.army.slots.iter().enumerate() {
        let y = ui.s(184.0 + i as f32 * 27.0);
        ui.row(Rect::new(x, y, inner, ui.s(25.0)));
        let Some(stack) = slot else { continue };
        let unit = session.content.unit(&stack.unit);
        unit_badge(ui, unit, vec2(x + ui.s(14.0), y + ui.s(12.5)), ui.s(11.0));
        let name = unit.map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
        ui.text_fit(&name, x + ui.s(34.0), y + ui.s(18.0), 19.0, INK, inner - ui.s(90.0));
        let count = stack.count.to_string();
        ui.text(&count, x + inner - ui.width_of(&count, 20.0) - ui.s(8.0), y + ui.s(18.0), 20.0, RUBRIC);
    }
}
