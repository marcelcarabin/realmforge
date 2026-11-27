//! Walking one hero from prize to prize.

use crate::{settle_battle, targets, towns};
use realm_core::HeroId;
use realm_game::GameSession;

/// Most walks one hero starts in one call; a backstop against going round in circles.
const MAX_WALKS: u32 = 24;

/// Spends the hero's movement. False if it ran into a battle a human must fight.
pub(crate) fn play_hero(session: &mut GameSession, hero: HeroId) -> bool {
    for _ in 0..MAX_WALKS {
        let player = session.world.current_player;
        // The hero may have fallen in its last fight.
        let Some(before) = session
            .world
            .hero(hero)
            .filter(|h| h.owner == player && h.movement > 0)
        else {
            break;
        };
        let before = (before.position, before.movement);
        let Some(target) = targets::choose(session, hero) else {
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
        // No movement spent: the next step is out of reach today.
        if after == before {
            break;
        }
        if after.0 != before.0 {
            let home = session
                .town_at(after.0)
                .filter(|t| t.owner == Some(player))
                .map(|t| t.id);
            if let Some(town) = home {
                towns::manage(session, town);
            }
        }
    }
    true
}
