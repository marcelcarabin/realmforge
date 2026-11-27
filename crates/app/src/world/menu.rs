//! Title, new game, load, hot-seat handover and victory screens.

use super::form::{NewGameForm, MAX_SEATS, MIN_SEATS, SEAT_NAMES};
use super::theme::{faction_color, player_color};
use super::widgets::{Ui, ACCENT, FAINT, INK, PANEL_LIGHT, TRIM};
use super::{begin, flow, go, load_content, saves, State};
use crate::app::{save_dir, App, Screen};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Controller, PlayerId};
use realm_game::{GameSession, MapSize};
use std::path::{Path, PathBuf};

const SAVES_SHOWN: usize = 10;

#[derive(Default)]
pub struct MenuState {
    form: NewGameForm,
    seed_focused: bool,
    /// For the faction picker.
    content: Option<Content>,
    /// `Some` while the load list is open.
    saves: Option<Vec<PathBuf>>,
    first_save: usize,
}

/// Night sky, two mountain ridges and a lit beacon tower.
fn title_scene(ui: &Ui) {
    let (w, h) = (screen_width(), screen_height());
    for i in 0..90u32 {
        let x = (i.wrapping_mul(2_654_435_761) % 1000) as f32 / 1000.0 * w;
        let y = (i.wrapping_mul(40_503) % 997) as f32 / 997.0 * h * 0.6;
        draw_circle(x, y, ui.s(if i % 7 == 0 { 2.2 } else { 1.2 }), Color::new(0.8, 0.8, 0.95, 0.7));
    }
    let ridge = |base: f32, height: f32, peaks: u32, color: Color| {
        let step = w / peaks as f32;
        for i in 0..=peaks {
            let x = i as f32 * step;
            let rise = height * (0.6 + (i * 7 % 5) as f32 * 0.1) * h;
            draw_triangle(vec2(x - step, base * h), vec2(x + step, base * h), vec2(x, base * h - rise), color);
        }
        draw_rectangle(0.0, base * h - 1.0, w, h, color);
    };
    ridge(0.84, 0.30, 6, Color::new(0.13, 0.13, 0.21, 1.0));
    ridge(0.95, 0.20, 9, Color::new(0.09, 0.11, 0.13, 1.0));
    let tower = ui.frame_rect(200.0, 430.0, 70.0, 360.0);
    draw_triangle(
        vec2(tower.x - ui.s(24.0), tower.y + tower.h),
        vec2(tower.x + tower.w + ui.s(24.0), tower.y + tower.h),
        vec2(tower.x + tower.w / 2.0, tower.y),
        Color::new(0.20, 0.18, 0.22, 1.0),
    );
    draw_rectangle(tower.x, tower.y, tower.w, tower.h, Color::new(0.25, 0.22, 0.26, 1.0));
    let flame = vec2(tower.x + tower.w / 2.0, tower.y - ui.s(22.0));
    let flicker = (get_time() * 5.0).sin() as f32 * ui.s(4.0);
    draw_circle(flame.x, flame.y, ui.s(48.0) + flicker, Color::new(1.0, 0.55, 0.15, 0.22));
    draw_poly(flame.x, flame.y, 3, ui.s(24.0) + flicker, -90.0, ACCENT);
    draw_rectangle(tower.x - ui.s(10.0), tower.y - ui.s(6.0), tower.w + ui.s(20.0), ui.s(14.0), TRIM);
}

fn heading(ui: &Ui, text: &str, y: f32, size: f32) {
    let r = ui.frame_rect(0.0, y, 1440.0, size);
    let shadow = Rect::new(r.x + ui.s(4.0), r.y + ui.s(4.0), r.w, r.h);
    ui.text_centered(text, shadow, size, BLACK);
    ui.text_centered(text, r, size, ACCENT);
}

pub fn main_menu(app: &mut App, state: &mut State, ui: &mut Ui) {
    title_scene(ui);
    heading(ui, "Realmforge", 130.0, 150.0);
    if state.menu.saves.is_some() {
        load_list(app, state, ui);
        return;
    }
    let button = |ui: &Ui, row: f32| ui.frame_rect(570.0, 400.0 + row * 76.0, 300.0, 56.0);
    if ui.button(button(ui, 0.0), "New Game", true) {
        state.menu.seed_focused = false;
        go(app, Screen::NewGame);
    }
    if ui.button(button(ui, 1.0), "Load Game", true) {
        state.menu.saves = Some(saves::list_saves(&save_dir()));
        state.menu.first_save = 0;
    }
    if ui.button(button(ui, 2.0), "Quit", true) {
        app.quit = true;
    }
}

