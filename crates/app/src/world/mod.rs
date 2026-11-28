//! Adventure map, towns, menus, hot-seat handover and victory screens. Owned by `art-world`.

mod adventure;
mod adventure_panel;
mod ambience;
mod backdrop;
mod camera;
mod cards;
mod flow;
mod fog;
mod gear_slot;
mod choice;
mod dawn;
mod form;
mod guard_size;
mod hero_orders;
mod hero_screen;
mod inspect;
mod landmarks;
mod ledger;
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
mod scenario_screen;
mod settings_screen;
mod shipyard;
mod sites;
mod spells;
mod terrain;
mod theme;
mod town;
mod town_scene;
mod transfer;
mod walk;
mod widgets;

use crate::app::{App, Screen};
use macroquad::prelude::*;
use realm_content::Content;
use realm_game::GameSession;
use std::cell::RefCell;
use crate::style::{self, BACKDROP, CREAM, GOLD};
use widgets::{Ui, SMALL};

pub use hero_orders::island_course;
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
    settings: &'a mut crate::settings::Settings,
}

/// Opens the adventure screen on the realm overview (self-check screenshots).
pub fn demo_realm(app: &App) {
    if let Some(session) = &app.session {
        STATE.with_borrow_mut(|state| state.adventure.survey_now(session));
    }
}

/// Opens the adventure screen with the Whisper Ledger over it (self-check screenshots).
pub fn demo_ledger(app: &App) {
    if let Some(session) = &app.session {
        STATE.with_borrow_mut(|state| state.adventure.ledger_now(session));
    }
}

/// Opens a meeting of two heroes on the adventure map (for the self-check demos).
pub fn open_meeting(a: realm_core::HeroId, b: realm_core::HeroId) {
    STATE.with_borrow_mut(|state| state.adventure.meeting = Some(meeting::Meeting::new(a, b)));
}

