//! Title, new game, load, hot-seat handover and victory screens.

use super::form::{NewGameForm, Seat, MAX_SEATS, MIN_SEATS, SEAT_NAMES};
use super::theme::player_color;
use super::widgets::{Ui, BODY, HEADING, SMALL};
use super::{backdrop, begin, flow, go, load_content, saves, Game, State};
use crate::app::{save_dir, Screen};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Controller, HeroDefId, PlayerId, ResourceKind, UnitId};
use realm_game::{GameSession, MapSize};
use std::path::{Path, PathBuf};

const SAVES_SHOWN: usize = 10;
/// Title lettering, in design units: whole multiples of the title face's pixel grid.
const LOGO: f32 = 126.0;
const LOGO_SMALL: f32 = 84.0;

#[derive(Default)]
pub struct MenuState {
    form: NewGameForm,
    seed_focused: bool,
    credits: bool,
    /// For the faction picker.
    content: Option<Content>,
    /// `Some` while the load list is open.
    saves: Option<Vec<PathBuf>>,
    first_save: usize,
}

/// The title on its own framed board.
fn title_board(ui: &Ui, title: &str, line: &str) {
    let board = ui.frame_rect(380.0, 96.0, 680.0, 228.0);
    ui.panel(board);
    style::brass_frame(board, ui.art_scale(3.0));
    ui.display(title, ui.frame_rect(400.0, 108.0, 640.0, 150.0), LOGO, GOLD);
    ui.text_centered(line, ui.frame_rect(400.0, 258.0, 640.0, 36.0), BODY, CREAM);
    // A creature of each faction keeps watch on either side.
    let time = get_time() as f32;
    let watch = [
        ("emberkin.kiln_colossus", 456.0),
        ("thornfolk.bramble_ram", 984.0),
    ];
    for (i, (unit, x)) in watch.into_iter().enumerate() {
        let r = ui.frame_rect(x, 300.0, 0.0, 0.0);
        ui.standing(&ui.art.unit(&UnitId::new(unit)), r.point(), 4.0, time + i as f32 * 0.4);
    }
}

fn heading(ui: &Ui, text: &str, y: f32, size: f32) {
    let r = ui.frame_rect(0.0, y, 1440.0, size);
    ui.display(text, r, size, GOLD);
}

pub fn main_menu(app: &mut Game, state: &mut State, ui: &mut Ui) {
    backdrop::draw(ui, 0.18);
    if state.menu.credits {
        credits(state, ui);
        return;
    }
    if state.menu.saves.is_some() {
        heading(ui, "Realmforge", 110.0, LOGO_SMALL);
        load_list(app, state, ui);
        return;
    }
    title_board(ui, "Realmforge", "Raise your banner. Take the realm.");
    ui.panel(ui.frame_rect(546.0, 372.0, 348.0, 336.0));
    let button = |ui: &Ui, row: f32| ui.frame_rect(570.0, 396.0 + row * 76.0, 300.0, 60.0);
    if ui.button(button(ui, 0.0), "New Game", true) {
        state.menu.seed_focused = false;
        go(app, Screen::NewGame);
    }
    if ui.button(button(ui, 1.0), "Load Game", true) {
        state.menu.saves = Some(saves::list_saves(&save_dir()));
        state.menu.first_save = 0;
    }
    if ui.button(button(ui, 2.0), "Credits", true) {
        state.menu.credits = true;
    }
    if ui.button(button(ui, 3.0), "Quit", true) {
        *app.quit = true;
    }
}

/// The attribution DawnLike's licence asks for, word for word as `ASSETS.md` gives it.
const DAWNLIKE_CREDIT: [&str; 4] = [
    "DawnLike tileset by DragonDePlatino, palette by DawnBringer (CC-BY 4.0)",
    "https://opengameart.org/content/dawnlike-16x16-universal-rogue-like-tileset-v181",
    "https://creativecommons.org/licenses/by/4.0/",
    "Modified: tiles are combined and altered by Realmforge.",
];

/// The other packs: what each is, and who made it under which licence.
const OTHER_CREDITS: [(&str, &str); 4] = [
    ("Tiny Town", "Kenney (www.kenney.nl), CC0 1.0"),
    ("Pixel UI Pack", "Kenney Vleugels (www.kenney.nl), with Lynn Evers, CC0 1.0"),
    ("Jacquard 12", "The Soft Type Project Authors, SIL OFL 1.1"),
    ("Pixelify Sans", "The Pixelify Sans Project Authors, SIL OFL 1.1"),
];