fn load_save(app: &mut App, state: &mut State, path: &Path) {
    let Some(content) = load_content(app) else { return };
    let loaded = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|json| GameSession::load_json(content, &json).map_err(|e| e.to_string()));
    match loaded {
        // A readable file with no players is not a game.
        Ok(session) if !session.world.players.is_empty() => {
            state.menu.saves = None;
            begin(app, state, session);
        }
        Ok(_) => app.notice = Some("That save holds no game.".into()),
        Err(e) => app.notice = Some(format!("Could not load the save: {e}")),
    }
}

fn load_list(app: &mut App, state: &mut State, ui: &mut Ui) {
    let list = state.menu.saves.clone().unwrap_or_default();
    ui.panel(ui.frame_rect(470.0, 300.0, 500.0, 570.0));
    let title = ui.frame_rect(470.0, 312.0, 500.0, 34.0);
    ui.text_centered("Saved games", title, 32.0, INK);
    if list.is_empty() {
        ui.text_centered("No saves yet.", ui.frame_rect(470.0, 400.0, 500.0, 30.0), 24.0, FAINT);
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
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if ui.button(ui.frame_rect(500.0, 360.0 + row as f32 * 43.0, 440.0, 36.0), &name, true) {
            chosen = Some(path.clone());
        }
    }
    if list.len() > SAVES_SHOWN {
        ui.text_centered("Scroll for more", ui.frame_rect(470.0, 792.0, 500.0, 20.0), 18.0, FAINT);
    }
    if ui.button(ui.frame_rect(620.0, 818.0, 200.0, 40.0), "Back", true) || is_key_pressed(KeyCode::Escape) {
        state.menu.saves = None;
    }
    if let Some(path) = chosen {
        load_save(app, state, &path);
    }
}

fn clock_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64 % 1_000_000_000)
}

pub fn new_game(app: &mut App, state: &mut State, ui: &mut Ui) {
    if state.menu.content.is_none() {
        state.menu.content = load_content(app);
    }
    let menu = &mut state.menu;
    heading(ui, "New Game", 40.0, 70.0);
    ui.panel(ui.frame_rect(220.0, 140.0, 1000.0, 640.0));
    let factions = menu.content.as_ref().map(|c| c.factions.as_slice()).unwrap_or_default();

    let label = |ui: &Ui, text: &str, y: f32| {
        let r = ui.frame_rect(260.0, y, 200.0, 40.0);
        ui.text(text, r.x, r.y + ui.s(28.0), 26.0, INK);
    };
    label(ui, "Players", 165.0);
    let count = menu.form.seats.len();
    for n in MIN_SEATS..=MAX_SEATS {
        let r = ui.frame_rect(440.0 + (n - MIN_SEATS) as f32 * 70.0, 165.0, 60.0, 40.0);
        if ui.choice(r, &n.to_string(), n == count) {
            menu.form.set_seat_count(n);
        }
    }

    for (i, seat) in menu.form.seats.iter_mut().enumerate() {
        let y = 230.0 + i as f32 * 82.0;
        let swatch = ui.frame_rect(260.0, y + 6.0, 28.0, 28.0);
        draw_rectangle(swatch.x, swatch.y, swatch.w, swatch.h, player_color(Some(PlayerId(i as u8))));
        let name = ui.frame_rect(300.0, y, 120.0, 40.0);
        ui.text(SEAT_NAMES[i % MAX_SEATS], name.x, name.y + ui.s(28.0), 26.0, INK);
        for (j, (controller, text)) in
            [(Controller::Human, "Human"), (Controller::Computer, "Computer")].into_iter().enumerate()
        {
            let r = ui.frame_rect(440.0 + j as f32 * 130.0, y, 120.0, 40.0);
            if ui.choice(r, text, seat.controller == controller) {
                seat.controller = controller;
            }
        }
        if factions.is_empty() {
            continue;
        }
        let n = factions.len();
        if ui.button(ui.frame_rect(730.0, y, 40.0, 40.0), "<", true) {
            seat.faction = (seat.faction + n - 1) % n;
        }
        if ui.button(ui.frame_rect(1010.0, y, 40.0, 40.0), ">", true) {
            seat.faction = (seat.faction + 1) % n;
        }
        let faction = &factions[seat.faction % n];
        let r = ui.frame_rect(780.0, y, 220.0, 40.0);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL_LIGHT);
        draw_rectangle(r.x, r.y + r.h - ui.s(5.0), r.w, ui.s(5.0), faction_color(&faction.id));
        ui.text_centered(&faction.name, r, 24.0, INK);
        let about = ui.frame_rect(440.0, y + 58.0, 750.0, 20.0);
        ui.text_fit(&faction.description, about.x, about.y, 17.0, FAINT, about.w);
    }

    label(ui, "Map size", 575.0);
    for (j, (size, text)) in
        [(MapSize::Small, "Small"), (MapSize::Medium, "Medium"), (MapSize::Large, "Large")].into_iter().enumerate()
    {
        let r = ui.frame_rect(440.0 + j as f32 * 130.0, 575.0, 120.0, 40.0);
        if ui.choice(r, text, menu.form.size == size) {
            menu.form.size = size;
        }
    }

    label(ui, "Seed", 645.0);
    let field = ui.frame_rect(440.0, 645.0, 380.0, 40.0);
    if ui.click {
        menu.seed_focused = ui.hovered(field);
    }
    ui.choice(field, "", menu.seed_focused);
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
    ui.text_centered(&shown, field, 24.0, INK);
    if ui.button(ui.frame_rect(830.0, 645.0, 120.0, 40.0), "Random", true) {
        menu.form.seed.clear();
    }
    let hint = ui.frame_rect(440.0, 712.0, 600.0, 20.0);
    ui.text("Click the field to type a seed. Leave it empty for a random map.", hint.x, hint.y, 18.0, FAINT);

    let back = ui.button(ui.frame_rect(440.0, 806.0, 240.0, 56.0), "Back", true);
    let start = ui.button(ui.frame_rect(760.0, 806.0, 240.0, 56.0), "Start", !factions.is_empty());
    if back || is_key_pressed(KeyCode::Escape) {
        go(app, Screen::MainMenu);
    } else if start {
        let ids: Vec<_> = factions.iter().map(|f| f.id.clone()).collect();
        let setup = match menu.form.to_setup(&ids, clock_seed()) {
            Ok(setup) => setup,
            Err(why) => {
                app.notice = Some(why);
                return;
            }
        };
        let Some(content) = load_content(app) else { return };
        match GameSession::new_game(content, &setup) {
            Ok(session) => begin(app, state, session),
            Err(e) => app.notice = Some(e.to_string()),
        }
    }
}

