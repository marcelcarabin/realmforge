//! realm-game: a running game session tying the rule crates together.
//!
//! Pure logic (no rendering, no file I/O): the app saves the JSON this crate produces.

mod buildings;
pub mod machines;
pub mod difficulty;
mod orders;
pub mod events;
mod gear;
pub mod goals;
mod ledger;
mod mapspells;
pub mod rules;
pub mod scenario;
pub mod session;
mod shipyard;
pub mod story;
pub mod summary;
mod specialty;
mod trade;
mod upgrades;

pub use realm_town::{Trade, TradeError};
pub use difficulty::Difficulty;
pub use orders::can_still_move;
pub use events::WeekEvent;
pub use goals::Goal;
pub use ledger::{band, detail_for, Category, Detail, Figure, Ledger, Rival};
pub use scenario::Origin;
pub use story::{Aim, Story};
pub use mapspells::{MapCast, SpellError};
pub use shipyard::{BOAT_COST, SHIPYARD_REACH};
pub use summary::TurnSummary;
pub use specialty::strengthened;
pub use trade::adjacent;
pub use upgrades::Holder;
pub use rules::Rules;
pub use session::{
    experience_for_level, owner_of, BattleReport, Forecast, GameError, GameSession, MapSize, NewGame, Opponent,
    PendingBattle, PlayerSetup, Walk, WALKS_KEPT,
};
pub use session::{army_power, stack_power, JoinAnswer, JoinOffer, LairView, Numbers, Odds, Reaction, DAUNTING_RATIO, RELIC_SALE_GOLD};