fn credits(state: &mut State, ui: &mut Ui) {
    let board = ui.frame_rect(270.0, 90.0, 900.0, 720.0);
    ui.panel(board);
    style::brass_frame(board, ui.art_scale(3.0));
    heading(ui, "Credits", 112.0, LOGO_SMALL);

    ui.row(ui.frame_rect(310.0, 220.0, 820.0, 170.0));
    for (i, line) in DAWNLIKE_CREDIT.into_iter().enumerate() {
        let colour = if i == 0 { GOLD } else { CREAM };
        ui.text_centered(line, ui.frame_rect(322.0, 236.0 + i as f32 * 36.0, 796.0, 32.0), SMALL, colour);
    }
    ui.row(ui.frame_rect(310.0, 406.0, 820.0, 220.0));
    for (i, (pack, by)) in OTHER_CREDITS.into_iter().enumerate() {
        let y = 424.0 + i as f32 * 48.0;
        let left = ui.frame_rect(340.0, y + 24.0, 0.0, 0.0);
        ui.text(pack, left.x, left.y, BODY, GOLD);
        let right = ui.frame_rect(540.0, y + 24.0, 570.0, 0.0);
        ui.text_fit(by, right.x, right.y, SMALL, CREAM, right.w);
    }
    ui.text_centered("Licence texts ship with the game's source; see ASSETS.md.", ui.frame_rect(310.0, 640.0, 820.0, 30.0), SMALL, TAN);

    // A few of the tileset's own folk take a bow.
    let cast = ["thornfolk.sprout", "emberkin.cinderling", "tidewardens.shoreling", "thornfolk.canopy_hawk", "emberkin.ember_kite"];
    for (i, unit) in cast.into_iter().enumerate() {
        let foot = ui.frame_rect(560.0 + i as f32 * 80.0, 726.0, 0.0, 0.0);
        ui.standing(&ui.art.unit(&UnitId::new(unit)), foot.point(), 3.0, get_time() as f32 + i as f32 * 0.2);
    }
    if ui.button(ui.frame_rect(620.0, 744.0, 200.0, 44.0), "Back", true) || is_key_pressed(KeyCode::Escape) {
        state.menu.credits = false;
    }
}

fn load_save(app: &mut Game, state: &mut State, path: &Path) {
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
        Ok(_) => *app.notice = Some("That save holds no game.".into()),
        Err(e) => *app.notice = Some(format!("Could not load the save: {e}")),
    }
}

fn load_list(app: &mut Game, state: &mut State, ui: &mut Ui) {
    let list = state.menu.saves.clone().unwrap_or_default();
    ui.panel(ui.frame_rect(470.0, 300.0, 500.0, 570.0));
    let title = ui.frame_rect(470.0, 312.0, 500.0, 40.0);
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
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if ui.button(ui.frame_rect(500.0, 360.0 + row as f32 * 43.0, 440.0, 36.0), &name, true) {
            chosen = Some(path.clone());
        }
    }
    if list.len() > SAVES_SHOWN {
        ui.text_centered("Scroll for more", ui.frame_rect(470.0, 792.0, 500.0, 20.0), SMALL, TAN);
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

/// One seat's row: its colour, who plays it and which people they lead.
fn seat_row(ui: &mut Ui, content: Option<&Content>, seat: &mut Seat, i: usize) {
    let y = 232.0 + i as f32 * 84.0;
    ui.row(ui.frame_rect(180.0, y - 8.0, 1080.0, 78.0));
    let pole = ui.frame_rect(218.0, y + 20.0, 0.0, 0.0);
    let flag = ui.art.flag();
    let scale = ui.art_scale(3.0);
    ui.sprite(&flag, pole.point() - flag.size * scale / 2.0, scale, get_time() as f32 + i as f32 * 0.3, player_color(Some(PlayerId(i as u8))));
    let name = ui.frame_rect(250.0, y + 28.0, 0.0, 0.0);
    ui.text(SEAT_NAMES[i % MAX_SEATS], name.x, name.y, BODY, CREAM);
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
    if ui.button(ui.frame_rect(656.0, y, 40.0, 40.0), "<", true) {
        seat.faction = (seat.faction + n - 1) % n;
    }
    if ui.button(ui.frame_rect(936.0, y, 40.0, 40.0), ">", true) {
        seat.faction = (seat.faction + 1) % n;
    }
    let faction = &content.factions[seat.faction % n];
    let r = ui.frame_rect(702.0, y, 228.0, 40.0);
    ui.row(r);
    ui.icon(&ui.art.town(&faction.id), vec2(r.x + ui.s(26.0), r.center().y), 2.0, 0.0);
    ui.text_centered(&faction.name, Rect::new(r.x + ui.s(36.0), r.y, r.w - ui.s(36.0), r.h), BODY, CREAM);
    // The creatures they will field, weakest first.
    for (k, unit) in faction.units.iter().take(7).enumerate() {
        let foot = ui.frame_rect(1002.0 + k as f32 * 38.0, y + 38.0, 0.0, 0.0);
        ui.standing(&ui.art.unit(unit), foot.point(), 2.0, get_time() as f32 + k as f32 * 0.2);
    }
    let about = ui.frame_rect(370.0, y + 61.0, 880.0, 0.0);
    ui.text_fit(&faction.description, about.x, about.y, SMALL, TAN, about.w);
}

pub fn new_game(app: &mut Game, state: &mut State, ui: &mut Ui) {
    if state.menu.content.is_none() {
        state.menu.content = load_content(app);
    }
    let menu = &mut state.menu;
    backdrop::draw(ui, 0.48);
    heading(ui, "New Game", 36.0, LOGO_SMALL);
    ui.panel(ui.frame_rect(160.0, 136.0, 1120.0, 660.0));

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

    label(ui, "Seed", 646.0);
    let field = ui.frame_rect(370.0, 646.0, 376.0, 40.0);
    if ui.click {
        menu.seed_focused = ui.hovered(field);
    }
    ui.row(field);
    if menu.seed_focused {
        style::gold_edge(field, ui.art_scale(2.0));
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
    if ui.button(ui.frame_rect(754.0, 646.0, 120.0, 40.0), "Random", true) {
        menu.form.seed.clear();
    }
    let hint = ui.frame_rect(370.0, 718.0, 880.0, 0.0);
    ui.text("Click the field to type a seed. Leave it empty for a random map.", hint.x, hint.y, SMALL, TAN);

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
            Ok(session) => begin(app, state, session),
            Err(e) => *app.notice = Some(e.to_string()),
        }
    }
}

