//! The adventure map: camera, selection, planning and making moves.

use super::adventure_panel::{self, PanelAction};
use super::{choice, dawn, levelup};
use super::hero_screen::HeroScreen;
use super::sites::{self, SiteDialog};
use super::camera::{edge_scroll, Camera, Drag, TapOrHold};
use super::minimap::{Minimap, Overview};
use super::theme::resource_strip;
use super::fog::{self, FogLayer};
use super::ledger;
use super::realm::{self, RealmAction};
use super::widgets::{layout_scale, snap, Ui, BODY, HEADING, TINY};
use super::walk::{Replay, Shown};
use super::{flow, format, go, hero_orders, map_draw, paint, route, saves, spells, terrain, Game};
use crate::style::{self, CREAM, TAN};
use crate::app::{save_dir, Screen};
use crate::audio::{cue, Sfx};
use macroquad::prelude::*;
use realm_adventure::{AdventureEvent, MapObject, Path};
use realm_core::{Hero, HeroId, PlayerId, Tile};
use realm_game::GameSession;
use realm_town::Town;

/// Keyboard and edge scrolling speed, design pixels per second.
const SCROLL_SPEED: f32 = 800.0;
pub const PANEL_W: f32 = 344.0;
pub const STRIP_H: f32 = 56.0;
/// The strip and the side panel are drawn at this share of the layout scale, leaving the
/// map more room.
const COMPACT: f32 = 0.7 / super::widgets::UI_SHRINK;
/// The strip is shrunk further still.
const STRIP_COMPACT: f32 = 0.52 / super::widgets::UI_SHRINK;
/// The slim band along the bottom: the chronicle, with the controls in a tooltip.
pub const LOG_H: f32 = 50.0;
/// The minimap stands unframed in the lower left corner, at most this long on a side, and
/// rises above the band, over the map.
const MINIMAP_SIDE: f32 = 200.0;
/// Space around the minimap's picture, in design units.
const MINIMAP_MARGIN: f32 = 8.0;
/// How many lines of the chronicle are shown.
const LOG_LINES: usize = 3;

thread_local! {
    /// The map's width over its height, for the minimap's shape; set each frame.
    static MAP_ASPECT: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}
/// Seconds between zoom steps, so that one trackpad swipe does not run through them all.
const ZOOM_REPEAT: f64 = 0.18;

/// The in-game menu: back to the map, save, the settings, restart, or leave.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameMenu {
    /// The settings are open in its place.
    pub settings: bool,
    /// A button that throws progress away was pressed once; a second press goes ahead.
    pub asking: Option<Asking>,
}

/// What the in-game menu waits to be told twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    Restart,
    Leave,
}

#[derive(Default)]
pub struct AdventureState {
    pub camera: Camera,
    /// The layer of the map shown: the surface or the underground.
    pub layer: u8,
    drag: Drag,
    /// The press began on the minimap.
    scrubbing: bool,
    overview: Overview,
    fog: FogLayer,
    ground: terrain::GroundCache,
    zoomed_at: f64,
    save_key: TapOrHold,
    /// Whose view this is; selection and camera reset when the seat changes.
    viewer: Option<PlayerId>,
    pub selected: Option<HeroId>,
    /// The previewed move: its destination and route.
    plan: Option<(Tile, Path)>,
    /// The in-game menu is open over the map.
    pub game_menu: Option<GameMenu>,
    /// Heroes' walks being played back on the map.
    replay: Replay,
    /// The walk being played back is a rival's; the camera returns once they are done.
    watching: bool,
    /// The day and player last autosaved for.
    pub autosaved: Option<(u32, PlayerId)>,
    /// The chosen hero's spellbook is open over the map.
    pub reading: bool,
    /// A map spell waiting for the player to pick the town it leads to.
    pub picking: Option<realm_core::SpellId>,
    /// The realm overview is open over the map.
    surveying: bool,
    /// The Whisper Ledger is open over the map.
    ledgering: bool,
    /// The briefing for the pending battle: its forecast, worked out once.
    briefing: Option<realm_game::Forecast>,
    /// The player was reminded that heroes can still move; the next End Turn goes ahead.
    asked_end: bool,
    /// The turn summary's "do not show again" box is ticked.
    hide_summaries: bool,
    /// A lair's or trading post's dialog, open over the map.
    site: Option<SiteDialog>,
    /// Two heroes trading troops and treasures.
    pub meeting: Option<super::meeting::Meeting>,
    /// A hero's own screen, open over the map.
    pub hero_screen: Option<HeroScreen>,
}

impl AdventureState {
    pub fn select(&mut self, session: &GameSession, hero: HeroId) {
        self.selected = Some(hero);
        self.plan = None;
        if let Some(h) = session.world.hero(hero) {
            self.look_at(session, h.position);
        }
    }

    /// Centres the view on `tile`, on whichever layer it lies.
    pub fn look_at(&mut self, session: &GameSession, tile: Tile) {
        self.layer = session.world.map.layer_of(tile);
        self.camera.center_on(tile);
    }

    /// Whether `tile` is part of the layer shown.
    fn shows(&self, session: &GameSession, tile: Tile) -> bool {
        let map = &session.world.map;
        map.contains(tile) && map.layer_rows(self.layer).contains(&tile.y)
    }

    /// Turns from the surface to the underground or back, keeping to the same spot unless
    /// the chosen hero is on that layer.
    pub fn switch_layer(&mut self, session: &GameSession) {
        let map = &session.world.map;
        if map.layers() < 2 {
            return;
        }
        let to = 1 - self.layer.min(1);
        let hero = self.selected.and_then(|id| session.world.hero(id));
        if let Some(hero) = hero.filter(|h| map.layer_of(h.position) == to) {
            self.look_at(session, hero.position);
        } else {
            let from = map.layer_rows(self.layer).start;
            self.camera.y += (map.layer_rows(to).start - from) as f32;
            self.layer = to;
        }
    }

    /// Keeps the camera over the layer shown.
    fn clamp_camera(&mut self, session: &GameSession, view: Rect, scale: f32) {
        let map = &session.world.map;
        self.layer = self.layer.min(map.layers() - 1);
        let px = self.camera.tile_px(scale);
        self.camera.clamp_over_rows(view, px, map.width, map.layer_rows(self.layer), covered(scale));
    }

    /// Opens on the realm overview, as the current player: for the self-check screenshots.
    pub fn survey_now(&mut self, session: &GameSession) {
        self.sync(session);
        self.surveying = true;
    }

    /// Opens on the Whisper Ledger, as the current player: for the self-check screenshots.
    pub fn ledger_now(&mut self, session: &GameSession) {
        self.sync(session);
        self.ledgering = true;
    }

    /// Resets for a new viewer and drops anything that no longer exists.
    fn sync(&mut self, session: &GameSession) {
        let me = session.world.current_player;
        if self.viewer != Some(me) {
            // A meeting of this player's heroes stays open (one set up before the first frame).
            let mine = |id| session.world.hero(id).is_some_and(|h| h.owner == me);
            let meeting = self.meeting.filter(|m| m.heroes.iter().all(|&h| mine(h)));
            let hero_screen = self.hero_screen.filter(|h| mine(h.hero));
            // So does a spellbook opened before the first frame.
            let (reading, picking) = (self.reading, self.picking.take());
            // Walks waiting to be shown, the autosave mark and the menu outlast the seat.
            let (replay, watching, autosaved, game_menu) = (std::mem::take(&mut self.replay), self.watching, self.autosaved, self.game_menu);
            *self = AdventureState {
                viewer: Some(me),
                camera: Camera { zoom: self.camera.zoom, ..self.camera },
                meeting,
                hero_screen,
                reading,
                picking,
                replay,
                watching,
                autosaved,
                game_menu,
                ..Default::default()
            };
            if let Some(hero) = session.world.heroes.iter().find(|h| h.owner == me) {
                self.select(session, hero.id);
                if let Some(to) = hero_orders::demo_route(session) {
                    self.plan_to(session, to);
                    self.camera.zoom_by(2);
                }
            } else if let Some(town) = session.towns.iter().find(|t| t.owner == Some(me)) {
                self.look_at(session, town.position);
            }
        }
        let owned = |id| session.world.hero(id).is_some_and(|h| h.owner == me);
        if self.selected.is_some_and(|id| !owned(id)) {
            self.selected = None;
            self.plan = None;
        }
    }

