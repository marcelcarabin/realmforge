//! The town screen: the view of the town, construction, recruiting and hiring.

use super::format::{building_name, cost_text, error_text, max_recruit};
use super::theme::unit_badge;
use super::widgets::{Ui, ACCENT, BAD, FAINT, GOOD, INK, PANEL_LIGHT};
use super::{go, town_scene, State};
use crate::app::{App, Screen};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Army, BuildingId, ResourceKind, TownId, UnitId, UnitStats};
use realm_game::GameSession;
use realm_town::{can_build, BuildError, Town};
use std::collections::HashMap;

#[derive(Default)]
pub struct TownState {
    /// Chosen recruit numbers for the town on show.
    counts: HashMap<UnitId, u32>,
    shown: Option<TownId>,
}

enum Command {
    Build(BuildingId),
    Recruit(UnitId, u32),
    Hire,
}

pub fn frame(app: &mut App, state: &mut State, ui: &mut Ui, id: TownId) {
    let Some(session) = &mut app.session else {
        go(app, Screen::MainMenu);
        return;
    };
    let me = session.world.current_player;
    let Some(town) = session.town(id).filter(|t| t.owner == Some(me)) else {
        go(app, Screen::Adventure);
        return;
    };
    if state.town.shown != Some(id) {
        state.town = TownState { counts: HashMap::new(), shown: Some(id) };
    }

    header(ui, session, town);
    town_scene::draw(ui, &session.content, town, ui.frame_rect(16.0, 70.0, 520.0, 340.0));
    armies(ui, session, town);
    let mut command = build_list(ui, session, town);
    command = recruit_list(ui, session, town, &mut state.town.counts).or(command);

    if ui.button(ui.frame_rect(16.0, 770.0, 520.0, 44.0), "Hire Hero (2500 gold)", true) {
        command = Some(Command::Hire);
    }
    let back = ui.button(ui.frame_rect(16.0, 830.0, 520.0, 48.0), "Back to map", true);

    match command {
        Some(command) => run(app, state, id, command),
        None if back || is_key_pressed(KeyCode::Escape) => go(app, Screen::Adventure),
        None => {}
    }
}

fn run(app: &mut App, state: &mut State, town: TownId, command: Command) {
    let Some(session) = &mut app.session else { return };
    let result = match command {
        Command::Build(building) => session.build(town, &building).map(|()| None),
        Command::Recruit(unit, count) => session.recruit(town, &unit, count).map(|()| {
            state.town.counts.remove(&unit);
            None
        }),
        Command::Hire => session.hire_hero(town).map(|hero| {
            state.adventure.select(session, hero);
            Some(format!("{} joins your cause.", session.hero_name(hero)))
        }),
    };
    app.notice = match result {
        Ok(message) => message,
        Err(e) => Some(error_text(&session.content, &e)),
    };
}

fn header(ui: &Ui, session: &GameSession, town: &Town) {
    let r = ui.frame_rect(16.0, 8.0, 1408.0, 46.0);
    ui.panel(r);
    ui.text_fit(&town.name, r.x + ui.s(14.0), r.y + ui.s(32.0), 32.0, ACCENT, ui.s(500.0));
    let stock = session.current_player().resources;
    let treasury: Vec<String> = ResourceKind::ALL
        .into_iter()
        .map(|k| format!("{} {}", super::format::resource_name(k), stock.get(k)))
        .collect();
    ui.text_fit(&treasury.join("    "), r.x + ui.s(536.0), r.y + ui.s(30.0), 21.0, INK, ui.s(860.0));
}

