//! Adventure-screen conveniences: the next hero, sleeping heroes, taking back a walk, the
//! end-of-turn reminder and the numbers on a planned route.

use super::adventure::AdventureState;
use super::adventure_panel::PanelAction;
use super::route;
use super::widgets::{Ui, TINY};
use crate::audio::{cue, Sfx};
use crate::style::{self, CREAM};
use macroquad::prelude::*;
use realm_adventure::MapObject;
use realm_adventure::{daily_movement, Path};
use realm_core::{Hero, Tile};
use realm_game::GameSession;

/// The keys for these orders: Tab and Shift+Tab, Z, and U or Ctrl+Z (Cmd+Z).
pub fn keys() -> Option<PanelAction> {
    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
    let command = [KeyCode::LeftControl, KeyCode::RightControl, KeyCode::LeftSuper, KeyCode::RightSuper]
        .into_iter()
        .any(is_key_down);
    if is_key_pressed(KeyCode::Tab) {
        Some(PanelAction::NextHero { back: shift })
    } else if is_key_pressed(KeyCode::U) || (command && is_key_pressed(KeyCode::Z)) {
        Some(PanelAction::Undo)
    } else if is_key_pressed(KeyCode::Z) {
        Some(PanelAction::Sleep)
    } else {
        None
    }
}

/// What to ask before ending the turn, if anything: heroes who are awake and could still
/// walk. Asked once; the next press ends the turn.
pub fn end_turn_question(session: &GameSession, asked: bool) -> Option<String> {
    if asked {
        return None;
    }
    match session.ready_heroes().len() {
        0 => None,
        1 => Some("A hero can still move. End turn? (E or Enter again; Z puts a hero to sleep)".into()),
        n => Some(format!("{n} heroes can still move. End turn? (E or Enter again; Z puts a hero to sleep)")),
    }
}

/// A rounded plate with a line of text, centred on `at`.
fn plate(ui: &Ui, at: Vec2, text: &str, ink: Color) {
    let w = ui.width_of(text, TINY) + ui.s(14.0);
    let h = ui.s(22.0);
    let r = Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w.round(), h.round());
    let back = Color::new(0.06, 0.035, 0.025, 0.88);
    style::round_rect(r, ui.s(6.0), back, back);
    style::round_ring(r, ui.s(6.0), ui.line(1.2), style::BRASS, style::BRASS_DARK);
    ui.text_centered(text, r, TINY, ink);
}

const TODAY: Color = Color::new(0.80, 1.0, 0.36, 1.0);

/// The numbers on a planned walk: where each day's walking ends, and over the destination
/// what the walk costs today and what is left (or how many days it takes).
/// `view` is the map's part of the window: the destination's numbers stay inside it. `to`
/// is the tile aimed at, and `rect` places a tile, if the layer shown holds it.
pub fn route_marks(ui: &Ui, hero: &Hero, path: &Path, to: Tile, session: &GameSession, view: Rect, rect: impl Fn(Tile) -> Option<Rect>) {
    let map = &session.world.map;
    let daily = daily_movement(hero);
    let days = route::step_days(map, hero.position, &path.tiles, hero.movement, daily);
    let end = path.tiles.last().copied();
    // A day's walk ends on the step before the next day's first. Beside the destination its
    // plate would sit under the destination's own, which says the days already.
    for (i, pair) in days.windows(2).enumerate() {
        let near_end = end.is_some_and(|e| (e.x - path.tiles[i].x).abs() <= 1 && (e.y - path.tiles[i].y).abs() <= 1);
        if pair[0] == pair[1] || near_end {
            continue;
        }
        let Some(r) = rect(path.tiles[i]) else { continue };
        let day = pair[0];
        let ink = if day == 0 { TODAY } else { CREAM };
        plate(ui, r.center(), &format!("Day {}", day + 1), ink);
    }
    if path.tiles.is_empty() {
        return;
    }
    let s = route::summary(map, hero.position, &path.tiles, hero.movement, daily);
    let Some(r) = rect(to) else { return };
    let ink = if s.days <= 1 { TODAY } else { CREAM };
    let y = (r.y - ui.s(12.0)).max(view.y + ui.s(16.0));
    plate(ui, vec2(r.center().x, y), &route::label(s), ink);
}

/// A sleeping hero's row in the list: dimmed, with "Zz" at its end.
pub fn sleeping_badge(ui: &Ui, r: Rect) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.04, 0.03, 0.05, 0.55));
    let w = ui.width_of("Zz", TINY);
    ui.text("Zz", r.right() - w - ui.s(8.0), r.y + r.h / 2.0 + ui.s(5.0), TINY, Color::new(0.70, 0.78, 1.0, 1.0));
}

/// The row of hero orders above the panel's commands: Next, Sleep or Wake, and Undo.
/// `at(x, w)` places a button `x` design units into the row.
pub fn buttons(ui: &mut Ui, session: &GameSession, selected: Option<realm_core::HeroId>, at: impl Fn(&Ui, f32, f32) -> Rect) -> Option<PanelAction> {
    let mut action = None;
    let any_ready = !session.ready_heroes().is_empty();
    if ui.button(at(ui, 0.0, 100.0), "Next (Tab)", any_ready) {
        action = Some(PanelAction::NextHero { back: false });
    }
    let asleep = selected.is_some_and(|id| session.is_asleep(id));
    let sleep = if asleep { "Wake (Z)" } else { "Sleep (Z)" };
    if ui.button(at(ui, 106.0, 100.0), sleep, selected.is_some()) {
        action = Some(PanelAction::Sleep);
    }
    if ui.button(at(ui, 212.0, 100.0), "Undo (U)", session.can_undo().is_some()) {
        action = Some(PanelAction::Undo);
    }
    action
}

