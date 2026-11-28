//! Battle state and read-only queries.

use rand_chacha::ChaCha8Rng;
use realm_core::{Ability, Army, Attributes, Hex, MachineKind, Skill, SkillKind, SpellDef, SpellId, UnitStats};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// A battle still undecided after this many rounds ends with the defender winning.
pub const ROUND_LIMIT: u32 = 200;

/// `Regenerate` works up to and including this round.
pub const REGENERATION_ROUNDS: u32 = 30;

/// Which army a stack or hero belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Attacker,
    Defender,
}

impl Side {
    /// 0 for the attacker, 1 for the defender; indexes per-side arrays.
    pub fn index(self) -> usize {
        match self {
            Side::Attacker => 0,
            Side::Defender => 1,
        }
    }

    /// The other side.
    pub fn opponent(self) -> Side {
        match self {
            Side::Attacker => Side::Defender,
            Side::Defender => Side::Attacker,
        }
    }
}

/// Identifies a stack for the length of one battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StackId(pub usize);

/// Which number a timed spell bonus changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuffKind {
    Attack,
    Defense,
    Speed,
}

/// A timed spell bonus (negative `amount` is a penalty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buff {
    /// Recasting the same spell replaces its buff; different spells add up.
    pub spell: SpellId,
    pub kind: BuffKind,
    pub amount: i32,
    /// Rounds left, counting the current one.
    pub rounds_left: u32,
}

/// One creature stack on the battlefield.
#[derive(Clone, Debug)]
pub struct BattleStack {
    pub id: StackId,
    pub side: Side,
    /// Army slot the stack came from.
    pub slot: usize,
    pub stats: UnitStats,
    /// Living creatures; 0 once the stack is destroyed.
    pub count: u32,
    pub initial_count: u32,
    /// Remaining hit points of the top (wounded) creature.
    pub top_hp: i32,
    /// Front hex. See [`BattleStack::footprint_at`] for large creatures.
    pub position: Hex,
    pub shots_left: i32,
    pub buffs: Vec<Buff>,
    /// Will skip its next turn.
    pub stunned: bool,
    pub defending: bool,
    pub waited: bool,
    pub retaliated: bool,
    pub(crate) regenerated: bool,
    /// -3..=3: positive gives a chance of an extra action after acting, negative a chance of
    /// losing the turn. Each chance is `|morale|` in 24, checked once per round.
    pub morale: i32,
    /// 0..=3: each blow has a `luck` in 24 chance of doing double damage.
    pub luck: i32,
    /// Set for a war machine; machines never take turns and do not count as creatures.
    pub machine: Option<MachineKind>,
    /// Morale has already been tried this round.
    pub(crate) morale_checked: bool,
}

impl BattleStack {
    /// True while at least one creature lives.
    pub fn alive(&self) -> bool {
        self.count > 0
    }

    /// True for a war machine.
    pub fn is_machine(&self) -> bool {
        self.machine.is_some()
    }

    /// Hexes covered when the front is at `front`. Large creatures also cover the hex behind
    /// them: west of the front for the attacker, east for the defender. They never turn round.
    pub fn footprint_at(&self, front: Hex) -> impl Iterator<Item = Hex> {
        let tail = self.stats.has(Ability::Large).then(|| {
            let step = match self.side {
                Side::Attacker => -1,
                Side::Defender => 1,
            };
            Hex::new(front.q + step, front.r)
        });
        std::iter::once(front).chain(tail)
    }

    /// Hexes currently covered.
    pub fn footprint(&self) -> impl Iterator<Item = Hex> {
        self.footprint_at(self.position)
    }

    /// True if standing at `front` would put this stack next to `other`.
    pub(crate) fn adjacent_from(&self, front: Hex, other: &BattleStack) -> bool {
        self.footprint_at(front)
            .any(|a| other.footprint().any(|b| a.distance(b) == 1))
    }

    /// Hit points of all living creatures together.
    pub fn total_hp(&self) -> i64 {
        if self.alive() {
            i64::from(self.count - 1) * i64::from(self.stats.hit_points) + i64::from(self.top_hp)
        } else {
            0
        }
    }

    fn buff_total(&self, kind: BuffKind) -> i32 {
        self.buffs
            .iter()
            .filter(|b| b.kind == kind)
            .fold(0, |sum, b| sum.saturating_add(b.amount))
    }

    /// Current speed including buffs, never below 1.
    pub fn speed(&self) -> i32 {
        self.stats
            .speed
            .saturating_add(self.buff_total(BuffKind::Speed))
            .max(1)
    }

    pub(crate) fn attack_bonus(&self) -> i32 {
        self.buff_total(BuffKind::Attack)
    }

    pub(crate) fn defense_bonus(&self) -> i32 {
        self.buff_total(BuffKind::Defense)
    }

    /// True if the stack has the ability and ammunition to shoot.
    pub fn can_shoot(&self) -> bool {
        self.stats.has(Ability::Ranged) && self.shots_left > 0
    }
}

#[derive(Clone, Debug)]
pub(crate) struct HeroState {
    pub attributes: Attributes,
    pub focus: i32,
    pub spells: Vec<SpellDef>,
    pub has_cast: bool,
    pub skills: Vec<Skill>,
}