fn army_boxes(ui: &Ui, content: &Content, army: Option<&Army>, title: &str, top: f32) {
    let r = ui.frame_rect(16.0, top, 520.0, 24.0);
    ui.text_fit(title, r.x, r.y + ui.s(18.0), 22.0, ACCENT, r.w);
    let Some(army) = army else { return };
    for (i, slot) in army.slots.iter().enumerate() {
        let cell = ui.frame_rect(16.0 + (i % 3) as f32 * 175.0, top + 30.0 + (i / 3) as f32 * 58.0, 170.0, 52.0);
        draw_rectangle(cell.x, cell.y, cell.w, cell.h, PANEL_LIGHT);
        let Some(stack) = slot else { continue };
        let unit = content.unit(&stack.unit);
        unit_badge(ui, unit, vec2(cell.x + ui.s(25.0), cell.y + cell.h / 2.0), ui.s(19.0));
        let name = unit.map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
        ui.text_fit(&name, cell.x + ui.s(50.0), cell.y + ui.s(22.0), 17.0, INK, cell.w - ui.s(54.0));
        ui.text(&stack.count.to_string(), cell.x + ui.s(50.0), cell.y + ui.s(43.0), 22.0, ACCENT);
    }
}

fn armies(ui: &Ui, session: &GameSession, town: &Town) {
    army_boxes(ui, &session.content, Some(&town.garrison), "Garrison", 424.0);
    let visitor = session.world.heroes.iter().find(|h| h.position == town.position && Some(h.owner) == town.owner);
    match visitor {
        Some(hero) => {
            let title = format!("Visiting: {} (recruits join this army)", session.hero_name(hero.id));
            army_boxes(ui, &session.content, Some(&hero.army), &title, 590.0);
        }
        None => army_boxes(ui, &session.content, None, "No visiting hero: recruits join the garrison.", 590.0),
    }
}

fn build_list(ui: &mut Ui, session: &GameSession, town: &Town) -> Option<Command> {
    let panel = ui.frame_rect(552.0, 64.0, 440.0, 826.0);
    ui.panel(panel);
    ui.text("Construction", panel.x + ui.s(12.0), panel.y + ui.s(26.0), 26.0, ACCENT);
    if town.built_today {
        ui.text("Built today", panel.x + ui.s(320.0), panel.y + ui.s(24.0), 19.0, FAINT);
    }
    let content = &session.content;
    let offered: Vec<_> = content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref().is_none_or(|f| f == &town.faction))
        .collect();
    let row_h = (788.0 / offered.len().max(1) as f32).min(50.0);
    let stock = session.current_player().resources;
    let rules = session.rules();
    let mut command = None;
    for (i, building) in offered.iter().enumerate() {
        let y = 100.0 + i as f32 * row_h;
        let r = ui.frame_rect(560.0, y, 424.0, row_h - 3.0);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL_LIGHT);
        let built = town.has_building(&building.id);
        let check = can_build(town, &building.id, &stock, &rules);
        let (status, color) = match &check {
            _ if built => ("Built".to_string(), GOOD),
            Ok(()) => ("Ready".to_string(), INK),
            Err(BuildError::MissingRequirement(_)) => {
                let missing: Vec<_> = building
                    .requires
                    .iter()
                    .filter(|b| !town.has_building(b))
                    .map(|b| building_name(content, b))
                    .collect();
                (format!("Needs {}", missing.join(", ")), BAD)
            }
            Err(BuildError::CannotAfford) => ("Too costly".to_string(), BAD),
            Err(_) => ("Tomorrow".to_string(), FAINT),
        };
        let text_w = ui.s(336.0);
        ui.text_fit(&building.name, r.x + ui.s(8.0), r.y + ui.s(18.0), 21.0, if built { GOOD } else { INK }, ui.s(180.0));
        ui.text_fit(&status, r.x + ui.s(196.0), r.y + ui.s(18.0), 17.0, color, ui.s(148.0));
        ui.text_fit(&cost_text(&building.cost), r.x + ui.s(8.0), r.y + r.h - ui.s(7.0), 16.0, FAINT, text_w);
        if !built {
            let button = Rect::new(r.x + r.w - ui.s(72.0), r.y + ui.s(6.0), ui.s(66.0), r.h - ui.s(12.0));
            if ui.soft_button(button, "Build", check.is_ok()) {
                command = Some(Command::Build(building.id.clone()));
            }
        }
    }
    command
}

