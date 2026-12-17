//! Title, new game, load, hot-seat handover and victory screens.

use super::scenario_screen::{self, Intro, IntroAction};
use super::form::{NewGameForm, Seat, MAX_SEATS, MIN_SEATS, SEAT_NAMES};
use super::theme::{banner_pole, player_color};
use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use super::{backdrop, begin, flow, go, load_content, paint, saves, Game, State};
use crate::app::{save_dir, Screen};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_content::{load_scenarios, Content, ScenarioDef};
use realm_core::{Controller, HeroDefId, PlayerId, ResourceKind};
use realm_adventure::Water;
use realm_game::{Difficulty, GameSession, Goal, MapSize};
use std::path::{Path, PathBuf};

const SAVES_SHOWN: usize = 10;
/// Title lettering, in design units.
const LOGO: f32 = 150.0;
const LOGO_SMALL: f32 = 84.0;
/// The game's name on the title screen.
const LOGO_TITLE: f32 = 112.0;

#[derive(Default)]
pub struct MenuState {
    form: NewGameForm,
    seed_focused: bool,
    /// For the faction picker.
    content: Option<Content>,
    /// `Some` while the load list is open.
    saves: Option<Vec<PathBuf>>,
    first_save: usize,
    /// The settings are open over the title screen.
    pub settings: bool,
    /// The New Game screen offers the scenarios rather than a random map.
    scenario_tab: bool,
    scenarios: Vec<ScenarioDef>,
    /// A scenario's story is being told.
    intro: Option<Intro>,
}

impl MenuState {
    /// Turns the New Game screen to its scenarios, or to the story of the one with the id
    /// `intro` (the first when no id matches).
    pub fn open_scenarios(&mut self, intro: Option<&str>) {
        self.scenario_tab = true;
        let (Some(id), Ok(content)) = (intro, Content::load_embedded()) else { return };
        let Ok(all) = load_scenarios(&content) else { return };
        if let Some(def) = all.iter().find(|d| d.id == id).or_else(|| all.first()) {
            self.intro = Intro::new(content, def, self.form.difficulty).ok();
        }
    }
}

/// The game's name across the sky, over a soft pool of shade.
fn title(ui: &Ui, line: &str) {
    let centre = ui.frame_rect(720.0, 214.0, 0.0, 0.0).point();
    style::soft_ellipse(centre, ui.s(560.0), ui.s(180.0), Color::new(0.05, 0.02, 0.04, 0.46));
    ui.logo("Realmforge", ui.frame_rect(120.0, 100.0, 1200.0, 180.0), LOGO_TITLE);
    // A brass rule with a gem at its middle.
    let rule = ui.frame_rect(470.0, 288.0, 500.0, 3.0);
    let (clear, bright) = (style::faded(style::GOLD, 0.0), style::GOLD);
    style::gradient_across(Rect::new(rule.x, rule.y, rule.w / 2.0, rule.h), clear, bright);
    style::gradient_across(Rect::new(rule.x + rule.w / 2.0, rule.y, rule.w / 2.0, rule.h), bright, clear);
    let gem = vec2(rule.center().x, rule.center().y);
    draw_poly(gem.x, gem.y, 4, ui.s(11.0), 0.0, style::OUTLINE);
    draw_poly(gem.x, gem.y, 4, ui.s(9.0), 0.0, GOLD);
    draw_poly(gem.x, gem.y, 4, ui.s(5.0), 0.0, style::WAX);
    ui.title_centered(line, ui.frame_rect(320.0, 306.0, 800.0, 40.0), HEADING, CREAM);
}

fn heading(ui: &Ui, text: &str, y: f32, size: f32) {
    let r = ui.frame_rect(0.0, y, 1440.0, size);
    ui.logo(text, r, size);
}

