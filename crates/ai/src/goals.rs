//! Leaning towards the scenario goal: prizes that bring the win nearer are worth more.

use realm_adventure::MapObject;
use realm_core::{PlayerId, Tile, TownId};
use realm_game::{GameSession, Goal};

/// How much more a prize is worth when it serves the goal.
const GOAL_FACTOR: u64 = 3;

/// `value` of the prize `object` on `at`, adjusted for the game's goal.
pub(crate) fn weigh(session: &GameSession, me: PlayerId, at: Tile, object: &MapObject, value: u64) -> u64 {
    let serves = match (session.goal(), object) {
        // The capital, unless already ours.
        (Goal::HoldCapital, MapObject::Town(id)) => {
            session.capital_tile() == Some(at) && session.town(*id).is_some_and(|t| t.owner != Some(me))
        }
        // Treasures are found in chests and on beaten guards.
        (Goal::TreasureHunt, MapObject::Chest { .. } | MapObject::Guard { .. }) => true,
        // Every town counts for the score.
        (Goal::Survival, MapObject::Town(id)) => session.town(*id).is_some_and(|t| t.owner != Some(me)),
        _ => false,
    };
    if serves {
        value.saturating_mul(GOAL_FACTOR)
    } else {
        value
    }
}

/// Whether `town` must be fought over even in the quiet opening days: a rival holding the
/// capital is counting down to victory.
pub(crate) fn contested(session: &GameSession, town: TownId) -> bool {
    session.capital() == Some(town)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;

    #[test]
    fn the_capital_and_treasures_are_worth_more_when_they_win_the_game() {
        let s = two_computers();
        let me = PlayerId(0);
        let guard = MapObject::Guard { unit: realm_core::UnitId::new("x"), count: 1 };
        assert_eq!(weigh(&s, me, Tile::new(0, 0), &guard, 100), 100, "conquest weighs nothing extra");
        let mut t = two_computers();
        t.scenario.goal.goal = Goal::TreasureHunt;
        assert_eq!(weigh(&t, me, Tile::new(0, 0), &guard, 100), 300);
    }

    #[test]
    fn computers_go_for_the_capital() {
        let content = realm_content::Content::load_embedded().unwrap();
        let players = content
            .factions
            .iter()
            .take(2)
            .map(|f| realm_game::PlayerSetup { name: f.name.clone(), faction: f.id.clone(), controller: realm_core::Controller::Computer })
            .collect();
        let setup = realm_game::NewGame { water: Default::default(), underground: None, players, size: realm_game::MapSize::Small, seed: 11, difficulty: Default::default(), goal: Goal::HoldCapital };
        let mut s = GameSession::new_game(content, &setup).unwrap();
        let capital = s.capital().expect("a capital");
        let mut taken = None;
        while s.world.date.day <= 60 && s.winner().is_none() {
            assert_eq!(crate::play_turn(&mut s), crate::AiStatus::TurnEnded);
            taken = taken.or(s.town(capital).and_then(|t| t.owner).map(|_| s.world.date.day));
        }
        assert!(taken.is_some(), "someone takes the capital within 60 days");
    }
}
