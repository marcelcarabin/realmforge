//! realm-game: a running game session tying the rule crates together.
//!
//! Pure logic (no rendering, no file I/O): the app saves the JSON this crate produces.

mod buildings;
pub mod difficulty;
pub mod rules;
pub mod session;
mod specialty;
mod trade;
mod upgrades;

pub use realm_town::{Trade, TradeError};
pub use difficulty::Difficulty;
pub use specialty::strengthened;
pub use trade::adjacent;
pub use upgrades::Holder;
pub use rules::Rules;
pub use session::{
    experience_for_level, owner_of, BattleReport, Forecast, GameError, GameSession, MapSize, NewGame, Opponent,
    PendingBattle, PlayerSetup,
};