pub fn main_menu(app: &mut Game, state: &mut State, ui: &mut Ui) {
    backdrop::draw(ui, 0.08);
    let side = ui.s(34.0);
    ui.sound_button(Rect::new(screen_width() - side - ui.s(20.0), ui.s(20.0), side, side));
    if state.menu.saves.is_some() {
        heading(ui, "Realmforge", 110.0, LOGO_SMALL);
        load_list(app, state, ui);
        return;
    }
    if state.menu.settings {
        heading(ui, "Realmforge", 20.0, LOGO_SMALL);
        if super::settings_screen::panel(ui, app.settings) {
            state.menu.settings = false;
        }
        return;
    }
    title(ui, "Raise your banner. Take the realm.");
    // Continue picks up the newest save, manual or automatic, and is there only when one is.
    let latest = saves::latest_save(&save_dir());
    let quit_row = usize::from(!cfg!(target_arch = "wasm32"));
    let rows = 3 + quit_row + usize::from(latest.is_some());
    ui.panel(ui.frame_rect(615.0, 430.0, 210.0, 38.0 + rows as f32 * 42.0));
    let mut row = 0.0;
    let mut next = |ui: &Ui| {
        let r = ui.frame_rect(635.0, 452.0 + row * 42.0, 170.0, 32.0);
        row += 1.0;
        r
    };
    if let Some(path) = latest {
        let r = next(ui);
        if ui.button(r, "Continue", true) {
            load_save(app, state, &path);
        }
        style::gold_edge(r, ui.line(1.4));
        if ui.hovered(r) {
            ui.tooltip(&[saves::label(&path)], Rect::new(0.0, 0.0, screen_width(), screen_height()));
        }
    }
    if ui.button(next(ui), "New Game", true) {
        state.menu.seed_focused = false;
        state.menu.intro = None;
        go(app, Screen::NewGame);
    }
    if ui.button(next(ui), "Load Game", true) {
        state.menu.saves = Some(saves::list_saves(&save_dir()));
        state.menu.first_save = 0;
    }
    if ui.button(next(ui), "Settings", true) {
        state.menu.settings = true;
    }
    // A browser tab is closed, not quit.
    if !cfg!(target_arch = "wasm32") && ui.button(next(ui), "Quit", true) {
        *app.quit = true;
    }
}

fn load_save(app: &mut Game, state: &mut State, path: &Path) {
    let Some(content) = load_content(app) else { return };
    let loaded = crate::vfs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|json| GameSession::load_json(content, &json).map_err(|e| e.to_string()));
    match loaded {
        // A readable file with no players is not a game.
        Ok(session) if !session.world.players.is_empty() => {
            state.menu.saves = None;
            begin(app, state, session, true);
        }
        Ok(_) => *app.notice = Some("That save holds no game.".into()),
        Err(e) => *app.notice = Some(format!("Could not load the save: {e}")),
    }
}

fn load_list(app: &mut Game, state: &mut State, ui: &mut Ui) {
    let list = state.menu.saves.clone().unwrap_or_default();
    ui.panel(ui.frame_rect(470.0, 288.0, 500.0, 596.0));
    let title = ui.frame_rect(470.0, 304.0, 500.0, 40.0);
    ui.display("Saved games", title, HEADING, GOLD);
    if list.is_empty() {
        ui.text_centered("No saves yet.", ui.frame_rect(470.0, 400.0, 500.0, 30.0), BODY, TAN);
    }
    let wheel = mouse_wheel().1;
    let last_first = list.len().saturating_sub(SAVES_SHOWN);
    if wheel < 0.0 {
        state.menu.first_save += 1;
    } else if wheel > 0.0 {
        state.menu.first_save = state.menu.first_save.saturating_sub(1);
    }
    state.menu.first_save = state.menu.first_save.min(last_first);
    let mut chosen = None;
    for (row, path) in list.iter().skip(state.menu.first_save).take(SAVES_SHOWN).enumerate() {
        let name = saves::label(path);
        if ui.button(ui.frame_rect(500.0, 352.0 + row as f32 * 42.0, 440.0, 36.0), &name, true) {
            chosen = Some(path.clone());
        }
    }
    if list.len() > SAVES_SHOWN {
        ui.text_centered("Scroll for more", ui.frame_rect(470.0, 776.0, 500.0, 20.0), SMALL, TAN);
    }
    if ui.button(ui.frame_rect(620.0, 808.0, 200.0, 40.0), "Back", true) || is_key_pressed(KeyCode::Escape) {
        state.menu.saves = None;
    }
    if let Some(path) = chosen {
        load_save(app, state, &path);
    }
}