/// Carries out Next hero, Sleep and Undo; returns what to tell the player, if anything.
pub fn order(session: &mut GameSession, state: &mut AdventureState, action: PanelAction) -> Option<String> {
    match action {
        PanelAction::NextHero { back } => match session.next_hero(state.selected, back) {
            Some(hero) => {
                state.select(session, hero);
                None
            }
            None => {
                cue(Sfx::Error);
                Some("No hero can still move today.".into())
            }
        },
        PanelAction::Sleep => {
            let hero = state.selected?;
            let asleep = !session.is_asleep(hero);
            session.set_asleep(hero, asleep).ok()?;
            cue(Sfx::Page);
            let name = session.hero_name(hero);
            let first = name.split_whitespace().next().unwrap_or(&name);
            Some(if asleep { format!("{first} sleeps: Tab passes over them until woken.") } else { format!("{first} is awake.") })
        }
        PanelAction::Undo => match session.undo_move() {
            Some(hero) => {
                cue(Sfx::Step);
                state.select(session, hero);
                Some("The last walk was taken back.".into())
            }
            None => {
                cue(Sfx::Error);
                Some("Only a plain walk over explored ground, with nothing found, can be taken back.".into())
            }
        },
        _ => None,
    }
}

/// The nearest treasure the first hero can only get to by boat.
pub fn island_course(session: &GameSession) -> Option<Tile> {
    let me = session.world.current_player;
    let hero = session.world.heroes.iter().find(|h| h.owner == me)?;
    let costs = realm_adventure::travel_costs(&session.world, hero.id);
    let mut walking = session.world.clone();
    walking.objects.retain(|_, o| *o != MapObject::Boat);
    if let Some(h) = walking.hero_mut(hero.id) {
        h.position = session.towns.iter().find(|t| t.owner == Some(me))?.position;
    }
    let ashore = realm_adventure::travel_costs(&walking, hero.id);
    session
        .world
        .objects
        .iter()
        .filter(|(_, o)| matches!(o, MapObject::Chest { .. } | MapObject::Pile { .. } | MapObject::Mine { .. }))
        .filter(|(at, _)| !ashore.contains_key(at))
        .filter_map(|(&at, _)| Some((*costs.get(&at)?, at)))
        .min()
        .map(|(_, at)| at)
}

/// The Deepway mouth nearest the first hero, on the same layer.
fn nearest_deepway(session: &GameSession) -> Option<Tile> {
    let map = &session.world.map;
    let at = session.world.heroes.iter().find(|h| h.owner == session.world.current_player)?.position;
    session
        .world
        .objects
        .iter()
        .filter(|(&t, o)| matches!(o, MapObject::Deepway { .. }) && map.layer_of(t) == map.layer_of(at))
        .map(|(&t, _)| t)
        .min_by_key(|t| ((t.x - at.x).abs().max((t.y - at.y).abs()), *t))
}

/// The boat nearest the first hero.
fn nearest_boat(session: &GameSession) -> Option<Tile> {
    let me = session.world.current_player;
    let hero = session.world.heroes.iter().find(|h| h.owner == me)?;
    let at = hero.position;
    session
        .world
        .objects
        .iter()
        .filter(|(_, o)| **o == MapObject::Boat)
        .map(|(&t, _)| t)
        .min_by_key(|t| ((t.x - at.x).abs().max((t.y - at.y).abs()), *t))
}

/// For the `REALMFORGE_DEMO=route` and `walk` self-checks: somewhere two days' (or one
/// day's) walk from the first hero. For the sailing ones, the boat or the island.
pub fn demo_route(session: &GameSession) -> Option<Tile> {
    let days = match std::env::var("REALMFORGE_DEMO").ok()?.as_str() {
        "sail" => return island_course(session),
        "sail-shore" => return nearest_boat(session),
        // Into the Deepway beside the hero.
        "underground-gate" => return nearest_deepway(session),
        "route" => 2,
        "walk" => 1,
        _ => return None,
    };
    let me = session.world.current_player;
    let hero = session.world.heroes.iter().find(|h| h.owner == me)?;
    let daily = daily_movement(hero);
    let p = hero.position;
    let mut around: Vec<Tile> = (-6..=6).flat_map(|dy| (-6..=6).map(move |dx| Tile::new(p.x + dx, p.y + dy))).collect();
    around.sort_by_key(|t| std::cmp::Reverse((t.x - p.x).abs().max((t.y - p.y).abs())));
    around.into_iter().filter(|&t| session.world.visible(me, t)).find(|&t| {
        realm_adventure::path(&session.world, p, t, hero.id).is_some_and(|path| {
            route::summary(&session.world.map, p, &path.tiles, hero.movement, daily).days == days
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::flow::tests::session;
    use realm_core::Controller;

    #[test]
    fn ending_the_turn_asks_once_while_heroes_can_move() {
        let mut s = session(&[Controller::Human, Controller::Computer]);
        assert!(end_turn_question(&s, false).is_some());
        assert!(end_turn_question(&s, true).is_none());
        for id in s.ready_heroes() {
            s.set_asleep(id, true).unwrap();
        }
        assert!(end_turn_question(&s, false).is_none());
    }
}