    /// Plans the selected hero's walk to `to`, if there is one.
    fn plan_to(&mut self, session: &GameSession, to: Tile) {
        self.plan = self
            .selected
            .and_then(|id| session.world.hero(id))
            .filter(|h| h.position != to)
            .and_then(|h| realm_adventure::path(&session.world, h.position, to, h.id))
            .map(|path| (to, path));
    }

    /// Recomputes the preview after the world has changed.
    fn replan(&mut self, session: &GameSession) {
        if let Some((to, _)) = self.plan {
            self.plan_to(session, to);
        }
    }
}

fn save_game(app: &mut Game) {
    let Some(session) = &*app.session else { return };
    let stem = saves::save_stem(saves::now(), session.world.date.day);
    let saved = session
        .save_json()
        .map_err(|e| e.to_string())
        .and_then(|json| saves::write_save(&save_dir(), &stem, &json).map_err(|e| e.to_string()));
    cue(if saved.is_ok() { Sfx::Page } else { Sfx::Error });
    *app.notice = Some(match saved {
        Ok(path) => format!("Saved as {}", path.file_name().unwrap_or_default().to_string_lossy()),
        Err(e) => format!("Could not save: {e}"),
    });
}

/// Saves the game as the current human's day begins, keeping the last few autosaves.
fn autosave(app: &mut Game, state: &mut AdventureState) {
    let Some(session) = &*app.session else { return };
    let mark = (session.world.date.day, session.world.current_player);
    // Self-check runs leave the player's saves alone.
    let demo = std::env::var_os("REALMFORGE_DEMO").is_some();
    if demo || state.autosaved == Some(mark) || !session.is_human_turn() || session.battle.is_some() {
        return;
    }
    state.autosaved = Some(mark);
    let stem = saves::autosave_stem(saves::now(), session.world.date.day);
    let saved = session
        .save_json()
        .map_err(|e| e.to_string())
        .and_then(|json| saves::write_autosave(&save_dir(), &stem, &json).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        *app.notice = Some(format!("Could not autosave: {e}"));
    }
}

/// Takes the walks the rules made since the last frame into the playback: the player's own,
/// and with "Watch" the computers' that the player can see. Only on a human's turn, so the
/// map is drawn as they see it; walks made earlier wait in the session.
fn take_walks(session: &mut GameSession, state: &mut AdventureState, settings: &crate::settings::Settings) {
    if session.walks.is_empty() || !session.is_human_turn() {
        return;
    }
    let me = session.world.current_player;
    let step = settings.animation_speed.step_seconds();
    for walk in std::mem::take(&mut session.walks) {
        let Some(step) = step else { continue };
        let computer = session.world.player(walk.owner).is_some_and(|p| p.controller == realm_core::Controller::Computer);
        let seen = walk.tiles.iter().any(|&t| session.world.visible(me, t));
        let alive = session.world.hero(walk.hero).is_some();
        if walk.owner == me || (computer && settings.watch_rivals && seen && alive) {
            if walk.owner != me && !state.replay.active() {
                state.look_at(session, walk.tiles[0]);
            }
            state.watching |= walk.owner != me;
            state.replay.push(walk, step);
        }
    }
}

/// One frame of the walks played back: the map with the heroes on their way, and nothing to
/// press but a click or a key to see the end at once.
fn play_walks(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) {
    // Whose own walk is playing: the view must end up where it leads.
    let own = state.replay.current().filter(|w| w.owner == session.world.current_player).map(|w| w.hero);
    let skip = ui.click || [KeyCode::Space, KeyCode::Escape, KeyCode::Enter].into_iter().any(is_key_pressed);
    ui.click = false;
    if skip {
        state.replay.finish();
    } else if state.replay.update(get_frame_time().min(0.1)) {
        // A rival's next hero sets out: the map turns to it.
        if let Some(w) = state.replay.current().filter(|w| w.owner != session.world.current_player) {
            state.look_at(session, w.tiles[0]);
        }
    }
    let me = session.world.current_player;
    let marching = state.replay.current().map(|w| (w.hero, w.owner));
    if let Some(shown) = marching.and_then(|(hero, _)| state.replay.shown(hero)) {
        if session.world.visible(me, shown.tile()) {
            keep_in_view(session, state, shown.tile());
        }
    }
    // A walk that ends by going through a Deepway is over before it is seen on the far side.
    let ended = own.filter(|_| !state.replay.active()).and_then(|id| session.world.hero(id));
    if let Some(hero) = ended.filter(|h| session.world.map.layer_of(h.position) != state.layer) {
        state.look_at(session, hero.position);
    }
    if !state.replay.active() && std::mem::take(&mut state.watching) {
        // Back to the player's own hero once the rivals have marched.
        if let Some(id) = state.selected {
            state.select(session, id);
        }
    }
    let view = map_view(ui.scale);
    state.clamp_camera(session, view, ui.scale);
    still_map(ui, session, state);
    if let Some((hero, owner)) = marching.filter(|&(_, owner)| owner != me) {
        let ruler = session.world.player(owner).map_or_else(String::new, |p| p.name.clone());
        let line = format!("{ruler}'s turn: {} on the march", session.hero_name(hero));
        let w = (ui.width_of(&line, BODY) + ui.s(60.0)).min(view.w - ui.s(40.0));
        let r = snap(Rect::new(view.x + (view.w - w) / 2.0, view.y + ui.s(16.0), w, ui.s(66.0)));
        ui.panel(r);
        style::gold_edge(r, ui.line(1.6));
        ui.text_centered(&line, Rect::new(r.x, r.y - ui.s(10.0), r.w, r.h), BODY, CREAM);
        ui.text_centered("Click or Space to skip", Rect::new(r.x, r.y + ui.s(17.0), r.w, r.h), TINY, TAN);
    }
}

fn end_turn(app: &mut Game, state: &mut AdventureState) {
    let Some(session) = &mut *app.session else { return };
    match flow::end_turn(session) {
        Ok(screen) => {
            cue(Sfx::EndTurn);
            state.sync(session);
            state.replan(session);
            *app.notice = None;
            go(app, screen);
        }
        Err(e) => {
            cue(Sfx::Error);
            *app.notice = Some(format::error_text(&session.content, &e));
        }
    }
}