/// Opens a hero's own screen on the adventure map (for the self-check demos).
pub fn open_hero_screen(hero: realm_core::HeroId) {
    STATE.with_borrow_mut(|state| state.adventure.hero_screen = Some(hero_screen::HeroScreen::new(hero)));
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

/// The battle's inspection card: `stack`'s, while the right button is held over it.
pub fn inspect_stack(content: &Content, stack: &realm_combat::BattleStack, spell_name: impl Fn(&realm_core::SpellId) -> String) {
    if inspect::held() {
        inspect::offer_card(cards::battle_stack(content, stack, spell_name));
    }
}

/// Draws the inspection card offered during a battle frame, over the battle.
pub fn show_inspection(art: &crate::art::Art) {
    let material = |key| art.texture(key).map(|sprite| (**sprite).clone());
    style::set_materials(material("wood"), material("parchment"));
    let mut ui = Ui::gather(art);
    inspect::show(&mut ui);
}

/// Self-check screenshots of the inspection cards: `inspect` pins a creature's and a hero's
/// card side by side, `inspect_map` a guard's and a rival town's, `inspect_build` a
/// building's and a skill's, `inspect_battle` a stack's on the battlefield.
pub fn demo_inspect(app: &App, which: &str) {
    let Some(s) = &app.session else { return };
    let me = s.world.current_player;
    let Some(hero) = s.world.heroes.iter().find(|h| h.owner == me) else { return };
    let mut pinned = Vec::new();
    match which {
        "inspect" => {
            let stack = hero.army.stacks().max_by_key(|st| s.content.unit(&st.unit).map(|u| u.tier));
            if let Some((stack, unit)) = stack.and_then(|st| Some((st, s.content.unit(&st.unit)?))) {
                pinned.push(cards::unit(&s.content, unit, cards::Count::Exact(stack.count)));
            }
            pinned.push(cards::hero(s, hero, me));
        }
        "inspect_map" => {
            let guard = s.world.objects.iter().find_map(|(_, o)| match o {
                realm_adventure::MapObject::Guard { unit, count } => Some((unit.clone(), *count)),
                _ => None,
            });
            if let Some((unit, count)) = guard {
                pinned.extend(cards::guard(s, &unit, count, Some(hero)));
            }
            if let Some(town) = s.towns.iter().find(|t| t.owner != Some(me)) {
                pinned.push(cards::town(s, town, me));
            }
        }
        "inspect_build" => {
            let town = s.towns.iter().find(|t| t.owner == Some(me));
            let building = town.and_then(|t| {
                s.content.buildings.iter().find(|b| b.faction.as_ref() == Some(&t.faction) && !b.requires.is_empty() && !t.has_building(&b.id))
            });
            if let (Some(town), Some(building)) = (town, building) {
                pinned.push(cards::building(s, town, building, Vec::new()));
            }
            pinned.push(cards::skill(realm_core::SkillKind::Scouting, 2));
        }
        "inspect_landmarks" => {
            use realm_adventure::MapObject;
            let mut objects: Vec<_> = s.world.objects.iter().collect();
            objects.sort_by_key(|(at, _)| **at);
            for wanted in [
                |o: &MapObject| matches!(o, MapObject::Cave { guards: 1.., .. }),
                |o: &MapObject| matches!(o, MapObject::Hermit { .. }),
                |o: &MapObject| matches!(o, MapObject::Windmill { .. }),
            ] {
                if let Some((at, _)) = objects.iter().find(|(_, o)| wanted(o)) {
                    pinned.extend(cards::map_tile(s, **at, Some(hero)));
                }
            }
        }
        "inspect_battle" => {
            if let Some(stack) = s.battle.as_ref().and_then(|b| b.battle.stacks().iter().rev().find(|st| st.alive())) {
                pinned.push(cards::battle_stack(&s.content, stack, |id| id.to_string()));
            }
        }
        _ => {}
    }
    inspect::pin(pinned);
}

/// For self-checks: the right button is held at `at` (window pixels).
pub fn pretend_inspect_at(at: Vec2) {
    inspect::pretend_held_at(at);
}

/// For self-checks: the pointer rests at `at` (window pixels), no button held.
pub fn pretend_pointer_at(at: Vec2) {
    inspect::pretend_pointer_at(at);
}

/// The window position the pointer is at, or where a self-check pretends it is.
pub fn pointer() -> Vec2 {
    inspect::pointer()
}

/// Opens the settings over the title screen, or with `in_game` over the map; `menu` opens
/// the in-game menu instead (for the self-check demos).
pub fn open_settings(in_game: bool, menu: bool) {
    STATE.with_borrow_mut(|state| {
        if in_game || menu {
            state.adventure.game_menu = Some(adventure::GameMenu { settings: in_game, asking: None });
        } else {
            state.menu.settings = true;
        }
    });
}

/// Opens the New Game screen's scenarios, or with `intro` the story of the scenario of that
/// id, the first if the id is empty (for the self-check demos).
pub fn open_scenarios(intro: Option<&str>) {
    STATE.with_borrow_mut(|state| state.menu.open_scenarios(intro));
}

/// Opens the in-game menu asking whether to restart (for the self-check demos).
pub fn open_restart() {
    STATE.with_borrow_mut(|state| {
        state.adventure.game_menu = Some(adventure::GameMenu { settings: false, asking: Some(adventure::Asking::Restart) });
    });
}

/// Opens the town's Forge Yard tab (for the self-check demos).
pub fn open_forge(town: realm_core::TownId) {
    STATE.with_borrow_mut(|state| state.town = town::TownState::forging(town));
}

/// Draws and handles input for every screen except `Screen::Battle`, one frame.
pub fn frame(app: &mut App) {
    STATE.with_borrow_mut(|state| draw_frame(app, state));
}

fn draw_frame(app: &mut App, state: &mut State) {
    clear_background(BACKDROP);
    let App { session, screen, notice, quit, art, quick_battle, settings, .. } = app;
    let material = |key| art.texture(key).map(|sprite| (**sprite).clone());
    style::set_materials(material("wood"), material("parchment"));
    let mut ui = Ui::gather(art);
    let mut game = Game { session, screen, notice, quit, quick_battle, settings };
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
    // Over everything: the card of what the right button is held on.
    inspect::show(&mut ui);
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

/// Makes `session` the running game. A loaded game is not saved again as its day begins.
fn begin(app: &mut Game, state: &mut State, session: GameSession, loaded: bool) {
    state.adventure = Default::default();
    if loaded {
        state.adventure.autosaved = Some((session.world.date.day, session.world.current_player));
    }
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
