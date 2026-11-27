//! The town screen: the view of the town, construction, recruiting and hiring.

use super::format::{building_name, cost_text, error_text, max_recruit};
use super::theme::{cost_row, resource_strip};
use super::widgets::{Ui, BODY, HEADING, SMALL};
use super::{go, town_scene, Game, State};
use crate::app::Screen;
use crate::style::{self, BAD, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Army, BuildingId, TownId, UnitId, UnitStats};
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

pub fn frame(app: &mut Game, state: &mut State, ui: &mut Ui, id: TownId) {
    let Some(session) = &mut *app.session else {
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
    town_scene::draw(ui, &session.content, town, ui.frame_rect(16.0, 68.0, town_scene::WIDTH, town_scene::HEIGHT));
    armies(ui, session, town);
    let mut command = build_list(ui, session, town);
    command = recruit_list(ui, session, town, &mut state.town.counts).or(command);

    if ui.button(ui.frame_rect(30.0, 836.0, 318.0, 44.0), "Hire Hero  (2500 gold)", true) {
        command = Some(Command::Hire);
    }
    let back = ui.button(ui.frame_rect(356.0, 836.0, 318.0, 44.0), "Back to map", true);

    match command {
        Some(command) => run(app, state, id, command),
        None if back || is_key_pressed(KeyCode::Escape) => go(app, Screen::Adventure),
        None => {}
    }
}

fn run(app: &mut Game, state: &mut State, town: TownId, command: Command) {
    let Some(session) = &mut *app.session else { return };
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
    *app.notice = match result {
        Ok(message) => message,
        Err(e) => Some(error_text(&session.content, &e)),
    };
}

fn header(ui: &Ui, session: &GameSession, town: &Town) {
    let player = session.current_player();
    resource_strip(ui, ui.frame_rect(16.0, 6.0, 1408.0, 54.0), player.id, &town.name, &player.resources);
}

fn army_boxes(ui: &Ui, content: &Content, army: Option<&Army>, title: &str, top: f32) {
    let r = ui.frame_rect(30.0, top, 644.0, 30.0);
    ui.heading(title, r.x, r.y + ui.s(24.0), HEADING, r.w);
    let mut hovered = None;
    for i in 0..6 {
        let cell = ui.frame_rect(30.0 + i as f32 * 108.0, top + 34.0, 104.0, 80.0);
        ui.row(cell);
        let slot = army.and_then(|a| a.slots.get(i)).and_then(Option::as_ref);
        let Some(stack) = slot else { continue };
        let foot = vec2(cell.center().x, cell.y + ui.s(55.0));
        ui.standing(&ui.art.unit(&stack.unit), foot, 3.0, get_time() as f32 + i as f32 * 0.19);
        let count = Rect::new(cell.x, cell.y + ui.s(55.0), cell.w, ui.s(24.0));
        ui.text_centered(&stack.count.to_string(), count, BODY, GOLD);
        if ui.hovered(cell) {
            let name = content.unit(&stack.unit).map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
            hovered = Some(format!("{} x {name}", stack.count));
        }
    }
    if let Some(text) = hovered {
        ui.tooltip(&[text], ui.frame_rect(0.0, 0.0, 1440.0, 900.0));
    }
}

fn armies(ui: &Ui, session: &GameSession, town: &Town) {
    ui.panel(ui.frame_rect(16.0, 556.0, town_scene::WIDTH, 336.0));
    army_boxes(ui, &session.content, Some(&town.garrison), "Garrison", 566.0);
    let visitor = session.world.heroes.iter().find(|h| h.position == town.position && Some(h.owner) == town.owner);
    match visitor {
        Some(hero) => {
            let title = format!("{} is visiting", session.hero_name(hero.id));
            army_boxes(ui, &session.content, Some(&hero.army), &title, 698.0);
            let hint = ui.frame_rect(30.0, 724.0, 644.0, 0.0);
            ui.text_right("Recruits join this army", hint.right(), hint.y, SMALL, TAN);
        }
        None => {
            army_boxes(ui, &session.content, None, "No visiting hero", 698.0);
            let hint = ui.frame_rect(30.0, 724.0, 644.0, 0.0);
            ui.text_right("Recruits join the garrison", hint.right(), hint.y, SMALL, TAN);
        }
    }
}

fn build_list(ui: &mut Ui, session: &GameSession, town: &Town) -> Option<Command> {
    let panel = ui.frame_rect(696.0, 68.0, 372.0, 824.0);
    ui.panel(panel);
    ui.heading("Construction", panel.x + ui.s(14.0), panel.y + ui.s(36.0), HEADING, ui.s(240.0));
    if town.built_today {
        ui.text_right("Built today", panel.right() - ui.s(14.0), panel.y + ui.s(32.0), SMALL, TAN);
    }
    let content = &session.content;
    let offered: Vec<_> = content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref().is_none_or(|f| f == &town.faction))
        .collect();
    let row_h = (770.0 / offered.len().max(1) as f32).min(50.0);
    let stock = session.current_player().resources;
    let rules = session.rules();
    let mut command = None;
    let mut hovered = None;
    for (i, building) in offered.iter().enumerate() {
        let y = 114.0 + i as f32 * row_h;
        let r = ui.frame_rect(704.0, y, 356.0, row_h - 3.0);
        ui.row(r);
        let built = town.has_building(&building.id);
        let check = can_build(town, &building.id, &stock, &rules);
        let name_w = r.w - ui.s(86.0);
        let upper = r.y + r.h * 0.43;
        let lower = r.y + r.h * 0.74;
        ui.text_fit(&building.name, r.x + ui.s(9.0), upper, SMALL, if built { GOOD } else { CREAM }, name_w);
        let missing = match &check {
            Err(BuildError::MissingRequirement(_)) => {
                let names: Vec<_> = building
                    .requires
                    .iter()
                    .filter(|b| !town.has_building(b))
                    .map(|b| building_name(content, b))
                    .collect();
                Some(format!("Needs {}", names.join(", ")))
            }
            _ => None,
        };
        if built {
            ui.text("Standing", r.x + ui.s(9.0), lower + ui.s(5.0), SMALL, TAN);
            ui.text_right("Built", r.right() - ui.s(14.0), r.center().y + ui.s(5.0), SMALL, GOOD);
        } else {
            match &missing {
                Some(text) => ui.text_fit(text, r.x + ui.s(9.0), lower + ui.s(5.0), SMALL, BAD, name_w),
                None => {
                    cost_row(ui, &building.cost, &stock, r.x + ui.s(8.0), lower);
                }
            }
            let button = Rect::new(r.right() - ui.s(70.0), r.y + ui.s(6.0), ui.s(62.0), r.h - ui.s(12.0));
            if ui.soft_button(button, "Build", check.is_ok()) {
                command = Some(Command::Build(building.id.clone()));
            }
        }
        if ui.hovered(r) {
            let mut lines = vec![building.name.clone(), format!("Cost: {}", cost_text(&building.cost))];
            lines.extend(missing);
            hovered = Some(lines);
        }
    }
    if let Some(lines) = hovered {
        ui.tooltip(&lines, ui.frame_rect(0.0, 0.0, 1440.0, 900.0));
    }
    command
}