/// Walks the selected hero to `to` and reacts to what happened.
fn make_move(app: &mut Game, state: &mut AdventureState, to: Tile) {
    let (Some(session), Some(hero)) = (&mut *app.session, state.selected) else { return };
    let events = match session.move_hero(hero, to) {
        Ok(events) => events,
        Err(e) => {
            cue(Sfx::Error);
            *app.notice = Some(format::error_text(&session.content, &e));
            return;
        }
    };
    let moved = events.iter().any(|e| matches!(e, AdventureEvent::Moved { .. } | AdventureEvent::Teleported { .. }));
    // Anything beyond walking ends the plan.
    let interrupted = events.iter().any(|e| {
        !matches!(
            e,
            AdventureEvent::Moved { .. } | AdventureEvent::OutOfMovement { .. }
        )
    });
    if moved {
        cue(Sfx::Step);
    }
    for event in &events {
        match event {
            AdventureEvent::PileCollected { .. }
            | AdventureEvent::ChestOpened { .. }
            | AdventureEvent::MineClaimed { .. }
            | AdventureEvent::MillCollected { .. } => cue(Sfx::Gold),
            AdventureEvent::HermitLesson { .. } | AdventureEvent::FontDrunk { .. } => cue(Sfx::Spell),
            AdventureEvent::SignRead { .. } => cue(Sfx::Page),
            AdventureEvent::ShrineVisited { .. } | AdventureEvent::Teleported { .. } => cue(Sfx::Spell),
            _ => {}
        }
        let met = matches!(event, AdventureEvent::Blocked { tile, .. } if meets(session, hero, *tile));
        if !met && matches!(event, AdventureEvent::Blocked { .. } | AdventureEvent::ShrineAlreadyVisited { .. })
            || (!moved && matches!(event, AdventureEvent::OutOfMovement { .. }))
        {
            cue(Sfx::Error);
        }
        match event {
            AdventureEvent::OutOfMovement { .. } if !moved => {
                *app.notice = Some("Not enough movement left for that step today.".into());
            }
            // Walking up to one of the player's own heroes: the two meet.
            AdventureEvent::Blocked { tile, .. } if meets(session, hero, *tile) => {
                state.meeting = session.world.hero_at(*tile).map(|h| super::meeting::Meeting::new(hero, h.id));
            }
            AdventureEvent::Blocked { .. } => *app.notice = Some("The way is blocked.".into()),
            AdventureEvent::ShrineAlreadyVisited { .. } => {
                *app.notice = Some("This hero has already visited that shrine.".into());
            }
            AdventureEvent::ObservatoryAlreadyUsed { .. } => {
                *app.notice = Some("You have already looked out from this observatory.".into());
            }
            AdventureEvent::WellspringDry { .. } => {
                *app.notice = Some("This hero has already drunk here this week.".into());
            }
            AdventureEvent::Embarked { .. } => {
                *app.notice = Some("Aboard. Boarding takes the rest of the day.".into());
            }
            AdventureEvent::Disembarked { .. } => {
                *app.notice = Some("Ashore, the boat left behind. Landing takes the rest of the day.".into());
            }
            AdventureEvent::RelicFound { .. } => cue(Sfx::Gold),
            AdventureEvent::ObservatoryUsed { .. } | AdventureEvent::WellspringDrawn { .. } => cue(Sfx::Spell),
            other => {
                if let Some(note) = super::landmarks::notice(session, other) {
                    *app.notice = Some(note);
                }
            }
        }
    }
    if session.is_human_turn() {
        state.site = SiteDialog::after(session, &events);
    }
    let position = session.world.hero(hero).map(|h| h.position);
    if interrupted || position == Some(to) {
        state.plan = None;
    }
    state.sync(session);
    state.replan(session);
    // A walk played back keeps its hero in view itself.
    if let Some(at) = position.filter(|_| app.settings.animation_speed.step_seconds().is_none()) {
        keep_in_view(session, state, at);
    }

    // A battle waits for the next frame: the walk to it is played back first, and the
    // player's own battles are briefed before they begin (see `frame`).
    let next = if session.battle.is_some() {
        None
    } else if let Some(winner) = flow::game_over(session) {
        Some(Screen::Victory(winner))
    } else if flow::needs_auto(session) {
        Some(flow::resume(session))
    } else {
        None
    };
    if let Some(screen) = next {
        go(app, screen);
    }
}

/// True when `hero` can meet the player's own hero on `tile`.
fn meets(session: &GameSession, hero: HeroId, tile: Tile) -> bool {
    session.world.hero_at(tile).is_some_and(|other| session.meet(hero, other.id).is_ok())
}

/// Recentres only when the hero has walked near the edge of what is shown, or on to the
/// other layer.
fn keep_in_view(session: &GameSession, state: &mut AdventureState, at: Tile) {
    if session.world.map.layer_of(at) != state.layer {
        state.look_at(session, at);
        return;
    }
    let camera = &mut state.camera;
    let px = camera.tile_px(layout_scale());
    let view = map_view(layout_scale());
    let r = camera.tile_rect(at, view, px);
    let under_chart = r.overlaps(&minimap_box());
    if under_chart || r.x < view.x + px || r.y < view.y + px || r.x + r.w > view.x + view.w - px || r.y + r.h > view.y + view.h - px {
        camera.center_on(at);
    }
}

fn map_view(scale: f32) -> Rect {
    let top = (STRIP_H * STRIP_COMPACT * scale).round();
    snap(Rect::new(0.0, top, screen_width() - (PANEL_W * COMPACT * scale).round(), screen_height() - top - LOG_H * scale))
}

/// Runs `draw` with the layout scale shrunk to `COMPACT`.
fn compact<R>(ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> R) -> R {
    compact_to(ui, COMPACT, draw)
}

/// Runs `draw` with the layout scale shrunk to `share`.
fn compact_to<R>(ui: &mut Ui, share: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let full = ui.scale;
    ui.scale = full * share;
    let result = draw(ui);
    ui.scale = full;
    result
}

/// The minimap's corner of the screen: the picture shaped like the map, with a margin,
/// standing on the bottom edge.
fn minimap_box() -> Rect {
    let scale = layout_scale();
    let (side, margin) = (MINIMAP_SIDE * scale, MINIMAP_MARGIN * scale);
    let aspect = MAP_ASPECT.with(std::cell::Cell::get).max(0.01);
    let inner = side - 2.0 * margin;
    let (w, h) = if aspect >= 1.0 { (inner, inner / aspect) } else { (inner * aspect, inner) };
    let h = h.max(LOG_H * scale - 2.0 * margin);
    snap(Rect::new(0.0, screen_height() - h - 2.0 * margin, w + 2.0 * margin, h + 2.0 * margin))
}

/// The chart of one layer.
fn minimap_of(session: &GameSession) -> Minimap {
    let (width, height) = (session.world.map.width, session.world.map.floor_height());
    MAP_ASPECT.with(|a| a.set(width.max(1) as f32 / height.max(1) as f32));
    let b = minimap_box();
    let inset = MINIMAP_MARGIN * layout_scale();
    let inner = Rect::new(b.x + inset, b.y + inset, b.w - 2.0 * inset, b.h - 2.0 * inset);
    Minimap::fit(inner, width, height)
}

/// How much of the map view the minimap's corner covers from below, in pixels.
fn covered(scale: f32) -> f32 {
    (minimap_box().h - LOG_H * scale).max(0.0)
}

/// The zoom buttons in the map's top-right corner: zoom in, then zoom out.
fn zoom_buttons(ui: &Ui, view: Rect) -> [Rect; 2] {
    let (side, gap) = (ui.s(28.0), ui.s(4.0));
    let x = view.right() - ui.s(18.0) - side;
    let y = view.y + ui.s(18.0);
    [snap(Rect::new(x, y, side, side)), snap(Rect::new(x, y + side + gap, side, side))]
}

/// The zoom buttons and the + and - keys. Clicks are taken before the map sees them.
fn zoom_input(ui: &mut Ui, state: &mut AdventureState, view: Rect) {
    let [zoom_in, zoom_out] = zoom_buttons(ui, view);
    if ui.take_click(sound_button(ui, view)) {
        cue(Sfx::Click);
        crate::audio::request_mute_toggle();
    }
    let pressed = |keys: [KeyCode; 3]| keys.into_iter().any(is_key_pressed);
    if ui.take_click(zoom_in) {
        cue(Sfx::Click);
        state.camera.zoom_by(1);
    } else if pressed([KeyCode::Equal, KeyCode::KpAdd, KeyCode::PageUp]) {
        state.camera.zoom_by(1);
    }
    if ui.take_click(zoom_out) {
        cue(Sfx::Click);
        state.camera.zoom_by(-1);
    } else if pressed([KeyCode::Minus, KeyCode::KpSubtract, KeyCode::PageDown]) {
        state.camera.zoom_by(-1);
    }
}

/// Drawn after the map, over it; their clicks were already handled by `zoom_input`.
fn draw_zoom_buttons(ui: &mut Ui, view: Rect) {
    let [zoom_in, zoom_out] = zoom_buttons(ui, view);
    ui.button(zoom_in, "+", true);
    ui.button(zoom_out, "-", true);
    ui.sound_button(sound_button(ui, view));
}

/// The mute button, under the zoom buttons.
fn sound_button(ui: &Ui, view: Rect) -> Rect {
    let [_, zoom_out] = zoom_buttons(ui, view);
    snap(Rect::new(zoom_out.x, zoom_out.bottom() + ui.s(12.0), zoom_out.w, zoom_out.h))
}

/// The button that turns between the surface and the underground, under the mute button.
fn layer_button(ui: &Ui, view: Rect) -> Rect {
    let sound = sound_button(ui, view);
    let wide = ui.s(84.0);
    snap(Rect::new(sound.right() - wide, sound.bottom() + ui.s(12.0), wide, sound.h))
}

/// The layer button and its key, B. Only maps with an underground have them.
fn layer_input(ui: &mut Ui, session: &GameSession, state: &mut AdventureState, view: Rect) {
    if session.world.map.layers() < 2 {
        return;
    }
    if ui.take_click(layer_button(ui, view)) || is_key_pressed(KeyCode::B) {
        cue(Sfx::Page);
        state.switch_layer(session);
    }
}

