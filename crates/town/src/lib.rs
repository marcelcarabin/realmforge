//! realm-town: pure town rules. Buildings, recruitment, weekly growth and income.
//!
//! No rendering, no filesystem, no randomness. Content lookups go through the [`TownRules`]
//! trait so this crate does not depend on `realm-content`.

pub mod build;
pub mod economy;
pub mod market;
pub mod recruit;
pub mod rules;
pub mod town;

#[cfg(test)]
mod testutil;

pub use build::{build, can_build, BuildError};
pub use economy::{daily_income, start_of_day, start_of_week, BASE_DAILY_GOLD};
pub use market::{Trade, TradeError};
pub use recruit::{recruit, RecruitError};
pub use rules::TownRules;
pub use town::Town;