/// A tall banner in the player's colour: their flag, flown large over their captain.
fn banner(ui: &Ui, player: PlayerId, hero: Option<&HeroDefId>, top: f32) {
    let time = get_time() as f32;
    let colour = player_color(Some(player));
    let frame = ui.frame_rect(600.0, top, 240.0, 220.0);
    draw_rectangle(frame.x, frame.y, frame.w, frame.h, Color::new(colour.r * 0.32, colour.g * 0.32, colour.b * 0.32, 1.0));
    draw_rectangle(frame.x, frame.y + frame.h * 0.74, frame.w, frame.h * 0.26, Color::new(0.16, 0.10, 0.09, 1.0));
    let flag = ui.art.flag();
    let at = ui.frame_rect(612.0, top + 6.0, 0.0, 0.0).point();
    ui.sprite(&flag, at, ui.art_scale(12.0), time, colour);
    if let Some(def) = hero {
        let foot = ui.frame_rect(754.0, top + 204.0, 0.0, 0.0).point();
        ui.standing(&ui.art.hero(def), foot, 8.0, time);
    }
    style::brass_frame(frame, ui.art_scale(3.0));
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
    let board = ui.frame_rect(420.0, 120.0, 600.0, 640.0);
    ui.panel(board);
    style::brass_frame(board, ui.art_scale(3.0));
    banner(ui, player, champion(app, player).as_ref(), 170.0);
    ui.display(&name, ui.frame_rect(440.0, 420.0, 560.0, 110.0), LOGO_SMALL, player_color(Some(player)));
    ui.text_centered(&format!("{name}, take your seat."), ui.frame_rect(440.0, 550.0, 560.0, 40.0), BODY, CREAM);
    let ready = ui.button(ui.frame_rect(590.0, 640.0, 260.0, 60.0), "Ready", true);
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
    backdrop::draw(ui, if defeat { 0.66 } else { 0.35 });
    let board = ui.frame_rect(380.0, 100.0, 680.0, 700.0);
    ui.panel(board);
    style::brass_frame(board, ui.art_scale(3.0));
    let title_colour = if defeat { style::BAD } else { GOLD };
    ui.display(if defeat { "Defeat" } else { "Victory" }, ui.frame_rect(400.0, 120.0, 640.0, 150.0), LOGO, title_colour);
    banner(ui, player, champion(app, player).as_ref(), 290.0);
    let line = if all_fallen {
        "Every human ruler has fallen.".to_string()
    } else {
        format!("The realm belongs to {name}.")
    };
    let r = ui.frame_rect(440.0, 540.0, 560.0, 60.0);
    ui.row(r);
    ui.text_centered(&line, r, BODY, CREAM);
    // Treasure for the victor.
    if !defeat {
        for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
            let at = ui.frame_rect(570.0 + i as f32 * 60.0, 640.0, 0.0, 0.0).point();
            ui.icon(&ui.art.resource_icon(kind), at, 3.0, get_time() as f32 + i as f32 * 0.2);
        }
    }
    if ui.button(ui.frame_rect(590.0, 700.0, 260.0, 60.0), "Main Menu", true) {
        *app.session = None;
        *app.notice = None;
        go(app, Screen::MainMenu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_credits_quote_the_required_attribution() {
        let assets = include_str!("../../../../ASSETS.md");
        for line in DAWNLIKE_CREDIT {
            assert!(assets.contains(&format!("> {line}")), "missing from ASSETS.md: {line}");
        }
    }
}