/// Names the layer the button turns to.
fn draw_layer_button(ui: &mut Ui, session: &GameSession, state: &AdventureState, view: Rect) {
    if session.world.map.layers() < 2 {
        return;
    }
    let label = if state.layer == realm_adventure::SURFACE { "Below" } else { "Surface" };
    ui.button(layer_button(ui, view), label, true);
}

/// Pressing or dragging on the minimap moves the camera there; `top` is the grid row the
/// charted layer begins at.
fn minimap_input(ui: &mut Ui, state: &mut AdventureState, map: Minimap, top: i32) {
    if ui.take_click(map.rect) {
        state.scrubbing = true;
    }
    // Its frame lies over the map: a press there is not a press on the map.
    ui.take_click(minimap_box());
    if state.scrubbing {
        let at = map.to_map(mouse_position().into());
        (state.camera.x, state.camera.y) = (at.x, at.y + top as f32);
        state.scrubbing = is_mouse_button_down(MouseButton::Left);
    }
}

/// A click on map tile `tile`.
fn click_tile(app: &mut Game, state: &mut AdventureState, tile: Tile) {
    let Some(session) = &*app.session else { return };
    let me = session.world.current_player;
    if !session.world.map.contains(tile) || !session.world.visible(me, tile) {
        state.plan = None;
        return;
    }
    if let Some(own) = session.world.hero_at(tile).filter(|h| h.owner == me) {
        // A hero beside the chosen one: they meet to trade. Any other is chosen instead.
        if let Some(hero) = state.selected.filter(|&h| meets(session, h, tile)) {
            state.meeting = Some(super::meeting::Meeting::new(hero, own.id));
            state.plan = None;
            cue(Sfx::Page);
            return;
        }
        // Clicking the chosen hero again reopens the lair or trading post it stands on.
        if state.selected == Some(own.id) {
            state.site = SiteDialog::for_hero(session, own.id);
        }
        state.selected = Some(own.id);
        state.plan = None;
        return;
    }
    if state.selected.is_none() {
        if let Some(town) = session.town_at(tile).filter(|t| t.owner == Some(me)) {
            go(app, Screen::Town(town.id));
        }
        return;
    }
    if state.plan.as_ref().is_some_and(|(to, _)| *to == tile) {
        make_move(app, state, tile);
    } else {
        state.plan_to(session, tile);
        if state.plan.is_none() {
            *app.notice = Some("There is no path there.".into());
            cue(Sfx::Error);
        }
    }
}

/// Width of the window border that scrolls the map, in layout units.
const EDGE_SCROLL: f32 = 22.0;

/// Scrolls and zooms; returns the tile clicked this frame, if any.
fn map_input(ui: &Ui, state: &mut AdventureState, view: Rect, px: f32, scroll: f32) -> Option<Tile> {
    let held = |a, b| is_key_down(a) || is_key_down(b);
    let mut direction = edge_scroll(mouse_position().into(), screen_width(), screen_height(), ui.s(EDGE_SCROLL));
    if held(KeyCode::A, KeyCode::Left) {
        direction.x -= 1.0;
    }
    if held(KeyCode::D, KeyCode::Right) {
        direction.x += 1.0;
    }
    if held(KeyCode::W, KeyCode::Up) {
        direction.y -= 1.0;
    }
    if is_key_down(KeyCode::Down) {
        direction.y += 1.0;
    }
    let step = ui.s(SCROLL_SPEED * scroll) * get_frame_time().min(0.1);
    state.camera.pan(direction.clamp(Vec2::splat(-1.0), Vec2::splat(1.0)) * step, px);

    let over_map = view.contains(ui.mouse) && !minimap_box().contains(ui.mouse);
    if over_map {
        let wheel = mouse_wheel().1;
        if wheel != 0.0 && get_time() - state.zoomed_at >= ZOOM_REPEAT {
            state.camera.zoom_by(wheel.signum() as i32);
            state.zoomed_at = get_time();
        }
        if ui.click {
            state.drag.press(ui.mouse);
        }
    }
    if is_mouse_button_down(MouseButton::Left) {
        // The real pointer: `ui.mouse` is masked while it crosses the notice banner.
        let moved = state.drag.update(mouse_position().into());
        state.camera.pan(-moved, px);
    }
    let released = is_mouse_button_released(MouseButton::Left)
        // A release outside the window may never be reported.
        || !is_mouse_button_down(MouseButton::Left);
    if released && state.drag.release() && over_map {
        return Some(state.camera.tile_at(ui.mouse, view, px));
    }
    None
}