/// Why a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ending {
    /// The losing side has no creatures left.
    Eliminated,
    /// The losing side's hero fled and survives. What happens to the creatures listed as that
    /// side's survivors is the caller's decision.
    Retreated,
    /// [`ROUND_LIMIT`] passed; the defender held.
    RoundLimit,
}

/// The result of a finished battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleOutcome {
    pub winner: Side,
    pub ending: Ending,
    /// Living creatures per side ([`Side::index`]), in their original army slots.
    pub survivors: [Army; 2],
    /// For the winner: total hit points of the loser's creatures that died.
    pub experience: u64,
    /// War machines still standing per side ([`Side::index`]).
    #[serde(default)]
    pub machines_left: [Vec<MachineKind>; 2],
    /// Focus each hero has left; `None` for a side without a hero.
    pub focus_left: [Option<i32>; 2],
}

/// A battle in progress. Cloning it (for look-ahead) also clones the random generator.
#[derive(Clone, Debug)]
pub struct Battle {
    pub(crate) stacks: Vec<BattleStack>,
    pub(crate) obstacles: Vec<Hex>,
    /// The obstacles that are a fort's wall.
    pub(crate) walls: Vec<Hex>,
    /// Extra defense a fort gives the defender.
    pub(crate) fort: i32,
    /// Walls, gate, towers and moat of a besieged town.
    pub(crate) siege: Option<crate::siege::Siege>,
    pub(crate) heroes: [Option<HeroState>; 2],
    /// Spells each side's hero has cast, in order, repeats included.
    pub(crate) cast_log: [Vec<SpellId>; 2],
    pub(crate) round: u32,
    pub(crate) queue: VecDeque<StackId>,
    pub(crate) waiting: VecDeque<StackId>,
    pub(crate) active: Option<StackId>,
    pub(crate) outcome: Option<BattleOutcome>,
    pub(crate) rng: ChaCha8Rng,
}

impl Battle {
    /// All stacks, destroyed ones included; `StackId(n)` is element `n`.
    pub fn stacks(&self) -> &[BattleStack] {
        &self.stacks
    }

    /// The stack with this id.
    pub fn stack(&self, id: StackId) -> Option<&BattleStack> {
        self.stacks.get(id.0)
    }

    /// The living stack covering `hex`.
    pub fn stack_at(&self, hex: Hex) -> Option<&BattleStack> {
        self.stacks
            .iter()
            .find(|s| s.alive() && s.footprint().any(|h| h == hex))
    }

    /// Impassable hexes.
    pub fn obstacles(&self) -> &[Hex] {
        &self.obstacles
    }

    /// The part of [`Battle::obstacles`] that is a fort's wall; empty without a fort.
    pub fn walls(&self) -> &[Hex] {
        &self.walls
    }

    /// Extra defense every stack of `side` gets from fighting behind a fort.
    pub fn fort_bonus(&self, side: Side) -> i32 {
        match side {
            Side::Defender => self.fort,
            Side::Attacker => 0,
        }
    }

    /// Current round, starting at 1.
    pub fn round(&self) -> u32 {
        self.round
    }

    /// The stack that must act now; `None` once the battle is over.
    pub fn active(&self) -> Option<StackId> {
        self.active
    }

    /// The result, once the battle is over.
    pub fn outcome(&self) -> Option<&BattleOutcome> {
        self.outcome.as_ref()
    }

    /// Remaining focus of a side's hero.
    pub fn focus(&self, side: Side) -> Option<i32> {
        self.heroes[side.index()].as_ref().map(|h| h.focus)
    }

    /// Spells known by a side's hero (empty without one).
    pub fn spells(&self, side: Side) -> &[SpellDef] {
        self.heroes[side.index()]
            .as_ref()
            .map_or(&[], |h| h.spells.as_slice())
    }

    /// Spells `side`'s hero has cast so far, in order, repeats included.
    pub fn spells_cast(&self, side: Side) -> &[SpellId] {
        &self.cast_log[side.index()]
    }

    /// The rank of `kind` among the skills of `side`'s hero; 0 without a hero.
    pub fn skill_rank(&self, side: Side, kind: SkillKind) -> u8 {
        self.heroes[side.index()].as_ref().map_or(0, |h| realm_core::rank_in(&h.skills, kind))
    }

    pub(crate) fn active_stack(&self) -> Option<&BattleStack> {
        self.active.and_then(|id| self.stack(id))
    }

    pub(crate) fn living(&self, side: Side) -> impl Iterator<Item = &BattleStack> {
        self.stacks
            .iter()
            .filter(move |s| s.side == side && s.alive())
    }

    /// Living creature stacks of a side, war machines left out.
    pub(crate) fn creatures(&self, side: Side) -> impl Iterator<Item = &BattleStack> {
        self.living(side).filter(|s| !s.is_machine())
    }

    /// True if `side` has this war machine standing.
    pub fn has_machine(&self, side: Side, kind: MachineKind) -> bool {
        self.living(side).any(|s| s.machine == Some(kind))
    }

    pub(crate) fn has_adjacent_enemy(&self, stack: &BattleStack) -> bool {
        self.living(stack.side.opponent())
            .any(|e| stack.adjacent_from(stack.position, e))
    }
}