/// A creature's numbers in two lines: how it fights, then how it lasts.
fn stats_text(unit: &UnitStats) -> [String; 2] {
    [
        format!("Atk {}  Def {}  Dmg {}-{}", unit.attack, unit.defense, unit.damage_min, unit.damage_max),
        format!("HP {}  Speed {}", unit.hit_points, unit.speed),
    ]
}

fn recruit_list(
    ui: &mut Ui,
    session: &GameSession,
    town: &Town,
    counts: &mut HashMap<UnitId, u32>,
) -> Option<Command> {
    let panel = ui.frame_rect(1076.0, 68.0, 348.0, 824.0);
    ui.panel(panel);
    ui.heading("Recruitment", panel.x + ui.s(14.0), panel.y + ui.s(36.0), HEADING, ui.s(320.0));
    if town.available.is_empty() {
        let note = ui.frame_rect(1084.0, 114.0, 332.0, 60.0);
        ui.row(note);
        ui.text_centered("No creatures are waiting.", note, SMALL, TAN);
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
    let mut hovered = None;
    for (i, (unit, waiting)) in pool.into_iter().take(7).enumerate() {
        let r = ui.frame_rect(1084.0, 112.0 + i as f32 * 111.0, 332.0, 109.0);
        ui.row(r);
        let place = |ui: &Ui, dx: f32, dy: f32| vec2(r.x + ui.s(dx), r.y + ui.s(dy));

        let portrait = Rect::new(r.x + ui.s(6.0), r.y + ui.s(5.0), ui.s(66.0), ui.s(70.0));
        draw_rectangle(portrait.x, portrait.y, portrait.w, portrait.h, Color::new(0.29, 0.20, 0.24, 1.0));
        ui.standing(&ui.art.unit(&unit.id), vec2(portrait.center().x, portrait.bottom() - ui.s(3.0)), 3.5, get_time() as f32 + i as f32 * 0.21);
        style::gold_edge(portrait, ui.art_scale(1.0));
        if ui.hovered(portrait) {
            let mut lines = vec![unit.name.clone()];
            lines.extend(unit.abilities.iter().map(|a| format!("{a:?}")));
            if unit.shots > 0 {
                lines.push(format!("{} shots", unit.shots));
            }
            hovered = Some(lines);
        }

        let left = place(ui, 78.0, 21.0);
        let waiting_text = format!("x{waiting}");
        let name_w = r.right() - left.x - ui.width_of(&waiting_text, SMALL) - ui.s(14.0);
        ui.text_fit(&unit.name, left.x, left.y, SMALL, GOLD, name_w);
        ui.text_right(&waiting_text, r.right() - ui.s(8.0), left.y, SMALL, TAN);
        for (line, dy) in stats_text(unit).iter().zip([38.0, 55.0]) {
            ui.text_fit(line, left.x, r.y + ui.s(dy), SMALL, CREAM, r.right() - left.x - ui.s(6.0));
        }

        let most = max_recruit(waiting, &unit.cost, &stock);
        let count = counts.entry(unit.id.clone()).or_insert(0);
        *count = (*count).min(waiting);
        let by = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 10 } else { 1 };
        // The price of one, or of the number chosen.
        let (label, price) = match *count {
            0 => ("Each", unit.cost),
            n => ("Total", unit.cost.scaled(i64::from(n))),
        };
        ui.text(label, left.x, r.y + ui.s(73.0), SMALL, TAN);
        cost_row(ui, &price, &stock, left.x + ui.s(44.0), r.y + ui.s(67.0));

        let cell = |ui: &Ui, dx: f32, w: f32| Rect::new(r.x + ui.s(dx), r.y + ui.s(79.0), ui.s(w), ui.s(27.0));
        if ui.button(cell(ui, 6.0, 34.0), "-", *count > 0) {
            *count = count.saturating_sub(by);
        }
        let number = cell(ui, 43.0, 44.0);
        ui.row(number);
        ui.text_centered(&count.to_string(), number, SMALL, CREAM);
        if ui.button(cell(ui, 90.0, 34.0), "+", *count < waiting) {
            *count = (*count + by).min(waiting);
        }
        if ui.button(cell(ui, 130.0, 60.0), "Max", true) {
            *count = most;
        }
        if ui.soft_button(cell(ui, 196.0, 130.0), "Recruit", *count > 0 && *count <= most) && *count > 0 {
            command = Some(Command::Recruit(unit.id.clone(), *count));
        }
    }
    if let Some(lines) = hovered {
        ui.tooltip(&lines, ui.frame_rect(0.0, 0.0, 1440.0, 900.0));
    }
    command
}
