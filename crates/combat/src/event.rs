//! What happened, in order, for the UI to animate.

use crate::state::{BuffKind, Ending, Side, StackId};
use realm_core::{Hex, SpellId};
use serde::{Deserialize, Serialize};

/// How a blow was delivered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackKind {
    Melee,
    Shot,
    Retaliation,
    /// Splash onto the stack behind a melee target.
    Cleave,
}

/// One step of a battle. Stack positions refer to front hexes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BattleEvent {
    RoundStarted {
        round: u32,
    },
    /// `path` runs from the old hex to the new one; flyers have just those two.
    Moved {
        stack: StackId,
        path: Vec<Hex>,
    },
    /// Followed by the `Damaged` event for `target`.
    Attacked {
        attacker: StackId,
        target: StackId,
        kind: AttackKind,
    },
    Damaged {
        stack: StackId,
        damage: u64,
        killed: u32,
    },
    Died {
        stack: StackId,
    },
    /// The `Regenerate` ability healed the top creature.
    Regenerated {
        stack: StackId,
        amount: i32,
    },
    /// Followed by the spell's effects.
    SpellCast {
        side: Side,
        spell: SpellId,
    },
    Healed {
        stack: StackId,
        amount: u64,
        revived: u32,
    },
    BuffApplied {
        stack: StackId,
        kind: BuffKind,
        amount: i32,
        rounds: u32,
    },
    BuffExpired {
        stack: StackId,
        kind: BuffKind,
    },
    Stunned {
        stack: StackId,
    },
    /// A stunned stack lost its turn.
    TurnSkipped {
        stack: StackId,
    },
    Waited {
        stack: StackId,
    },
    Defended {
        stack: StackId,
    },
    Retreated {
        side: Side,
    },
    /// High morale: the stack acts again this round. Its next turn follows at once.
    Spirited {
        stack: StackId,
    },
    /// Low morale: the stack loses this turn.
    Shaken {
        stack: StackId,
    },
    /// Warding: a hostile spell failed on this stack and did nothing to it.
    SpellResisted {
        stack: StackId,
    },
    /// Luck: the blow that follows (an `Attacked` by `stack`) does double damage.
    LuckyStrike {
        stack: StackId,
    },
    /// A war machine does its work for the round; its effects follow.
    MachineWorked {
        stack: StackId,
    },
    /// Siege: the catapult hit a segment of the wall; `damage` 0 is a miss.
    CatapultFired {
        segment: usize,
        damage: u32,
    },
    /// Siege: a stack struck a wall segment or the gate.
    Battered {
        stack: StackId,
        segment: usize,
        damage: u32,
    },
    /// Siege: a wall segment or the gate fell to rubble.
    Breached {
        segment: usize,
    },
    /// Siege: an arrow tower shot at an attacking stack. Followed by its `Damaged` event.
    TowerShot {
        tower: usize,
        target: StackId,
    },
    /// Details are in [`crate::Battle::outcome`].
    BattleEnded {
        winner: Side,
        ending: Ending,
    },
}