fn clock_seed() -> u64 {
    (crate::vfs::unix_now().fract() * 1e9) as u64 % 1_000_000_000
}

/// One seat's row: its colour, who plays it and which people they lead.
fn seat_row(ui: &mut Ui, content: Option<&Content>, seat: &mut Seat, i: usize) {
    let y = 232.0 + i as f32 * 84.0;
    ui.row(ui.frame_rect(180.0, y - 8.0, 1080.0, 78.0));
    let pole = ui.frame_rect(204.0, y + 56.0, 0.0, 0.0);
    let colour = player_color(Some(PlayerId(i as u8)));
    banner_pole(pole.point(), ui.s(54.0), colour, get_time() as f32, i as f32 * 0.3);
    let name = ui.frame_rect(252.0, y + 28.0, 0.0, 0.0);
    ui.heading(SEAT_NAMES[i % MAX_SEATS], name.x, name.y, BODY + 2.0, ui.s(112.0));
    for (controller, text, x, w) in
        [(Controller::Human, "Human", 370.0, 116.0), (Controller::Computer, "Computer", 492.0, 148.0)]
    {
        let r = ui.frame_rect(x, y, w, 40.0);
        if ui.choice(r, text, seat.controller == controller) {
            seat.controller = controller;
        }
    }
    let Some(content) = content.filter(|c| !c.factions.is_empty()) else { return };
    let n = content.factions.len();
    // The last place in the cycle is "Random".
    let places = n + 1;
    let at = seat.faction.min(n);
    if ui.button(ui.frame_rect(656.0, y, 40.0, 40.0), "<", true) {
        seat.faction = (at + places - 1) % places;
    }
    if ui.button(ui.frame_rect(936.0, y, 40.0, 40.0), ">", true) {
        seat.faction = (at + 1) % places;
    }
    let r = ui.frame_rect(702.0, y, 228.0, 40.0);
    ui.row(r);
    let Some(faction) = content.factions.get(at) else {
        // Random: a gilt question mark where the town would be.
        let mark = ui.frame_rect(706.0, y - 4.0, 52.0, 46.0);
        ui.title_centered("?", mark, BODY + 6.0, GOLD);
        ui.text_centered("Random", ui.frame_rect(756.0, y, 170.0, 40.0), BODY, CREAM);
        let about = ui.frame_rect(370.0, y + 61.0, 880.0, 0.0);
        ui.text_fit("A faction drawn by lot when the game begins.", about.x, about.y, TINY, TAN, about.w);
        return;
    };
    paint::town_icon(ui, &faction.id, ui.frame_rect(706.0, y - 4.0, 52.0, 46.0));
    ui.text_centered(&faction.name, ui.frame_rect(756.0, y, 170.0, 40.0), BODY, CREAM);
    // The creatures they will field, weakest first.
    for (k, unit) in faction.units.iter().take(7).enumerate() {
        let foot = ui.frame_rect(1006.0 + k as f32 * 37.0, y + 48.0, 0.0, 0.0).point();
        style::ground_shadow(foot, ui.s(18.0));
        paint::unit_standing(ui, unit, foot, vec2(ui.s(54.0), ui.s(52.0)), false);
    }
    let about = ui.frame_rect(370.0, y + 61.0, 880.0, 0.0);
    ui.text_fit(&faction.description, about.x, about.y, TINY, TAN, about.w);
}

/// The choice between a random map and a scenario, at the panel's top right.
fn tabs(ui: &mut Ui, menu: &mut MenuState) {
    for (scenario, text, x) in [(false, "Random map", 880.0), (true, "Scenario", 1064.0)] {
        if ui.choice(ui.frame_rect(x, 160.0, 176.0, 40.0), text, menu.scenario_tab == scenario) {
            menu.scenario_tab = scenario;
            menu.seed_focused = false;
        }
    }
}

fn difficulty_choice(ui: &mut Ui, form: &mut NewGameForm, x: f32, y: f32) {
    for (j, level) in Difficulty::ALL.into_iter().enumerate() {
        let r = ui.frame_rect(x + j as f32 * 96.0, y, 88.0, 40.0);
        if ui.choice(r, level.name(), form.difficulty == level) {
            form.difficulty = level;
        }
    }
}

