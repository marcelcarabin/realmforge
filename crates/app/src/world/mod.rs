//! Adventure map, towns, menus, hot-seat handover and victory screens. Owned by `ui-world`.

mod adventure;
mod adventure_panel;
mod camera;
mod flow;
mod form;
mod format;
mod map_draw;
mod menu;
mod minimap;
mod route;
mod saves;
mod style;
mod terrain;
mod theme;
mod town;
mod town_scene;
mod widgets;

use crate::app::{App, Screen};
use macroquad::prelude::*;
use realm_content::Content;
use realm_game::GameSession;
use std::cell::RefCell;
use style::{BACKDROP, INK, RUBRIC};
use widgets::Ui;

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

/// Draws and handles input for every screen except `Screen::Battle`, one frame.
pub fn frame(app: &mut App) {
    STATE.with_borrow_mut(|state| draw_frame(app, state));
}

fn draw_frame(app: &mut App, state: &mut State) {
    clear_background(BACKDROP);
    let mut ui = Ui::gather();

    // The notice is drawn last but must see the mouse first.
    let notice = app.notice.clone().map(|text| (notice_rect(&ui, &text), text));
    if let Some((r, _)) = &notice {
        if ui.take_click(*r) {
            app.notice = None;
        } else if ui.hovered(*r) {
            ui.mouse = vec2(-1.0, -1.0);
        }
    }

    match app.screen {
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
            ui.text_fit(&text, r.x + ui.s(20.0), r.y + ui.s(29.0), 22.0, INK, r.w - ui.s(66.0));
            ui.text("x", r.x + r.w - ui.s(30.0), r.y + ui.s(28.0), 26.0, RUBRIC);
        }
    }
}

fn notice_rect(ui: &Ui, text: &str) -> Rect {
    let w = (ui.width_of(text, 22.0) + ui.s(86.0)).min(screen_width() - ui.s(40.0));
    // Below the top strip, so the treasury stays readable.
    Rect::new((screen_width() - w) / 2.0, ui.s(56.0), w, ui.s(44.0))
}

/// Switches screens. A notice never follows the seat to another player.
fn go(app: &mut App, screen: Screen) {
    if matches!(screen, Screen::Handover(_)) {
        app.notice = None;
    }
    app.screen = screen;
}

/// Makes `session` the running game.
fn begin(app: &mut App, state: &mut State, session: GameSession) {
    state.adventure = Default::default();
    state.town = Default::default();
    let screen = flow::entry_screen(&session);
    app.session = Some(session);
    app.notice = None;
    go(app, screen);
}

fn load_content(app: &mut App) -> Option<Content> {
    match Content::load_embedded() {
        Ok(content) => Some(content),
        Err(e) => {
            app.notice = Some(format!("Game content is broken: {e}"));
            None
        }
    }
}
