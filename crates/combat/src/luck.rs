//! Morale and luck.
//!
//! Every creature stack carries a morale of -3..=3 and a luck of 0..=3, set when the battle
//! is built. Once per round a stack with positive morale that has just moved, struck or
//! defended gets another action at once with a chance of `morale` in [`CHANCE_IN`]. A stack
//! with negative morale instead loses its turn, when it starts, with a chance of `-morale` in
//! [`CHANCE_IN`]. Waiting and casting do not try morale. Each blow (retaliations included) by
//! a stack with luck does double damage with a chance of `luck` in [`CHANCE_IN`].
//!
//! The rolls use the battle's seeded generator and are only made for stacks whose morale or
//! luck is not zero, so battles without either play out exactly as before.

use crate::state::{Battle, StackId};
use rand::Rng;
use realm_core::{MAX_LUCK, MORALE_RANGE};

/// Morale and luck chances are counted in this many parts.
pub const CHANCE_IN: i32 = 24;

/// Morale limited to -3..=3.
pub fn clamp_morale(morale: i32) -> i32 {
    morale.clamp(MORALE_RANGE.0, MORALE_RANGE.1)
}

/// Luck limited to 0..=3.
pub fn clamp_luck(luck: i32) -> i32 {
    luck.clamp(0, MAX_LUCK)
}

impl Battle {
    fn roll_chance(&mut self, parts: i32) -> bool {
        parts > 0 && self.rng.gen_range(0..CHANCE_IN) < parts
    }

    /// Tries high morale for a stack that has just acted.
    pub(crate) fn spirited(&mut self, id: StackId) -> bool {
        let stack = &self.stacks[id.0];
        if !stack.alive() || stack.morale <= 0 || stack.morale_checked {
            return false;
        }
        let morale = stack.morale;
        self.stacks[id.0].morale_checked = true;
        self.roll_chance(morale)
    }

    /// Tries low morale for a stack whose turn is starting.
    pub(crate) fn shaken(&mut self, id: StackId) -> bool {
        let stack = &self.stacks[id.0];
        if stack.morale >= 0 || stack.morale_checked {
            return false;
        }
        let morale = stack.morale;
        self.stacks[id.0].morale_checked = true;
        self.roll_chance(-morale)
    }

    /// Tries luck for one blow.
    pub(crate) fn lucky(&mut self, attacker: StackId) -> bool {
        let luck = self.stacks[attacker.0].luck;
        self.roll_chance(luck)
    }
}