/// The seed row's right half: how much water, and whether there is an underground.
fn land_choices(ui: &mut Ui, form: &mut NewGameForm) {
    let at = ui.frame_rect(748.0, 660.0, 0.0, 0.0);
    ui.heading("Water", at.x, at.y, HEADING, ui.s(96.0));
    for (j, water) in Water::ALL.into_iter().enumerate() {
        let r = ui.frame_rect(846.0 + j as f32 * 92.0, 630.0, 86.0, 40.0);
        if ui.choice(r, water.name(), form.water == water) {
            form.water = water;
        }
    }
    // Small maps have no room below.
    let r = ui.frame_rect(1128.0, 630.0, 124.0, 40.0);
    if form.size == MapSize::Small {
        ui.button(r, "Underground", false);
    } else if ui.choice(r, "Underground", form.underground) {
        form.underground = !form.underground;
    }
}

fn difficulty_about(level: Difficulty) -> &'static str {
    match level {
        Difficulty::Easy => "Easy: double starting treasury, more income and troops, smaller guards, weaker rivals.",
        Difficulty::Normal => "Normal: the realm as balanced.",
        Difficulty::Hard => "Hard: richer, tougher rivals and larger guards.",
    }
}

/// The list of scenarios; choosing one builds it and turns to its story.
fn scenario_tab(app: &mut Game, state: &mut State, ui: &mut Ui) {
    if state.menu.scenarios.is_empty() {
        match state.menu.content.as_ref().map(load_scenarios) {
            Some(Ok(all)) => state.menu.scenarios = all,
            Some(Err(e)) => *app.notice = Some(format!("Game content is broken: {e}")),
            None => {}
        }
    }
    let menu = &mut state.menu;
    let at = ui.frame_rect(200.0, 190.0, 0.0, 0.0);
    ui.heading("Scenarios", at.x, at.y, HEADING, ui.s(400.0));
    let picked = scenario_screen::list(ui, menu.content.as_ref(), &menu.scenarios);
    let at = ui.frame_rect(200.0, 670.0, 0.0, 0.0);
    ui.heading("Difficulty", at.x, at.y, HEADING, ui.s(172.0));
    difficulty_choice(ui, &mut menu.form, 390.0, 640.0);
    let line = ui.frame_rect(200.0, 728.0, 1040.0, 0.0);
    ui.text(difficulty_about(menu.form.difficulty), line.x, line.y, SMALL, TAN);
    if ui.button(ui.frame_rect(600.0, 820.0, 240.0, 54.0), "Back", true) || is_key_pressed(KeyCode::Escape) {
        go(app, Screen::MainMenu);
        return;
    }
    let Some(def) = picked.and_then(|i| state.menu.scenarios.get(i)).cloned() else { return };
    let Some(content) = load_content(app) else { return };
    match Intro::new(content, &def, state.menu.form.difficulty) {
        Ok(intro) => {
            state.menu.intro = Some(intro);
            crate::audio::cue(crate::audio::Sfx::Page);
        }
        Err(e) => *app.notice = Some(e.to_string()),
    }
}

