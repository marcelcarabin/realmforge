//! realm-ai: the computer player on the adventure map. Owned by the `ai` worker.
//!
//! Contract used by the app (keep these signatures):
//! - [`play_turn`] plays the current (computer) player's whole turn through `GameSession`'s
//!   public methods and ends it, unless a battle needs a human (a human-owned defender), in
//!   which case it returns [`AiStatus::NeedsHumanBattle`] with `session.battle` set. The app
//!   lets the human fight, calls `session.finish_battle()`, then calls `play_turn` again.

use realm_game::GameSession;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiStatus {
    /// The turn was ended; the next player is up.
    TurnEnded,
    /// A battle against a human is pending in `session.battle`.
    NeedsHumanBattle,
}

/// Placeholder: ends the turn without acting. The `ai` worker replaces the body.
pub fn play_turn(session: &mut GameSession) -> AiStatus {
    if session.battle.is_some() {
        return AiStatus::NeedsHumanBattle;
    }
    let _ = session.end_turn();
    AiStatus::TurnEnded
}
