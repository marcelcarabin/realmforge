//! The adventure map: camera, selection, planning and making moves.

use super::adventure_panel::{self, PanelAction};
use super::camera::{edge_scroll, Camera, Drag, TapOrHold};
use super::minimap::{Minimap, Overview};
use super::theme::{player_color, resource_strip};
use super::widgets::{layout_scale, Ui};
use super::{flow, format, go, map_draw, route, saves, terrain};
use crate::style;
use crate::app::{save_dir, App, Screen};
use macroquad::prelude::*;
use realm_adventure::{AdventureEvent, MapObject, Path};
use realm_core::{HeroId, PlayerId, Tile};
use realm_game::GameSession;

/// Keyboard and edge scrolling speed, design pixels per second.
const SCROLL_SPEED: f32 = 800.0;
pub const PANEL_W: f32 = 360.0;
pub const STRIP_H: f32 = 48.0;
/// The bottom band: the minimap at its left, the chronicle beside it.
pub const LOG_H: f32 = 180.0;
const MINIMAP_W: f32 = 196.0;

#[derive(Default)]
pub struct AdventureState {
    pub camera: Camera,
    drag: Drag,
    /// The press began on the minimap.
    scrubbing: bool,
    overview: Overview,
    save_key: TapOrHold,
    /// Whose view this is; selection and camera reset when the seat changes.
    viewer: Option<PlayerId>,
    pub selected: Option<HeroId>,
    /// The previewed move: its destination and route.
    plan: Option<(Tile, Path)>,
    /// Set by the first press of the Menu button.
    pub leaving: bool,
}

impl AdventureState {
    pub fn select(&mut self, session: &GameSession, hero: HeroId) {
        self.selected = Some(hero);
        self.plan = None;
        if let Some(h) = session.world.hero(hero) {
            self.camera.center_on(h.position);
        }
    }