pub fn new_game(app: &mut Game, state: &mut State, ui: &mut Ui) {
    if state.menu.content.is_none() {
        state.menu.content = load_content(app);
    }
    backdrop::draw(ui, 0.48);
    if let Some(intro) = &state.menu.intro {
        match scenario_screen::intro(ui, intro) {
            Some(IntroAction::Back) => state.menu.intro = None,
            Some(IntroAction::Begin) => {
                if let Some(intro) = state.menu.intro.take() {
                    begin(app, state, *intro.session, false);
                }
            }
            None => {}
        }
        return;
    }
    heading(ui, "New Game", 36.0, LOGO_SMALL);
    ui.panel(ui.frame_rect(160.0, 136.0, 1120.0, 660.0));
    tabs(ui, &mut state.menu);
    if state.menu.scenario_tab {
        scenario_tab(app, state, ui);
        return;
    }
    let menu = &mut state.menu;

    let label = |ui: &Ui, text: &str, y: f32| {
        let r = ui.frame_rect(200.0, y + 30.0, 0.0, 0.0);
        ui.heading(text, r.x, r.y, HEADING, ui.s(170.0));
    };
    label(ui, "Players", 160.0);
    let count = menu.form.seats.len();
    for n in MIN_SEATS..=MAX_SEATS {
        let r = ui.frame_rect(370.0 + (n - MIN_SEATS) as f32 * 70.0, 160.0, 60.0, 40.0);
        if ui.choice(r, &n.to_string(), n == count) {
            menu.form.set_seat_count(n);
        }
    }

    for (i, seat) in menu.form.seats.iter_mut().enumerate() {
        seat_row(ui, menu.content.as_ref(), seat, i);
    }
    let factions = menu.content.as_ref().map(|c| c.factions.as_slice()).unwrap_or_default();

    label(ui, "Map size", 576.0);
    for (j, (size, text)) in
        [(MapSize::Small, "Small"), (MapSize::Medium, "Medium"), (MapSize::Large, "Large")].into_iter().enumerate()
    {
        let r = ui.frame_rect(370.0 + j as f32 * 128.0, 576.0, 120.0, 40.0);
        if ui.choice(r, text, menu.form.size == size) {
            menu.form.size = size;
        }
    }

    let at = ui.frame_rect(790.0, 606.0, 0.0, 0.0);
    ui.heading("Difficulty", at.x, at.y, HEADING, ui.s(172.0));
    difficulty_choice(ui, &mut menu.form, 970.0, 576.0);

    label(ui, "Seed", 630.0);
    let field = ui.frame_rect(370.0, 630.0, 240.0, 40.0);
    if ui.click {
        menu.seed_focused = ui.hovered(field);
    }
    ui.row(field);
    if menu.seed_focused {
        style::gold_edge(field, ui.line(2.0));
    }
    if menu.seed_focused {
        for &c in &ui.typed {
            menu.form.type_seed(c);
        }
    }
    let shown = match (menu.form.seed.is_empty(), menu.seed_focused) {
        (true, false) => "random".to_string(),
        (_, true) => format!("{}_", menu.form.seed),
        (false, false) => menu.form.seed.clone(),
    };
    ui.text_centered(&shown, field, BODY, CREAM);
    if ui.button(ui.frame_rect(618.0, 630.0, 100.0, 40.0), "Random", true) {
        menu.form.seed.clear();
    }
    land_choices(ui, &mut menu.form);

    label(ui, "Goal", 684.0);
    for (j, goal) in Goal::ALL.into_iter().enumerate() {
        let r = ui.frame_rect(370.0 + j as f32 * 128.0, 684.0, 120.0, 40.0);
        if ui.choice(r, goal.name(), menu.form.goal == goal) {
            menu.form.goal = goal;
        }
    }
    let line = ui.frame_rect(370.0, 748.0, 880.0, 0.0);
    ui.text_fit(&menu.form.goal.about(), line.x, line.y, SMALL, CREAM, line.w);
    let line = ui.frame_rect(370.0, 773.0, 880.0, 0.0);
    ui.text(difficulty_about(menu.form.difficulty), line.x, line.y, SMALL, TAN);

    let back = ui.button(ui.frame_rect(440.0, 820.0, 240.0, 54.0), "Back", true);
    let start = ui.button(ui.frame_rect(760.0, 820.0, 240.0, 54.0), "Start", !factions.is_empty());
    if back || is_key_pressed(KeyCode::Escape) {
        go(app, Screen::MainMenu);
    } else if start {
        let ids: Vec<_> = factions.iter().map(|f| f.id.clone()).collect();
        let setup = match menu.form.to_setup(&ids, clock_seed()) {
            Ok(setup) => setup,
            Err(why) => {
                *app.notice = Some(why);
                return;
            }
        };
        let Some(content) = load_content(app) else { return };
        match GameSession::new_game(content, &setup) {
            Ok(session) => begin(app, state, session, false),
            Err(e) => *app.notice = Some(e.to_string()),
        }
    }
}

