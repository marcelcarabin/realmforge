//! realm-combat: the pure, deterministic hex battle engine and battle AI.
//!
//! A [`Battle`] is built from two [`SideSetup`]s and a seed, then driven by feeding it
//! [`Action`]s for the [`Battle::active`] stack. Every change is reported as a [`BattleEvent`]
//! so a UI can animate it. The same setup, seed and actions always give the same events.
//! No rendering, no I/O. [`choose_action`] plays either side.

mod actions;
mod ai;
mod damage;
mod event;
pub mod field;
mod luck;
mod machines;
mod movement;
mod preview;
mod setup;
mod siege;
mod spells;
mod state;
mod turns;

#[cfg(test)]
mod tests;

use realm_core::{UnitId, UnitStats};

pub use actions::{Action, ActionError, CastTarget};
pub use ai::choose_action;
pub use event::{AttackKind, BattleEvent};
pub use luck::{clamp_luck, clamp_morale, CHANCE_IN};
pub use machines::{machine_stats, MENDING, THORNBOW_ROW};
pub use preview::{Answer, NoAnswer, Preview, Weakened};
pub use setup::{CreatureBonus, HeroSetup, SetupError, SideSetup};
pub use siege::{
    Segment, SegmentKind, Siege, Tower, CORNER_SHOT, GATE_ROW, KEEP_SHOT, MAX_LEVEL, MOAT_DEFENSE_PENALTY, WALL_COLUMN,
};
pub use state::{
    Battle, BattleOutcome, BattleStack, Buff, BuffKind, Ending, Side, StackId, REGENERATION_ROUNDS,
    ROUND_LIMIT,
};

/// Source of creature stats, so this crate does not depend on the content crate.
pub trait UnitLookup {
    /// Stats for `id`, or `None` if there is no such unit.
    fn unit(&self, id: &UnitId) -> Option<&UnitStats>;
}
