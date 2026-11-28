//! realm-ai: the computer player on the adventure map. Owned by the `ai` worker.
//!
//! Contract used by the app (keep these signatures):
//! - [`play_turn`] plays the current (computer) player's whole turn through `GameSession`'s
//!   public methods and ends it, unless a battle needs a human (a human-owned defender), in
//!   which case it returns [`AiStatus::NeedsHumanBattle`] with `session.battle` set. The app
//!   lets the human fight, calls `session.finish_battle()`, then calls `play_turn` again.
//!
//! The player keeps no state of its own and uses no randomness: every choice follows from the
//! session, so the same game always plays out the same way. It sees through the fog of war.

mod gear;
mod goals;
mod heroes;
mod sites;
mod skills;
mod spells;
mod meetings;
mod naval;
mod strength;
mod targets;
#[cfg(test)]
mod testing;
mod threats;
mod towns;
mod upgrades;

use realm_core::HeroId;
use realm_game::GameSession;
use threats::Threats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiStatus {
    /// The turn was ended; the next player is up.
    TurnEnded,
    /// A battle against a human is pending in `session.battle`.
    NeedsHumanBattle,
}

/// Plays the current player's turn: moves every hero, runs every town, ends the turn.
///
/// Safe to call again after a human battle: heroes without movement stay put and towns that
/// have built today do not build again.
pub fn play_turn(session: &mut GameSession) -> AiStatus {
    if !settle_battle(session) {
        return AiStatus::NeedsHumanBattle;
    }
    skills::settle_offers(session);
    gear::dress_all(session);
    let player = session.world.current_player;
    // Rivals do not move during this turn, so where they can strike next is known up front.
    let threats = Threats::new(session, player);
    let mut played: Vec<HeroId> = Vec::new();
    // A second round lets heroes the towns just hired walk out today with their troops.
    for _ in 0..2 {
        if !play_heroes(session, &threats, &mut played) {
            return AiStatus::NeedsHumanBattle;
        }
        meetings::pool_with_main(session);
        gear::dress_all(session);
        towns::manage_all(session, &threats);
    }
    heroes::clear_gates(session);
    // Ending a turn is only refused while a battle is pending, and none is here.
    match session.end_turn() {
        Ok(_) => AiStatus::TurnEnded,
        Err(_) => AiStatus::NeedsHumanBattle,
    }
}

/// Moves every hero of the current player not yet in `played`, the army's carrier first so
/// it gets the first pick of the prizes. False if a battle needs a human.
fn play_heroes(session: &mut GameSession, threats: &Threats, played: &mut Vec<HeroId>) -> bool {
    let player = session.world.current_player;
    let mut heroes: Vec<_> = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player && !played.contains(&h.id))
        .map(|h| h.id)
        .collect();
    let main = targets::main_hero(session, player);
    heroes.sort_by_key(|&h| (Some(h) != main, h));
    for hero in heroes {
        played.push(hero);
        if !heroes::play_hero(session, hero, threats) {
            return false;
        }
    }
    true
}

/// Fights out a pending battle between computers. False if one is left for the app.
fn settle_battle(session: &mut GameSession) -> bool {
    match &session.battle {
        None => true,
        Some(pending) if pending.human == [false, false] => session.auto_resolve().is_ok(),
        Some(_) => false,
    }
}