/// A captain's portrait in a gilt frame between two banners in the player's colour.
fn standard(ui: &Ui, player: PlayerId, hero: Option<&HeroDefId>, top: f32) {
    let time = get_time() as f32;
    let colour = player_color(Some(player));
    for (x, phase) in [(488.0, 0.0), (884.0, 1.9)] {
        let foot = ui.frame_rect(x, top + 236.0, 0.0, 0.0).point();
        banner_pole(foot, ui.s(226.0), colour, time, phase);
    }
    let frame = ui.frame_rect(605.0, top, 230.0, 230.0);
    style::halo(frame, ui.s(8.0), ui.s(26.0), style::faded(colour, 0.55));
    let inner = ui.frame_rect(615.0, top + 10.0, 210.0, 210.0);
    match hero {
        Some(def) => paint::portrait(ui, def, inner),
        None => style::gradient(inner, style::mix(colour, style::OUTLINE, 0.4), style::OUTLINE),
    }
    style::brass_frame(frame, ui.line(2.6));
}

/// A captain of `player`'s to picture them by.
fn champion(app: &Game, player: PlayerId) -> Option<HeroDefId> {
    let session = app.session.as_ref()?;
    session.world.heroes.iter().find(|h| h.owner == player).map(|h| h.def.clone())
}

/// A screen between hot-seat turns; nothing of the map shows.
pub fn handover(app: &mut Game, ui: &mut Ui, player: PlayerId) {
    let name = app.session.as_ref().and_then(|s| s.world.player(player)).map(|p| p.name.clone());
    let Some(name) = name else {
        go(app, Screen::MainMenu);
        return;
    };
    backdrop::draw(ui, 0.55);
    ui.panel(ui.frame_rect(420.0, 120.0, 600.0, 640.0));
    standard(ui, player, champion(app, player).as_ref(), 176.0);
    let colour = style::mix(player_color(Some(player)), CREAM, 0.30);
    ui.display(&name, ui.frame_rect(440.0, 430.0, 560.0, 110.0), LOGO_SMALL, colour);
    ui.text_centered(&format!("{name}, take your seat."), ui.frame_rect(440.0, 560.0, 560.0, 40.0), BODY, CREAM);
    let ready = ui.button(ui.frame_rect(590.0, 640.0, 260.0, 62.0), "Ready", true);
    if ready || is_key_pressed(KeyCode::Enter) {
        go(app, Screen::Adventure);
    }
}

pub fn victory(app: &mut Game, ui: &mut Ui, player: PlayerId) {
    let session = app.session.as_ref();
    let winner = session.and_then(|s| s.world.player(player));
    let name = winner.map_or_else(|| "Unknown".to_string(), |p| p.name.clone());
    // With no human left standing the game is lost, whoever leads the survivors.
    let all_fallen = session.is_some_and(|s| flow::living_humans(s) == 0 && s.winner().is_none());
    let defeat = all_fallen || winner.is_some_and(|p| p.controller == Controller::Computer);
    backdrop::draw(ui, if defeat { 0.66 } else { 0.28 });
    ui.panel(ui.frame_rect(380.0, 100.0, 680.0, 700.0));
    if defeat {
        ui.display("Defeat", ui.frame_rect(400.0, 128.0, 640.0, 140.0), LOGO, style::BAD);
    } else {
        ui.logo("Victory", ui.frame_rect(400.0, 128.0, 640.0, 140.0), LOGO);
    }
    standard(ui, player, champion(app, player).as_ref(), 292.0);
    let line = if all_fallen {
        "Every human ruler has fallen.".to_string()
    } else {
        session.and_then(|s| s.victory_reason()).unwrap_or_else(|| format!("The realm belongs to {name}."))
    };
    let r = ui.frame_rect(440.0, 550.0, 560.0, 56.0);
    ui.row(r);
    ui.text_centered(&line, r, BODY, CREAM);
    // Treasure for the victor.
    if !defeat {
        for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
            let at = ui.frame_rect(545.0 + i as f32 * 70.0, 654.0, 0.0, 0.0).point();
            paint::resource(ui, kind, at, ui.s(58.0));
        }
    }
    if ui.button(ui.frame_rect(590.0, 712.0, 260.0, 60.0), "Main Menu", true) {
        *app.session = None;
        *app.notice = None;
        go(app, Screen::MainMenu);
    }
}
