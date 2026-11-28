//! War machines.
//!
//! A machine is a one-creature stack at its side's back edge. It never moves and never takes
//! a turn; at the end of every round each standing machine works, in stack order:
//! - the Thornbow shoots the most dangerous enemy creature stack (highest tier, then most hit
//!   points). Its bolts never weaken with range;
//! - the Mender's Tent restores up to [`MENDING`] hit points of the top creature of the
//!   frontmost wounded creature stack on its side;
//! - the Quiver Wagon does nothing by itself, but while it stands its side's shots are free.
//!
//! Machines can be struck, shot and destroyed, never strike back, ignore spells, and do not
//! count as creatures: a side left with only machines has lost.

use crate::event::{AttackKind, BattleEvent};
use crate::field::{from_offset, to_offset, WIDTH};
use crate::state::{Battle, Side, StackId};
use realm_core::{Ability, FactionId, Hex, MachineKind, Resources, UnitId, UnitStats};

/// Hit points the Mender's Tent restores each round.
pub const MENDING: i32 = 25;
/// Row the Thornbow stands on; the tent and the wagon flank it.
pub const THORNBOW_ROW: i32 = 5;

/// The battle stats of a machine. Its unit id is `machine.<kind>`.
pub fn machine_stats(kind: MachineKind) -> UnitStats {
    let (id, attack, defense, damage, hit_points) = match kind {
        MachineKind::Thornbow => ("machine.thornbow", 10, 8, (10, 16), 220),
        MachineKind::MendersTent => ("machine.menders_tent", 0, 6, (0, 0), 120),
        MachineKind::QuiverWagon => ("machine.quiver_wagon", 0, 6, (0, 0), 140),
    };
    let mut abilities = vec![Ability::Spellproof];
    if kind == MachineKind::Thornbow {
        abilities.push(Ability::Ranged);
    }
    UnitStats {
        id: UnitId::new(id),
        name: kind.name().to_string(),
        faction: FactionId::new("machine"),
        tier: 1,
        attack,
        defense,
        damage_min: damage.0,
        damage_max: damage.1,
        hit_points,
        speed: 1,
        shots: i32::from(kind == MachineKind::Thornbow),
        weekly_growth: 0,
        cost: Resources::gold(kind.cost()),
        abilities,
    }
}

/// Where a machine is deployed: odd rows of the back column, clear of the army's rows and
/// of a siege's catapult and keep.
pub(crate) fn machine_hex(kind: MachineKind, side: Side) -> Hex {
    let row = match kind {
        MachineKind::MendersTent => THORNBOW_ROW - 4,
        // Row 3, not the middle row: a siege puts the catapult and the keep on row 5.
        MachineKind::Thornbow => THORNBOW_ROW - 2,
        MachineKind::QuiverWagon => THORNBOW_ROW + 4,
    };
    let column = match side {
        Side::Attacker => 0,
        Side::Defender => WIDTH - 1,
    };
    from_offset(column, row)
}

impl Battle {
    /// Every standing machine does its work for the round.
    pub(crate) fn run_machines(&mut self, events: &mut Vec<BattleEvent>) {
        let machines: Vec<StackId> = self
            .stacks
            .iter()
            .filter(|s| s.alive() && s.is_machine())
            .map(|s| s.id)
            .collect();
        for id in machines {
            if self.outcome.is_some() {
                return;
            }
            // An earlier machine may have destroyed this one.
            if !self.stacks[id.0].alive() {
                continue;
            }
            match self.stacks[id.0].machine {
                Some(MachineKind::Thornbow) => self.fire_thornbow(id, events),
                Some(MachineKind::MendersTent) => self.mend(id, events),
                _ => {}
            }
        }
    }

    /// The enemy creature stack a Thornbow on `side` aims at.
    pub fn thornbow_target(&self, side: Side) -> Option<StackId> {
        self.creatures(side.opponent())
            .max_by_key(|s| (s.stats.tier, s.total_hp(), std::cmp::Reverse(s.id)))
            .map(|s| s.id)
    }

    fn fire_thornbow(&mut self, id: StackId, events: &mut Vec<BattleEvent>) {
        let side = self.stacks[id.0].side;
        let Some(target) = self.thornbow_target(side) else {
            return;
        };
        events.push(BattleEvent::MachineWorked { stack: id });
        self.strike(id, target, AttackKind::Shot, false, events);
        self.check_elimination(side, events);
    }

    /// The creature stack a Mender's Tent on `side` would tend: the frontmost one whose top
    /// creature is hurt.
    pub fn mending_target(&self, side: Side) -> Option<StackId> {
        self.creatures(side)
            .filter(|s| s.top_hp < s.stats.hit_points)
            .max_by_key(|s| {
                let column = to_offset(s.position).0;
                let forward = match side {
                    Side::Attacker => column,
                    Side::Defender => -column,
                };
                (forward, std::cmp::Reverse(s.id))
            })
            .map(|s| s.id)
    }

    fn mend(&mut self, id: StackId, events: &mut Vec<BattleEvent>) {
        let side = self.stacks[id.0].side;
        let Some(target) = self.mending_target(side) else {
            return;
        };
        let stack = &mut self.stacks[target.0];
        let amount = MENDING.min(stack.stats.hit_points - stack.top_hp);
        stack.top_hp += amount;
        events.push(BattleEvent::MachineWorked { stack: id });
        events.push(BattleEvent::Healed {
            stack: target,
            amount: u64::from(amount.unsigned_abs()),
            revived: 0,
        });
    }
}

#[cfg(test)]
mod placement {
    use super::*;
    use crate::siege::Siege;

    #[test]
    fn machines_never_stand_on_the_catapult_or_a_tower() {
        let siege = Siege::new(3, 1_000);
        let fixed: Vec<Hex> = siege.towers().iter().map(|t| t.hex).chain([siege.catapult()]).collect();
        for kind in MachineKind::ALL {
            for side in [Side::Attacker, Side::Defender] {
                assert!(!fixed.contains(&machine_hex(kind, side)), "{kind:?} on {side:?} side");
            }
        }
    }
}