/// Something standing on the map, drawn in order of how low its foot is on screen.
enum Standing<'a> {
    Prop(Rect, map_draw::Prop),
    Town(Rect, &'a Town),
    Object(Tile, Rect, &'a MapObject),
    Hero(Rect, &'a Hero),
}

fn draw_map(ui: &Ui, session: &GameSession, state: &mut AdventureState, view: Rect, px: f32) {
    let world = &session.world;
    let me = world.current_player;
    let (columns, rows) = state.camera.visible_tiles(view, px, world.map.width, world.map.height);
    // Two tiles beyond the view, for pictures that reach over their neighbours; never into
    // the other layer.
    let layer = world.map.layer_rows(state.layer);
    let columns = columns.start - 2..columns.end + 2;
    let rows = (rows.start - 1).max(layer.start)..(rows.end + 2).min(layer.end);
    let tiles = || {
        let columns = columns.clone();
        rows.clone().flat_map(move |y| columns.clone().map(move |x| Tile::new(x, y)))
    };
    let seen = |t: Tile| world.map.contains(t) && layer.contains(&t.y) && world.visible(me, t);
    let camera = state.camera;
    let rect = |tile| camera.tile_rect(tile, view, px);
    let time = get_time() as f32;

    draw_rectangle(view.x, view.y, view.w, view.h, fog::MIST);
    let explored: Vec<_> = tiles().filter(|&t| seen(t)).map(|t| (t, rect(t))).collect();
    terrain::ground(ui.art, &mut state.ground, &world.map, &explored, time);

    let selected = state.selected.and_then(|id| world.hero(id));
    let plan = state.plan.as_ref().zip(selected);
    if let Some(((_, path), hero)) = plan {
        let today = route::today_steps(&world.map, hero.position, &path.tiles, hero.movement);
        let mut from = hero.position;
        for (i, (&tile, today)) in path.tiles.iter().zip(today).enumerate() {
            // No prints under the flag, on the other layer, or across a Deepway.
            let onward = (tile.x - from.x).abs().max((tile.y - from.y).abs()) == 1;
            if i + 1 < path.tiles.len() && onward && layer.contains(&tile.y) {
                let heading = vec2((tile.x - from.x) as f32, (tile.y - from.y) as f32);
                map_draw::footsteps(rect(tile), heading, today);
            }
            from = tile;
        }
    }

    // How low on screen each thing stands, in tiles.
    let mut standing: Vec<(f32, Standing)> = Vec::new();
    for &(tile, r) in &explored {
        let y = tile.y as f32;
        match world.objects.get(&tile) {
            Some(MapObject::Town(id)) => {
                if let Some(town) = session.town(*id) {
                    standing.push((y + 0.98, Standing::Town(r, town)));
                }
            }
            Some(object) => standing.push((y + 0.92, Standing::Object(tile, r, object))),
            // Trees and peaks, except where something else stands.
            None => {
                let mut props = map_draw::scenery(&world.map, tile);
                let above = Tile::new(tile.x, tile.y - 1);
                let taken = |t: Tile| seen(t) && (world.objects.contains_key(&t) || world.hero_at(t).is_some());
                if (-1..=1).any(|dy| (-1..=1).any(|dx| taken(Tile::new(tile.x + dx, tile.y + dy)))) {
                    props = map_draw::give_room(props);
                }
                if taken(above) {
                    props = map_draw::clear_view(props);
                }
                for prop in props {
                    standing.push((y + prop.foot.y, Standing::Prop(r, prop)));
                }
            }
        }
    }
    // A hero in a town stands to the lower right so that both can be seen.
    let place = |tile: Tile| {
        let r = rect(tile);
        let y = tile.y as f32 + 0.93;
        if matches!(world.objects.get(&tile), Some(MapObject::Town(_))) {
            (r.offset(vec2(r.w * 0.66, r.h * 0.40).round()), y + 0.40)
        } else {
            (r, y)
        }
    };
    for hero in &world.heroes {
        // One whose walk is being played back stands somewhere along it.
        let shown = state.replay.shown(hero.id);
        if !seen(shown.map_or(hero.position, Shown::tile)) {
            continue;
        }
        let (r, y) = match shown {
            Some(Shown { from, to, share }) => {
                let ((a, ya), (b, yb)) = (place(from), place(to));
                let at = a.point().lerp(b.point(), share).round();
                (Rect::new(at.x, at.y, a.w, a.h), ya + (yb - ya) * share)
            }
            None => place(hero.position),
        };
        standing.push((y, Standing::Hero(r, hero)));
    }
    standing.sort_by(|a, b| a.0.total_cmp(&b.0));
    // All scenery shadows lie on the ground, so they are laid together first.
    for (_, thing) in &standing {
        if let Standing::Prop(r, prop) = thing {
            map_draw::prop_shadow(ui, *r, prop);
        }
    }
    for (_, thing) in &standing {
        match thing {
            Standing::Prop(r, prop) => map_draw::prop(ui, *r, prop),
            Standing::Town(r, town) => map_draw::town(ui, *r, &town.faction, town.owner, time),
            Standing::Object(tile, r, object) => map_draw::object(ui, *tile, *r, object, time),
            Standing::Hero(r, hero) => {
                let token = map_draw::HeroToken {
                    def: &hero.def,
                    faction: paint::hero_faction(&session.content, &hero.def),
                    owner: hero.owner,
                    selected: state.selected == Some(hero.id),
                    // Judged where it is drawn, which during a played-back walk is on the way.
                    afloat: world.map.is_water(state.replay.shown(hero.id).map_or(hero.position, Shown::tile)),
                    phase: hero.id.0 as f32 * 1.7,
                };
                map_draw::hero(ui, *r, token, time);
            }
        }
    }
    // Neutral guards show a size word, unless one of our heroes scouts well enough to count.
    let exact = super::guard_size::viewer_counts(&world.heroes, me);
    for &(tile, r) in &explored {
        if let Some((_, count)) = world.objects.get(&tile).and_then(MapObject::neutral) {
            map_draw::guard_count(ui, r, &super::guard_size::plaque(count, exact));
        }
    }
    // The day's light over the whole map, below the mist and the panels. It does not reach
    // underground.
    if state.layer == realm_adventure::SURFACE {
        super::ambience::tint_map(view, world.date);
    }
}

/// The mist over the unexplored, and the flag at the end of the planned walk.
fn draw_veil(ui: &Ui, session: &GameSession, state: &mut AdventureState, view: Rect, px: f32) {
    let world = &session.world;
    state.fog.draw(world, state.layer, state.camera.origin(view, px), px);
    let selected = state.selected.and_then(|id| world.hero(id));
    if let Some(((to, path), hero)) = state.plan.as_ref().zip(selected) {
        let today = route::today_steps(&world.map, hero.position, &path.tiles, hero.movement);
        if state.shows(session, *to) {
            let r = state.camera.tile_rect(*to, view, px);
            map_draw::destination(r, today.last().copied().unwrap_or(false), get_time() as f32);
        }
        let camera = state.camera;
        let shows = |t| state.shows(session, t);
        hero_orders::route_marks(ui, hero, path, *to, session, view, |t| shows(t).then(|| camera.tile_rect(t, view, px)));
    }
}

fn owner_text(session: &GameSession, owner: Option<PlayerId>) -> String {
    owner
        .and_then(|id| session.world.player(id))
        .map_or_else(|| "Unclaimed".to_string(), |p| format!("Held by {}", p.name))
}

/// What the pointer would say about an explored tile.
fn describe(session: &GameSession, tile: Tile, selected: Option<&Hero>) -> Vec<String> {
    let world = &session.world;
    if let Some(hero) = world.hero_at(tile) {
        return vec![session.hero_name(hero.id), owner_text(session, Some(hero.owner))];
    }
    let Some(object) = world.objects.get(&tile) else { return Vec::new() };
    match object {
        MapObject::Town(id) => session
            .town(*id)
            .map(|t| vec![t.name.clone(), owner_text(session, t.owner)])
            .unwrap_or_default(),
        MapObject::Mine { kind, owner } => {
            vec![format!("{} mine", format::resource_name(*kind)), owner_text(session, *owner)]
        }
        MapObject::Pile { kind, amount } => vec![format!("{amount} {}", format::resource_name(*kind))],
        MapObject::Chest { gold } => {
            vec!["Treasure chest".to_string(), format!("{gold} gold, or {} experience", GameSession::chest_experience(*gold))]
        }
        MapObject::Shrine { attribute, amount } => {
            vec![format!("Shrine of {attribute:?}"), format!("+{amount} {attribute:?}, once per hero")]
        }
        MapObject::Portal { .. } => vec!["Portal".to_string()],
        MapObject::Deepway { to } => {
            let way = if world.map.layer_of(*to) == realm_adventure::UNDERGROUND { "Leads below" } else { "Leads to the surface" };
            vec!["Deepway".to_string(), way.to_string()]
        }
        MapObject::Boat => vec!["Boat".to_string(), "Walk onto it from the shore to board".to_string()],
        other => {
            let mut lines = sites::describe(session, other, selected);
            // A scenario's guardian looks like any guard: say which it is.
            if let Some(name) = session.guardian_at(tile) {
                lines.insert(0, format!("{name}, the guardian you seek"));
            }
            lines
        }
    }
}

/// Offers the inspection card of whatever stands on the explored tile under the pointer.
fn map_inspect(ui: &Ui, session: &GameSession, state: &AdventureState, view: Rect, px: f32) {
    if !super::inspect::held() || minimap_box().contains(ui.mouse) {
        return;
    }
    super::inspect::offer(ui, view, || {
        let tile = state.camera.tile_at(ui.mouse, view, px);
        let world = &session.world;
        if !state.shows(session, tile) || !world.visible(world.current_player, tile) {
            return None;
        }
        let selected = state.selected.and_then(|id| world.hero(id));
        super::cards::map_tile(session, tile, selected)
    });
}

fn map_tooltip(ui: &Ui, session: &GameSession, state: &AdventureState, view: Rect, px: f32) {
    if !view.contains(ui.mouse) || minimap_box().contains(ui.mouse) || ui.down {
        return;
    }
    let tile = state.camera.tile_at(ui.mouse, view, px);
    if state.shows(session, tile) && session.world.visible(session.world.current_player, tile) {
        let selected = state.selected.and_then(|id| session.world.hero(id));
        ui.tooltip(&describe(session, tile, selected), view);
    }
}

/// The strip, the minimap and the chronicle around the map.
fn draw_surround(ui: &mut Ui, session: &GameSession, state: &mut AdventureState, view: Rect, px: f32) {
    // The woodwork casts a soft shadow onto the map.
    let lip = ui.s(18.0);
    let (dark, clear) = (Color::new(0.0, 0.0, 0.0, 0.55), Color::new(0.0, 0.0, 0.0, 0.0));
    style::gradient(Rect::new(view.x, view.y, view.w, lip), dark, clear);
    style::gradient(Rect::new(view.x, view.bottom() - lip, view.w, lip), clear, dark);
    style::gradient_across(Rect::new(view.right() - lip, view.y, lip, view.h), clear, dark);
    style::gradient_across(Rect::new(view.x, view.y, lip, view.h), dark, clear);

    let player = session.current_player();
    let date = session.world.date;
    let title = format!("{}  -  Week {}, Day {}", player.name, date.week(), date.day_of_week());
    let strip = snap(Rect::new(0.0, 0.0, screen_width(), view.y));
    compact_to(ui, STRIP_COMPACT, |ui| resource_strip(ui, strip, player.id, &title, &player.resources));

    let chart = minimap_box();
    let band = ui.s(LOG_H);
    chronicle(ui, session, snap(Rect::new(chart.right(), screen_height() - band, view.w - chart.w, band)));

    let map = minimap_of(session);
    let rim = ui.s(2.0);
    let well = Rect::new(map.rect.x - rim, map.rect.y - rim, map.rect.w + 2.0 * rim, map.rect.h + 2.0 * rim);
    style::drop_shadow(well, ui.s(6.0), ui.s(8.0), 0.55);
    draw_rectangle(well.x, well.y, well.w, well.h, fog::MIST);
    state.overview.draw(session, state.layer, map, ui.s(3.4));
    // What the camera shows, in a bright outline over a dark one.
    let top = session.world.map.layer_rows(state.layer).start;
    let centre = vec2(state.camera.x, state.camera.y - top as f32);
    let shown = map.view_box(centre, view.size() / px);
    draw_rectangle_lines(shown.x, shown.y, shown.w, shown.h, ui.s(5.0), style::faded(style::OUTLINE, 0.75));
    draw_rectangle_lines(shown.x, shown.y, shown.w, shown.h, ui.s(2.4), CREAM);
    draw_rectangle_lines(well.x, well.y, well.w, well.h, ui.s(1.5), style::faded(style::OUTLINE, 0.9));
    dawn::status(ui, session, view);
}

/// The latest happenings; the controls are in a tooltip on "Keys" at the right.
fn chronicle(ui: &Ui, session: &GameSession, r: Rect) {
    ui.panel(r);
    const HINTS: [&str; 6] = [
        "Click a tile to plan, again to march",
        "Drag, arrows or edges scroll; wheel zooms",
        "Tab next hero, Z sleep, U undo a walk",
        "H or the portrait opens the hero screen",
        "E ends the turn, S saves, R realm, M mute",
        "B turns between the surface and below",
    ];
    let middle = r.y + r.h / 2.0;
    ui.heading("Chronicle", r.x + ui.s(18.0), middle + ui.s(7.0), BODY - 3.0, ui.s(104.0));
    let keys_w = ui.width_of("Keys (?)", TINY) + ui.s(20.0);
    let keys = Rect::new(r.right() - keys_w - ui.s(12.0), middle - ui.s(12.0), keys_w, ui.s(24.0));
    let page = Rect::new(r.x + ui.s(122.0), r.y + ui.s(5.0), keys.x - r.x - ui.s(122.0 + 12.0), r.h - ui.s(10.0));
    ui.row(page);
    // The newest entry on its own line; older ones share the line below, fainter.
    let lines = &session.log[session.log.len().saturating_sub(LOG_LINES)..];
    let width = page.w - ui.s(24.0);
    if let Some((newest, older)) = lines.split_last() {
        ui.text_fit(newest, page.x + ui.s(12.0), page.y + ui.s(17.0), super::SMALL, CREAM, width);
        let earlier: Vec<&str> = older.iter().rev().map(String::as_str).collect();
        ui.text_fit(&earlier.join("   ·   "), page.x + ui.s(12.0), page.y + ui.s(34.0), TINY, style::faded(TAN, 0.8), width);
    }
    let hovered = ui.hovered(keys);
    ui.text_centered("Keys (?)", keys, TINY, if hovered { CREAM } else { style::faded(TAN, 0.85) });
    if hovered {
        let lines: Vec<String> = HINTS.iter().map(|h| (*h).to_string()).collect();
        // Above the band and clear of the side panel, which is drawn after it.
        ui.tooltip(&lines, Rect::new(r.x, 0.0, r.w, r.y - ui.s(6.0)));
    }
}

/// The map and its side panel, drawn still and unanswered: the backdrop of the overviews.
fn map_at_rest(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) {
    let pointer = ui.shield();
    let view = map_view(ui.scale);
    let px = state.camera.tile_px(ui.scale);
    draw_map(ui, session, state, view, px);
    draw_veil(ui, session, state, view, px);
    draw_surround(ui, session, state, view, px);
    compact(ui, |ui| adventure_panel::draw(ui, session, state, Rect::new(view.w, view.y, screen_width() - view.w, screen_height() - view.y)));
    ui.unshield(pointer);
}

/// The map at rest with the realm overview over it.
fn survey_realm(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) {
    map_at_rest(ui, session, state);
    match realm::overview(ui, session) {
        Some(RealmAction::Close) => {}
        Some(RealmAction::Show(tile, hero)) => match hero {
            Some(id) => state.select(session, id),
            None => state.look_at(session, tile),
        },
        None => return,
    }
    state.surveying = false;
    cue(Sfx::Page);
}

/// The map at rest with the Whisper Ledger over it.
fn survey_ledger(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) {
    map_at_rest(ui, session, state);
    let Some(ledger) = session.ledger(session.current_player().id) else {
        state.ledgering = false;
        return;
    };
    if ledger::overview(ui, &ledger) {
        state.ledgering = false;
        cue(Sfx::Page);
    }
}

/// The map at rest with the chosen hero's spellbook over it. Nothing beneath answers, and
/// neither do the map's keys. Map spells are cast from here; one that leads to a town of the
/// player's choosing asks which first.
fn read_spellbook(ui: &mut Ui, session: &mut GameSession, state: &mut AdventureState, notice: &mut Option<String>) {
    still_map(ui, session, state);
    let Some(hero) = state.selected.and_then(|id| session.world.hero(id)).cloned() else {
        state.reading = false;
        state.picking = None;
        return;
    };
    let wanted = match state.picking.clone() {
        Some(id) => {
            let Some(spell) = session.content.spell(&id).cloned() else {
                state.picking = None;
                return;
            };
            match spells::town_picker(ui, session, &hero, &spell) {
                Some(spells::PickAction::Back) => {
                    state.picking = None;
                    cue(Sfx::Page);
                    return;
                }
                Some(spells::PickAction::Go(town)) => Some((id, Some(town))),
                None => return,
            }
        }
        None => match spells::spellbook(ui, session, &hero) {
            Some(spells::BookAction::Close) => {
                state.reading = false;
                cue(Sfx::Page);
                return;
            }
            Some(spells::BookAction::Refused(why)) => {
                *notice = Some(why);
                return;
            }
            Some(spells::BookAction::Cast(id)) => {
                let chosen = session.content.spell(&id).and_then(|s| s.map_effect());
                let choose = matches!(chosen, Some(realm_core::MapEffect::Homeward { chosen: true }));
                if choose && session.homeward_towns(hero.id).len() > 1 {
                    state.picking = Some(id);
                    cue(Sfx::Page);
                    return;
                }
                Some((id, None))
            }
            None => return,
        },
    };
    let Some((id, town)) = wanted else { return };
    let Some(spell) = session.content.spell(&id).cloned() else { return };
    match session.cast_adventure_spell(hero.id, &id, town) {
        Ok(cast) => {
            *notice = Some(spells::cast_news(session, &spell, cast));
            state.reading = false;
            state.picking = None;
            // Show what the spell did: the hero where it now stands, its new reach.
            state.select(session, hero.id);
            cue(Sfx::Spell);
        }
        Err(e) => {
            *notice = Some(spells::refusal_text(&e, &spell));
            state.picking = None;
        }
    }
}

/// Draws the map at rest under a dialog: nothing beneath answers.
fn still_map(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) {
    let pointer = ui.shield();
    let view = map_view(ui.scale);
    let px = state.camera.tile_px(ui.scale);
    draw_map(ui, session, state, view, px);
    draw_veil(ui, session, state, view, px);
    draw_surround(ui, session, state, view, px);
    compact(ui, |ui| adventure_panel::draw(ui, session, state, Rect::new(view.w, view.y, screen_width() - view.w, screen_height() - view.y)));
    ui.unshield(pointer);
}

/// An opened chest: keep the gold, or share it out for experience.
fn open_chest(ui: &mut Ui, session: &mut GameSession, state: &mut AdventureState, hero: realm_core::HeroId) {
    still_map(ui, session, state);
    let Some(h) = session.world.hero(hero) else { return };
    let gold = h.chest.unwrap_or(0);
    let experience = GameSession::chest_experience(gold);
    let name = session.hero_name(hero);
    let first = name.split_whitespace().next().unwrap_or(&name).to_string();
    let cards = [
        choice::Card {
            title: "Keep the gold",
            lines: vec![format!("+{gold} gold for the treasury.")],
            key: KeyCode::Key1,
            key_name: "1",
        },
        choice::Card {
            title: "Share it out",
            lines: vec![format!("+{experience} experience for {first}."), "Gold won goodwill and lessons.".into()],
            key: KeyCode::Key2,
            key_name: "2",
        },
    ];
    let def = h.def.clone();
    let picked = choice::two_cards(ui, Some(&def), "A treasure chest", &format!("{first} pries open a chest holding {gold} gold."), cards);
    if let Some(i) = picked {
        if session.open_chest(hero, i == 0).is_ok() {
            cue(if i == 0 { Sfx::Gold } else { Sfx::Spell });
        }
    }
}

/// The briefing before a battle the player started; returns whether to play it out quickly.
fn brief(ui: &mut Ui, session: &GameSession, state: &mut AdventureState) -> Option<bool> {
    still_map(ui, session, state);
    let pending = session.battle.as_ref()?;
    let name = session.hero_name(pending.attacker);
    let first = name.split_whitespace().next().unwrap_or(&name).to_string();
    let foe = match pending.opponent {
        realm_game::Opponent::Guard(_) => "the guards".to_string(),
        realm_game::Opponent::Hero(id) => session.hero_name(id),
        realm_game::Opponent::Town(id) => session.town(id).map_or("the town".into(), |t| t.name.split(" (").next().unwrap_or(&t.name).to_string()),
    };
    let forecast = state.briefing.as_ref();
    let mut lines = Vec::new();
    match forecast {
        Some(f) if f.attacker_won => {
            lines.push("Expected: victory.".to_string());
            if f.losses.is_empty() {
                lines.push("No losses.".into());
            } else {
                let lost: Vec<String> = f
                    .losses
                    .iter()
                    .map(|(unit, n)| format!("{n} {}", session.content.unit(unit).map_or(unit.to_string(), |u| u.name.clone())))
                    .collect();
                lines.push(format!("Losses: {}", lost.join(", ")));
            }
            lines.push(format!("+{} experience", f.experience));
        }
        Some(_) => {
            lines.push("Expected: defeat.".into());
            lines.push("Fight it yourself, or retreat.".into());
        }
        None => lines.push("Played out by the computer.".into()),
    }
    let cards = [
        choice::Card { title: "Fight", lines: vec!["Command every move".into(), "on the battlefield.".into()], key: KeyCode::F, key_name: "F" },
        choice::Card { title: "Quick battle", lines, key: KeyCode::Q, key_name: "Q" },
    ];
    let def = session.world.hero(pending.attacker).map(|h| h.def.clone());
    let picked = choice::two_cards(ui, def.as_ref(), &format!("{first} meets {foe}"), "Fight the battle, or let it play out and see the result.", cards);
    if is_key_pressed(KeyCode::Enter) {
        return Some(false);
    }
    picked.map(|i| i == 1)
}

/// The map at rest with a hero's level-up choice over it.
fn choose_skill(ui: &mut Ui, session: &mut GameSession, state: &mut AdventureState, hero: realm_core::HeroId) {
    let pointer = ui.shield();
    let view = map_view(ui.scale);
    let px = state.camera.tile_px(ui.scale);
    draw_map(ui, session, state, view, px);
    draw_veil(ui, session, state, view, px);
    draw_surround(ui, session, state, view, px);
    compact(ui, |ui| adventure_panel::draw(ui, session, state, Rect::new(view.w, view.y, screen_width() - view.w, screen_height() - view.y)));
    ui.unshield(pointer);
    let Some(h) = session.world.hero(hero) else { return };
    let name = session.hero_name(hero);
    let class = session.hero_class(hero).title;
    if let Some(kind) = levelup::choice(ui, h, &name, &class) {
        if session.choose_skill(hero, kind).is_ok() {
            state.select(session, hero);
            cue(Sfx::Spell);
        }
    }
}

pub fn frame(app: &mut Game, state: &mut AdventureState, ui: &mut Ui) {
    let Some(session) = &mut *app.session else {
        go(app, Screen::MainMenu);
        return;
    };
    // The walks just made are shown before anything that follows from them.
    take_walks(session, state, app.settings);
    if state.replay.active() {
        state.sync(session);
        play_walks(ui, session, state);
        return;
    }
    if session.battle.is_some() {
        // A battle the player started is briefed first: fight it, or let it play out.
        // Not against another human, who gets no say in a quick battle.
        let mine = session.battle.as_ref().is_some_and(|b| b.human[0] && !b.human[1]) && session.is_human_turn();
        if mine && !*app.quick_battle {
            state.sync(session);
            if state.briefing.is_none() {
                state.briefing = session.forecast();
            }
            match brief(ui, session, state) {
                Some(quick) => {
                    *app.quick_battle = quick;
                    state.briefing = None;
                }
                None => return,
            }
        }
        state.briefing = None;
        go(app, Screen::Battle);
        return;
    }
    if let Some(winner) = flow::game_over(session) {
        go(app, Screen::Victory(winner));
        return;
    }
    // A computer's turn interrupted by a battle (or one it moves first in) resumes here,
    // before anything is drawn, so its map is never shown.
    if flow::needs_auto(session) {
        let screen = flow::resume(session);
        if screen != Screen::Adventure || flow::needs_auto(session) {
            ui.display("The other rulers are moving...", ui.frame_rect(0.0, 420.0, 1440.0, 60.0), HEADING, CREAM);
            go(app, screen);
            return;
        }
    }
    state.sync(session);
    autosave(app, state);
    if let Some(menu) = state.game_menu {
        game_menu(app, state, ui, menu);
        return;
    }
    let Some(session) = &mut *app.session else { return };

    if state.reading {
        read_spellbook(ui, session, state, app.notice);
        return;
    }
    if state.surveying {
        survey_realm(ui, session, state);
        return;
    }
    if state.ledgering {
        survey_ledger(ui, session, state);
        return;
    }
    // A new week's event, then what happened since the last turn.
    if session.week_news().is_some() {
        still_map(ui, session, state);
        if dawn::week_news(ui, session) {
            session.dismiss_week_news();
            cue(Sfx::Page);
        }
        return;
    }
    if session.is_human_turn() && session.turn_summary().is_some() {
        still_map(ui, session, state);
        if let Some(for_good) = dawn::summary(ui, session, &mut state.hide_summaries) {
            session.dismiss_summary(for_good);
            cue(Sfx::Page);
        }
        return;
    }
    let me = session.current_player().id;
    let chest = session.world.heroes.iter().find(|h| h.owner == me && h.chest.is_some()).map(|h| h.id);
    if let Some(hero) = chest.filter(|_| session.is_human_turn()) {
        open_chest(ui, session, state, hero);
        return;
    }
    if sites::take_open_soon() {
        state.site = state.selected.and_then(|hero| SiteDialog::for_hero(session, hero));
    }
    if session.guard_offer.is_some() && session.is_human_turn() {
        still_map(ui, session, state);
        if let Some(note) = sites::join_offer(ui, session) {
            *app.notice = Some(note);
        }
        return;
    }
    if let Some(mut open) = state.site.take().filter(|_| session.is_human_turn()) {
        still_map(ui, session, state);
        let (stays, note) = sites::dialog(ui, session, &mut open);
        if stays {
            state.site = Some(open);
        }
        if note.is_some() {
            *app.notice = note;
        }
        return;
    }
    if let Some(mut meeting) = state.meeting.filter(|_| session.is_human_turn()) {
        still_map(ui, session, state);
        let (close, notice) = super::meeting::draw(ui, session, &mut meeting);
        state.meeting = (!close).then_some(meeting);
        if notice.is_some() {
            *app.notice = notice;
        }
        return;
    }
    if let Some(mut open) = state.hero_screen.filter(|_| session.is_human_turn()) {
        still_map(ui, session, state);
        let (close, notice) = super::hero_screen::draw(ui, session, &mut open);
        state.hero_screen = (!close).then_some(open);
        if notice.is_some() {
            *app.notice = notice;
        }
        return;
    }
    let waiting = session.world.heroes.iter().find(|h| h.owner == me && !h.skill_offers.is_empty()).map(|h| h.id);
    if let Some(hero) = waiting.filter(|_| session.is_human_turn()) {
        choose_skill(ui, session, state, hero);
        return;
    }
    let view = map_view(ui.scale);
    let top = session.world.map.layer_rows(state.layer).start;
    minimap_input(ui, state, minimap_of(session), top);
    zoom_input(ui, state, view);
    layer_input(ui, session, state, view);
    let scroll = app.settings.scroll_speed.factor();
    let clicked = map_input(ui, state, view, state.camera.tile_px(ui.scale), scroll);
    let px = state.camera.tile_px(ui.scale);
    state.clamp_camera(session, view, ui.scale);
    let clicked = clicked.filter(|&tile| state.shows(session, tile));
    draw_map(ui, session, state, view, px);
    draw_veil(ui, session, state, view, px);
    draw_surround(ui, session, state, view, px);
    map_tooltip(ui, session, state, view, px);
    map_inspect(ui, session, state, view, px);
    draw_zoom_buttons(ui, view);
    draw_layer_button(ui, session, state, view);
    let action = compact(ui, |ui| adventure_panel::draw(ui, session, state, Rect::new(view.w, view.y, screen_width() - view.w, screen_height() - view.y)));

    let (save_held, save_tapped) = state.save_key.update(is_key_down(KeyCode::S), get_frame_time());
    if save_held {
        state.camera.pan(vec2(0.0, ui.s(SCROLL_SPEED * scroll) * get_frame_time().min(0.1)), px);
    }

    let action = action.or_else(|| {
        if is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            Some(PanelAction::EndTurn)
        } else if is_key_pressed(KeyCode::H) {
            Some(PanelAction::HeroScreen)
        } else if is_key_pressed(KeyCode::R) {
            Some(PanelAction::Realm)
        } else if is_key_pressed(KeyCode::L) && session.rumor_halls(session.current_player().id) > 0 {
            Some(PanelAction::Ledger)
        } else if save_tapped {
            Some(PanelAction::Save)
        } else if is_key_pressed(KeyCode::Escape) {
            Some(PanelAction::Menu)
        } else {
            hero_orders::keys()
        }
    });
    if action.is_some_and(|a| a != PanelAction::EndTurn) || clicked.is_some() {
        state.asked_end = false;
    }
    match action {
        Some(PanelAction::EndTurn) => match hero_orders::end_turn_question(session, state.asked_end) {
            Some(question) => {
                state.asked_end = true;
                cue(Sfx::Page);
                *app.notice = Some(question);
            }
            None => {
                state.asked_end = false;
                end_turn(app, state);
            }
        },
        Some(order @ (PanelAction::NextHero { .. } | PanelAction::Sleep | PanelAction::Undo)) => {
            if let Some(text) = hero_orders::order(session, state, order) {
                *app.notice = Some(text);
            }
            state.replan(session);
        }
        Some(PanelAction::Save) => save_game(app),
        Some(PanelAction::OpenTown(id)) => go(app, Screen::Town(id)),
        Some(PanelAction::Realm) => {
            state.surveying = true;
            cue(Sfx::Page);
        }
        Some(PanelAction::Ledger) => {
            state.ledgering = true;
            cue(Sfx::Page);
        }
        Some(PanelAction::HeroScreen) => {
            state.hero_screen = state.selected.map(HeroScreen::new);
            cue(Sfx::Page);
        }
        Some(PanelAction::Spellbook) => {
            state.reading = true;
            cue(Sfx::Page);
        }
        Some(PanelAction::Menu) => {
            state.game_menu = Some(GameMenu::default());
            cue(Sfx::Page);
        }
        None => {
            if let Some(tile) = clicked {
                click_tile(app, state, tile);
            }
        }
    }
}

/// Begins the running game again from its first day: the same players and map or scenario,
/// at the same difficulty and for the same goal.
fn restart(app: &mut Game, state: &mut AdventureState) {
    let Some(origin) = app.session.as_ref().and_then(|s| s.origin()).cloned() else { return };
    let Some(content) = super::load_content(app) else { return };
    match GameSession::from_origin(content, &origin) {
        Ok(session) => {
            *state = AdventureState::default();
            let screen = flow::entry_screen(&session);
            *app.session = Some(session);
            *app.notice = None;
            go(app, screen);
        }
        Err(e) => *app.notice = Some(format!("Could not restart: {e}")),
    }
}

/// The in-game menu over the map at rest: back to the map, save, the settings, restart, or
/// leave for the title screen. The last two are pressed twice, as unsaved progress is lost.
fn game_menu(app: &mut Game, state: &mut AdventureState, ui: &mut Ui, mut menu: GameMenu) {
    let Some(session) = &*app.session else { return };
    still_map(ui, session, state);
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.03, 0.02, 0.02, 0.55));
    if menu.settings {
        if super::settings_screen::panel(ui, app.settings) {
            menu.settings = false;
            cue(Sfx::Page);
        }
        state.game_menu = Some(menu);
        return;
    }
    let day = session.world.date;
    // Games saved before their beginning was kept cannot be restarted.
    let restartable = session.origin().is_some();
    let rows = 4.0 + f32::from(u8::from(restartable));
    let note = if menu.asking.is_some() { 34.0 } else { 0.0 };
    ui.panel(ui.frame_rect(560.0, 230.0, 320.0, 110.0 + rows * 54.0 + note));
    ui.display("Menu", ui.frame_rect(560.0, 246.0, 320.0, 48.0), HEADING + 6.0, style::GOLD);
    let when = format!("Week {}, Day {}", day.week(), day.day_of_week());
    ui.text_centered(&when, ui.frame_rect(560.0, 294.0, 320.0, 24.0), TINY + 1.0, TAN);
    let button = |ui: &Ui, row: f32| ui.frame_rect(600.0, 332.0 + row * 54.0, 240.0, 42.0);
    let back = ui.button(button(ui, 0.0), "Return to the Map", true);
    if ui.button(button(ui, 1.0), "Save Game", true) {
        menu.asking = None;
        save_game(app);
    }
    if ui.button(button(ui, 2.0), "Settings", true) {
        menu.asking = None;
        menu.settings = true;
    }
    if restartable {
        let r = button(ui, 3.0);
        let asked = menu.asking == Some(Asking::Restart);
        if ui.button(r, if asked { "Restart from day 1?" } else { "Restart" }, true) {
            if asked {
                restart(app, state);
                return;
            }
            menu.asking = Some(Asking::Restart);
        }
        if menu.asking == Some(Asking::Restart) {
            style::gold_edge(r, ui.line(1.6));
        }
    }
    let leave = button(ui, rows - 1.0);
    let asked = menu.asking == Some(Asking::Leave);
    if ui.button(leave, if asked { "Leave without saving?" } else { "Main Menu" }, true) {
        if asked {
            *app.session = None;
            *app.notice = None;
            state.game_menu = None;
            go(app, Screen::MainMenu);
            return;
        }
        menu.asking = Some(Asking::Leave);
    }
    if menu.asking == Some(Asking::Leave) {
        style::gold_edge(leave, ui.line(1.6));
    }
    if menu.asking.is_some() {
        let r = ui.frame_rect(560.0, 328.0 + rows * 54.0, 320.0, 24.0);
        ui.text_centered("Progress since the last save will be lost.", r, TINY, style::BAD);
    }
    state.game_menu = if back || is_key_pressed(KeyCode::Escape) { None } else { Some(menu) };
    if state.game_menu.is_none() {
        cue(Sfx::Page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::flow::tests::session;
    use realm_adventure::{SURFACE, UNDERGROUND};
    use realm_core::Controller;

    #[test]
    fn the_view_turns_between_layers_and_follows_the_chosen_hero() {
        let mut s = session(&[Controller::Human, Controller::Computer]);
        s.world.map.add_underground();
        let hero = s.world.heroes[0].clone();
        let mut state = AdventureState::default();
        state.select(&s, hero.id);
        assert_eq!(state.layer, SURFACE);

        // With the hero above, turning keeps to the same spot below.
        state.switch_layer(&s);
        assert_eq!(state.layer, UNDERGROUND);
        let below = s.world.map.on_layer(hero.position, UNDERGROUND);
        assert!(state.shows(&s, below) && !state.shows(&s, hero.position));
        assert_eq!(state.camera.y, below.y as f32 + 0.5);

        // Turning back finds the hero again, wherever the view had wandered.
        state.camera.x += 9.0;
        state.switch_layer(&s);
        assert_eq!((state.layer, state.camera.x), (SURFACE, hero.position.x as f32 + 0.5));

        // Choosing a hero who is below shows the underground.
        s.world.heroes[0].position = below;
        state.select(&s, hero.id);
        assert_eq!(state.layer, UNDERGROUND);
    }

    #[test]
    fn a_map_without_an_underground_has_one_view() {
        let s = session(&[Controller::Human, Controller::Computer]);
        let mut state = AdventureState::default();
        state.switch_layer(&s);
        assert_eq!(state.layer, SURFACE);
    }
}