/// A blank screen between hot-seat turns; nothing of the map shows.
pub fn handover(app: &mut App, ui: &mut Ui, player: PlayerId) {
    let name = app.session.as_ref().and_then(|s| s.world.player(player)).map(|p| p.name.clone());
    let Some(name) = name else {
        go(app, Screen::MainMenu);
        return;
    };
    let color = player_color(Some(player));
    let banner = ui.frame_rect(520.0, 180.0, 400.0, 260.0);
    draw_rectangle(banner.x, banner.y, banner.w, banner.h, color);
    draw_triangle(
        vec2(banner.x, banner.y + banner.h),
        vec2(banner.x + banner.w / 2.0, banner.y + banner.h),
        vec2(banner.x, banner.y + banner.h + ui.s(90.0)),
        color,
    );
    draw_triangle(
        vec2(banner.x + banner.w / 2.0, banner.y + banner.h),
        vec2(banner.x + banner.w, banner.y + banner.h),
        vec2(banner.x + banner.w, banner.y + banner.h + ui.s(90.0)),
        color,
    );
    ui.text_centered(&name, banner, 80.0, WHITE);
    ui.text_centered(&format!("{name}, take your seat."), ui.frame_rect(0.0, 580.0, 1440.0, 40.0), 38.0, INK);
    let ready = ui.button(ui.frame_rect(590.0, 660.0, 260.0, 60.0), "Ready", true);
    if ready || is_key_pressed(KeyCode::Enter) {
        go(app, Screen::Adventure);
    }
}

pub fn victory(app: &mut App, ui: &mut Ui, player: PlayerId) {
    title_scene(ui);
    let session = app.session.as_ref();
    let winner = session.and_then(|s| s.world.player(player));
    let name = winner.map_or_else(|| "Unknown".to_string(), |p| p.name.clone());
    // With no human left standing the game is lost, whoever leads the survivors.
    let all_fallen = session.is_some_and(|s| flow::living_humans(s) == 0 && s.winner().is_none());
    let defeat = all_fallen || winner.is_some_and(|p| p.controller == Controller::Computer);
    heading(ui, if defeat { "Defeat" } else { "Victory" }, 150.0, 140.0);
    let line = if all_fallen {
        "Every human ruler has fallen.".to_string()
    } else {
        format!("{name} rules the realm.")
    };
    let r = ui.frame_rect(420.0, 370.0, 600.0, 70.0);
    ui.panel(r);
    draw_rectangle(r.x, r.y, ui.s(14.0), r.h, player_color(Some(player)));
    ui.text_centered(&line, r, 38.0, INK);
    if ui.button(ui.frame_rect(590.0, 520.0, 260.0, 60.0), "Main Menu", true) {
        app.session = None;
        app.notice = None;
        go(app, Screen::MainMenu);
    }
}
