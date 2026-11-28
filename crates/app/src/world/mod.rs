//! Adventure map, towns, menus, hot-seat handover and victory screens. Owned by `art-world`.

mod adventure;
mod adventure_panel;
mod backdrop;
mod camera;
mod flow;
mod fog;
mod choice;
mod dawn;
mod form;
mod hero_orders;
mod levelup;
mod format;
mod map_draw;
mod market;
mod meeting;
mod menu;
mod realm;
mod minimap;
mod paint;
mod route;
mod saves;
mod sites;
mod spells;
mod terrain;
mod theme;
mod town;
mod town_scene;
mod transfer;
mod widgets;

use crate::app::{App, Screen};
use macroquad::prelude::*;
use realm_content::Content;
use realm_game::GameSession;
use std::cell::RefCell;
use crate::style::{self, BACKDROP, CREAM, GOLD};
use widgets::{Ui, SMALL};

pub use sites::open_soon as open_site_soon;

/// What this module remembers between frames. `App` is shared with the battle screen, so
/// screen-local choices live here.
#[derive(Default)]
struct State {
    menu: menu::MenuState,
    adventure: adventure::AdventureState,
    town: town::TownState,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// The parts of [`App`] the screens change, apart from the art that [`Ui`] borrows.
struct Game<'a> {
    session: &'a mut Option<GameSession>,
    screen: &'a mut Screen,
    notice: &'a mut Option<String>,
    quit: &'a mut bool,
    quick_battle: &'a mut bool,
}

/// Opens the adventure screen on the realm overview (self-check screenshots).
pub fn demo_realm(app: &App) {
    if let Some(session) = &app.session {
        STATE.with_borrow_mut(|state| state.adventure.survey_now(session));
    }
}

/// Opens a meeting of two heroes on the adventure map (for the self-check demos).
pub fn open_meeting(a: realm_core::HeroId, b: realm_core::HeroId) {
    STATE.with_borrow_mut(|state| state.adventure.meeting = Some(meeting::Meeting::new(a, b)));
}

/// Opens the first hero's spellbook on the adventure map, or with `picking` the town picker
/// for that spell (for the self-check demos).
pub fn open_spellbook(picking: Option<realm_core::SpellId>) {
    STATE.with_borrow_mut(|state| {
        state.adventure.reading = true;
        state.adventure.picking = picking;
    });
}

/// Opens the town's recruiting tab (for the self-check demos).
pub fn open_recruiting(town: realm_core::TownId) {
    STATE.with_borrow_mut(|state| state.town = town::TownState::recruiting(town));
}

/// Draws and handles input for every screen except `Screen::Battle`, one frame.
pub fn frame(app: &mut App) {
    STATE.with_borrow_mut(|state| draw_frame(app, state));
}

fn draw_frame(app: &mut App, state: &mut State) {
    clear_background(BACKDROP);
    let App { session, screen, notice, quit, art, quick_battle, .. } = app;
    let material = |key| art.texture(key).map(|sprite| (**sprite).clone());
    style::set_materials(material("wood"), material("parchment"));
    let mut ui = Ui::gather(art);
    let mut game = Game { session, screen, notice, quit, quick_battle };
    let app = &mut game;

    // The notice is drawn last but must see the mouse first.
    let notice = app.notice.clone().map(|text| (notice_rect(&ui, &text), text));
    if let Some((r, _)) = &notice {
        if ui.take_click(*r) {
            *app.notice = None;
        } else if ui.hovered(*r) {
            ui.mouse = vec2(-1.0, -1.0);
        }
    }

    match *app.screen {
        Screen::MainMenu => menu::main_menu(app, state, &mut ui),
        Screen::NewGame => menu::new_game(app, state, &mut ui),
        Screen::Adventure => adventure::frame(app, &mut state.adventure, &mut ui),
        Screen::Town(id) => town::frame(app, state, &mut ui, id),
        Screen::Handover(player) => menu::handover(app, &mut ui, player),
        Screen::Victory(player) => menu::victory(app, &mut ui, player),
        Screen::Battle => {}
    }

    // Skipped when this frame changed or dismissed it.
    if let Some((r, text)) = notice {
        if app.notice.as_deref() == Some(text.as_str()) {
            ui.panel(r);
            style::gold_edge(r, ui.line(2.0));
            ui.text_fit(&text, r.x + ui.s(20.0), r.y + ui.s(29.0), SMALL, CREAM, r.w - ui.s(66.0));
            ui.text("x", r.x + r.w - ui.s(30.0), r.y + ui.s(28.0), SMALL, GOLD);
        }
    }
}

fn notice_rect(ui: &Ui, text: &str) -> Rect {
    let w = (ui.width_of(text, SMALL) + ui.s(86.0)).min(screen_width() - ui.s(40.0));
    // Below the top strip, so the treasury stays readable.
    Rect::new((screen_width() - w) / 2.0, ui.s(64.0), w, ui.s(44.0))
}

/// Switches screens. A notice never follows the seat to another player.
fn go(app: &mut Game, screen: Screen) {
    if matches!(screen, Screen::Town(_)) {
        crate::audio::cue(crate::audio::Sfx::Page);
    }
    if matches!(screen, Screen::Handover(_)) {
        *app.notice = None;
    }
    *app.screen = screen;
}

/// Makes `session` the running game.
fn begin(app: &mut Game, state: &mut State, session: GameSession) {
    state.adventure = Default::default();
    state.town = Default::default();
    let screen = flow::entry_screen(&session);
    *app.session = Some(session);
    *app.notice = None;
    go(app, screen);
}

fn load_content(app: &mut Game) -> Option<Content> {
    match Content::load_embedded() {
        Ok(content) => Some(content),
        Err(e) => {
            *app.notice = Some(format!("Game content is broken: {e}"));
            None
        }
    }
}
