//! Walking one hero from prize to prize.

use crate::threats::Threats;
use crate::{settle_battle, sites, spells, targets, towns};
use realm_adventure::MapObject;
use realm_core::{HeroId, Tile};
use realm_game::GameSession;

/// Most walks one hero starts in one call; a backstop against going round in circles.
const MAX_WALKS: u32 = 24;

/// Spends the hero's movement, first casting its way home if a town needs it, and taking a
/// tailwind when its march runs short. False if it ran into a battle a human must fight.
pub(crate) fn play_hero(session: &mut GameSession, hero: HeroId, threats: &Threats) -> bool {
    if spells::rush_home(session, hero, threats) {
        return true;
    }
    for _ in 0..MAX_WALKS {
        let player = session.world.current_player;
        // The hero may have fallen in its last fight.
        let Some(h) = session.world.hero(hero).filter(|h| h.owner == player) else {
            break;
        };
        if h.movement == 0 && !spells::stride_on(session, hero, threats) {
            break;
        }
        let Some(before) = session.world.hero(hero) else {
            break;
        };
        let before = (before.position, before.movement);
        let Some(target) = targets::choose(session, hero, threats) else {
            break;
        };
        if session.move_hero(hero, target).is_err() {
            break;
        }
        if !settle_battle(session) {
            return false;
        }
        let Some(after) = session.world.hero(hero).map(|h| (h.position, h.movement)) else {
            break;
        };
        // No movement spent: the next step is out of reach today, unless a tailwind helps.
        if after == before && !spells::stride_on(session, hero, threats) {
            break;
        }
        if after.0 != before.0 {
            sites::recruit_at_lair(session, hero);
            let home = session
                .town_at(after.0)
                .filter(|t| t.owner == Some(player))
                .map(|t| t.id);
            if let Some(town) = home {
                towns::manage(session, town, threats);
            }
        }
    }
    true
}

/// Moves every hero but the main one off the player's town gates. A hero blocks its tile
/// for friends, so one left there would keep the main hero from the town's troops.
pub(crate) fn clear_gates(session: &mut GameSession) {
    let player = session.world.current_player;
    let main = targets::main_hero(session, player);
    let idle: Vec<(HeroId, Tile)> = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player && Some(h.id) != main)
        .filter(|h| {
            session
                .town_at(h.position)
                .is_some_and(|t| t.owner == Some(player))
        })
        .map(|h| (h.id, h.position))
        .collect();
    for (hero, gate) in idle {
        if let Some(aside) = gate.neighbors().into_iter().find(|&t| quiet(session, t)) {
            // Out of movement, it stays until tomorrow.
            let _ = session.move_hero(hero, aside);
        }
    }
}

/// Open ground where nothing happens to a hero stepping onto it.
fn quiet(session: &GameSession, at: Tile) -> bool {
    let world = &session.world;
    world.map.passable(at)
        && !world.objects.contains_key(&at)
        && world.hero_at(at).is_none()
        && at
            .neighbors()
            .iter()
            .all(|n| !matches!(world.objects.get(n), Some(MapObject::Guard { .. })))
}