fn stats_text(unit: &UnitStats) -> String {
    format!(
        "Attack {}  Defense {}  Damage {}-{}  Health {}  Speed {}",
        unit.attack, unit.defense, unit.damage_min, unit.damage_max, unit.hit_points, unit.speed
    )
}

fn recruit_list(
    ui: &mut Ui,
    session: &GameSession,
    town: &Town,
    counts: &mut HashMap<UnitId, u32>,
) -> Option<Command> {
    let panel = ui.frame_rect(1008.0, 64.0, 416.0, 826.0);
    ui.panel(panel);
    ui.text("Recruitment", panel.x + ui.s(12.0), panel.y + ui.s(26.0), 26.0, ACCENT);
    if town.available.is_empty() {
        ui.text("No creatures are waiting.", panel.x + ui.s(12.0), panel.y + ui.s(66.0), 21.0, FAINT);
    }
    // The pool drops emptied entries and appends new ones, so order it by strength.
    let mut pool: Vec<(&UnitStats, u32)> = town
        .available
        .iter()
        .filter_map(|(id, n)| Some((session.content.unit(id)?, *n)))
        .collect();
    pool.sort_by_key(|(u, _)| u.tier);
    let stock = session.current_player().resources;
    let mut command = None;
    for (i, (unit, waiting)) in pool.into_iter().take(7).enumerate() {
        let r = ui.frame_rect(1016.0, 100.0 + i as f32 * 112.0, 400.0, 107.0);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL_LIGHT);
        let x = r.x + ui.s(8.0);
        let wide = r.w - ui.s(16.0);
        unit_badge(ui, Some(unit), vec2(x + ui.s(12.0), r.y + ui.s(15.0)), ui.s(12.0));
        ui.text_fit(&unit.name, x + ui.s(30.0), r.y + ui.s(21.0), 22.0, INK, ui.s(240.0));
        ui.text(&format!("{waiting} waiting"), r.x + r.w - ui.s(100.0), r.y + ui.s(21.0), 19.0, ACCENT);
        ui.text_fit(&stats_text(unit), x, r.y + ui.s(40.0), 16.0, INK, wide);
        let mut traits: Vec<String> = unit.abilities.iter().map(|a| format!("{a:?}")).collect();
        if unit.shots > 0 {
            traits.push(format!("{} shots", unit.shots));
        }
        let detail = if traits.is_empty() {
            format!("Each: {}", cost_text(&unit.cost))
        } else {
            format!("Each: {}  |  {}", cost_text(&unit.cost), traits.join(", "))
        };
        ui.text_fit(&detail, x, r.y + ui.s(58.0), 16.0, FAINT, wide);

        let most = max_recruit(waiting, &unit.cost, &stock);
        let count = counts.entry(unit.id.clone()).or_insert(0);
        *count = (*count).min(waiting);
        let by = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 10 } else { 1 };
        let cell = |ui: &Ui, dx: f32, w: f32| Rect::new(x + ui.s(dx), r.y + ui.s(68.0), ui.s(w), ui.s(32.0));
        if ui.button(cell(ui, 0.0, 36.0), "-", *count > 0) {
            *count = count.saturating_sub(by);
        }
        ui.text_centered(&count.to_string(), cell(ui, 40.0, 56.0), 24.0, INK);
        if ui.button(cell(ui, 100.0, 36.0), "+", *count < waiting) {
            *count = (*count + by).min(waiting);
        }
        if ui.button(cell(ui, 144.0, 60.0), "Max", true) {
            *count = most;
        }
        let total = unit.cost.scaled(i64::from(*count));
        if ui.soft_button(cell(ui, 214.0, 100.0), "Recruit", *count > 0 && *count <= most) && *count > 0 {
            command = Some(Command::Recruit(unit.id.clone(), *count));
        }
        if *count > 0 {
            let color = if stock.covers(&total) { FAINT } else { BAD };
            ui.text_wrapped(&cost_text(&total), vec2(x + ui.s(320.0), r.y + ui.s(78.0)), 14.0, color, ui.s(66.0), 3);
        }
    }
    command
}