    /// Resets for a new viewer and drops anything that no longer exists.
    fn sync(&mut self, session: &GameSession) {
        let me = session.world.current_player;
        if self.viewer != Some(me) {
            *self = AdventureState { viewer: Some(me), camera: Camera { zoom: self.camera.zoom, ..self.camera }, ..Default::default() };
            if let Some(hero) = session.world.heroes.iter().find(|h| h.owner == me) {
                self.select(session, hero.id);
            } else if let Some(town) = session.towns.iter().find(|t| t.owner == Some(me)) {
                self.camera.center_on(town.position);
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

fn save_game(app: &mut App) {
    let Some(session) = &app.session else { return };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let stem = saves::save_stem(now, session.world.date.day);
    let saved = session
        .save_json()
        .map_err(|e| e.to_string())
        .and_then(|json| saves::write_save(&save_dir(), &stem, &json).map_err(|e| e.to_string()));
    app.notice = Some(match saved {
        Ok(path) => format!("Saved as {}", path.file_name().unwrap_or_default().to_string_lossy()),
        Err(e) => format!("Could not save: {e}"),
    });
}

fn end_turn(app: &mut App, state: &mut AdventureState) {
    let Some(session) = &mut app.session else { return };
    match flow::end_turn(session) {
        Ok(screen) => {
            state.sync(session);
            state.replan(session);
            app.notice = None;
            go(app, screen);
        }
        Err(e) => app.notice = Some(format::error_text(&session.content, &e)),
    }
}

/// Walks the selected hero to `to` and reacts to what happened.
fn make_move(app: &mut App, state: &mut AdventureState, to: Tile) {
    let (Some(session), Some(hero)) = (&mut app.session, state.selected) else { return };
    let events = match session.move_hero(hero, to) {
        Ok(events) => events,
        Err(e) => {
            app.notice = Some(format::error_text(&session.content, &e));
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
    for event in &events {
        match event {
            AdventureEvent::OutOfMovement { .. } if !moved => {
                app.notice = Some("Not enough movement left for that step today.".into());
            }
            AdventureEvent::Blocked { .. } => app.notice = Some("The way is blocked.".into()),
            AdventureEvent::ShrineAlreadyVisited { .. } => {
                app.notice = Some("This hero has already visited that shrine.".into());
            }
            _ => {}
        }
    }
    let position = session.world.hero(hero).map(|h| h.position);
    if interrupted || position == Some(to) {
        state.plan = None;
    }
    state.sync(session);
    state.replan(session);
    if let Some(at) = position {
        keep_in_view(&mut state.camera, at);
    }

    let next = if session.battle.is_some() {
        Some(Screen::Battle)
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

/// Recentres only when the hero has walked near the edge of what is shown.
fn keep_in_view(camera: &mut Camera, at: Tile) {
    let px = camera.zoom * layout_scale();
    let view = map_view(layout_scale());
    let r = camera.tile_rect(at, view, px);
    if r.x < view.x + px || r.y < view.y + px || r.x + r.w > view.x + view.w - px || r.y + r.h > view.y + view.h - px {
        camera.center_on(at);
    }
}

fn map_view(scale: f32) -> Rect {
    let top = STRIP_H * scale;
    Rect::new(0.0, top, screen_width() - PANEL_W * scale, screen_height() - top - LOG_H * scale)
}

fn minimap_box() -> Rect {
    let scale = layout_scale();
    Rect::new(0.0, screen_height() - LOG_H * scale, MINIMAP_W * scale, LOG_H * scale)
}

fn minimap_of(session: &GameSession) -> Minimap {
    let b = minimap_box();
    let inset = 13.0 * layout_scale();
    let inner = Rect::new(b.x + inset, b.y + inset, b.w - 2.0 * inset, b.h - 2.0 * inset);
    Minimap::fit(inner, session.world.map.width, session.world.map.height)
}

/// Pressing or dragging on the minimap moves the camera there.
fn minimap_input(ui: &mut Ui, state: &mut AdventureState, map: Minimap) {
    if ui.take_click(map.rect) {
        state.scrubbing = true;
    }
    if state.scrubbing {
        let at = map.to_map(mouse_position().into());
        (state.camera.x, state.camera.y) = (at.x, at.y);
        state.scrubbing = is_mouse_button_down(MouseButton::Left);
    }
}

/// A click on map tile `tile`.
fn click_tile(app: &mut App, state: &mut AdventureState, tile: Tile) {
    let Some(session) = &app.session else { return };
    let me = session.world.current_player;
    if !session.world.map.contains(tile) || !session.world.visible(me, tile) {
        state.plan = None;
        return;
    }
    if let Some(own) = session.world.hero_at(tile).filter(|h| h.owner == me) {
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
            app.notice = Some("There is no path there.".into());
        }
    }
}

/// Scrolls and zooms; returns the tile clicked this frame, if any.
fn map_input(ui: &Ui, state: &mut AdventureState, view: Rect, px: f32) -> Option<Tile> {
    let held = |a, b| is_key_down(a) || is_key_down(b);
    let mut direction = edge_scroll(mouse_position().into(), screen_width(), screen_height());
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
    let step = ui.s(SCROLL_SPEED) * get_frame_time().min(0.1);
    state.camera.pan(direction.clamp(Vec2::splat(-1.0), Vec2::splat(1.0)) * step, px);

    let over_map = view.contains(ui.mouse);
    if over_map {
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            state.camera.zoom_by(wheel.signum() as i32);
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

fn draw_map(ui: &Ui, session: &GameSession, state: &AdventureState, view: Rect, px: f32) {
    let world = &session.world;
    let me = world.current_player;
    let (columns, rows) = state.camera.visible_tiles(view, px, world.map.width, world.map.height);
    let tiles = || rows.clone().flat_map(|y| columns.clone().map(move |x| Tile::new(x, y)));
    let rect = |tile| state.camera.tile_rect(tile, view, px);
    let time = get_time() as f32;
    let phase = |tile| (terrain::noise(tile, 7) % 628) as f32 / 100.0;

    for tile in tiles() {
        if world.visible(me, tile) {
            terrain::ground(&world.map, tile, rect(tile), time);
        } else {
            terrain::fog(tile, rect(tile));
        }
    }
    // Roads and fog shade go over every neighbour's ground.
    for tile in tiles().filter(|&t| world.visible(me, t)) {
        terrain::road(&world.map, tile, rect(tile));
        terrain::fog_vignette(&world.map, tile, rect(tile), |t| world.visible(me, t));
    }
    for tile in tiles().filter(|&t| world.visible(me, t)) {
        match world.objects.get(&tile) {
            Some(MapObject::Town(id)) => {
                let owner = session.town(*id).and_then(|t| t.owner);
                map_draw::town(rect(tile), player_color(owner), time);
            }
            Some(object) => map_draw::object(ui, rect(tile), object, time, phase(tile)),
            None => {}
        }
    }

    if let (Some((_, path)), Some(hero)) = (&state.plan, state.selected.and_then(|id| world.hero(id))) {
        let today = route::today_steps(&world.map, hero.position, &path.tiles, hero.movement);
        for (i, (&tile, today)) in path.tiles.iter().zip(today).enumerate() {
            map_draw::path_mark(rect(tile), today, i + 1 == path.tiles.len());
        }
    }

    for hero in world.heroes.iter().filter(|h| world.visible(me, h.position)) {
        let mut r = rect(hero.position);
        // A hero in a town stands to one side so that both can be seen.
        if matches!(world.objects.get(&hero.position), Some(MapObject::Town(_))) {
            r = Rect::new(r.x + r.w * 0.32, r.y + r.h * 0.32, r.w * 0.72, r.h * 0.72);
        }
        let selected = state.selected == Some(hero.id);
        map_draw::hero(r, player_color(Some(hero.owner)), selected, time, hero.id.0 as f32 * 1.7);
    }
}

/// The strip, the map's frame, the minimap and the chronicle.
fn draw_surround(ui: &Ui, session: &GameSession, state: &mut AdventureState, view: Rect, px: f32) {
    style::frame(view, ui.scale);

    let player = session.current_player();
    let date = session.world.date;
    let title = format!("{}  -  Week {}, day {}", player.name, date.week(), date.day_of_week());
    let strip = Rect::new(0.0, 0.0, screen_width(), view.y);
    resource_strip(ui, strip, player.id, &title, &player.resources);

    let chart = minimap_box();
    style::wood(chart, ui.scale);
    style::frame(chart, ui.scale);
    let map = minimap_of(session);
    state.overview.draw(session, map, ui.s(2.6));
    let centre = vec2(state.camera.x, state.camera.y);
    let seen = map.view_box(centre, view.size() / px);
    draw_rectangle_lines(seen.x, seen.y, seen.w, seen.h, ui.s(3.0), style::CREAM);

    let r = Rect::new(chart.w, chart.y, view.w - chart.w, chart.h);
    ui.panel(r);
    ui.heading("Chronicle", r.x + ui.s(22.0), r.y + ui.s(36.0), 28.0, r.w - ui.s(44.0));
    let lines = &session.log[session.log.len().saturating_sub(5)..];
    for (i, line) in lines.iter().enumerate() {
        // Older entries fade.
        let ink = if i + 1 == lines.len() { style::INK } else { style::INK_FAINT };
        ui.text_fit(line, r.x + ui.s(22.0), r.y + ui.s(64.0 + i as f32 * 23.0), 20.0, ink, r.w - ui.s(44.0));
    }
}

pub fn frame(app: &mut App, state: &mut AdventureState, ui: &mut Ui) {
    let Some(session) = &mut app.session else {
        go(app, Screen::MainMenu);
        return;
    };
    if session.battle.is_some() {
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
            ui.title("The other rulers are moving...", ui.frame_rect(0.0, 420.0, 1440.0, 60.0), 40.0, style::CREAM);
            go(app, screen);
            return;
        }
    }
    state.sync(session);

    let view = map_view(ui.scale);
    minimap_input(ui, state, minimap_of(session));
    let clicked = map_input(ui, state, view, ui.s(state.camera.zoom));
    let px = ui.s(state.camera.zoom);
    state.camera.clamp(view, px, session.world.map.width, session.world.map.height);
    draw_map(ui, session, state, view, px);
    draw_surround(ui, session, state, view, px);
    let action = adventure_panel::draw(ui, session, state, Rect::new(view.w, view.y, screen_width() - view.w, screen_height() - view.y));

    let (save_held, save_tapped) = state.save_key.update(is_key_down(KeyCode::S), get_frame_time());
    if save_held {
        state.camera.pan(vec2(0.0, ui.s(SCROLL_SPEED) * get_frame_time().min(0.1)), px);
    }

    let action = action.or_else(|| {
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            Some(PanelAction::EndTurn)
        } else if save_tapped {
            Some(PanelAction::Save)
        } else {
            None
        }
    });
    if action.is_some_and(|a| a != PanelAction::Menu) {
        state.leaving = false;
    }
    match action {
        Some(PanelAction::EndTurn) => end_turn(app, state),
        Some(PanelAction::Save) => save_game(app),
        Some(PanelAction::OpenTown(id)) => go(app, Screen::Town(id)),
        Some(PanelAction::Menu) if state.leaving => {
            app.session = None;
            app.notice = None;
            go(app, Screen::MainMenu);
        }
        Some(PanelAction::Menu) => {
            state.leaving = true;
            app.notice = Some("Unsaved progress will be lost. Press Menu again to leave.".into());
        }
        None => {
            if let Some(tile) = clicked {
                state.leaving = false;
                click_tile(app, state, tile);
            }
        }
    }
}
