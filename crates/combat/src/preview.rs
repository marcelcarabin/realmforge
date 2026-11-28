//! What an attack would do, worked out without rolling: for tooltips and for the AI.
//!
//! The preview follows the same steps as [`Battle::apply`]: the attacker first walks to the
//! hex it strikes from, then the blow lands, then the target answers if it can. Luck is left
//! out, so a lucky strike may do up to twice the previewed damage.

use crate::damage::LONG_RANGE;
use crate::state::{Battle, BattleStack, StackId};
use realm_core::{Ability, Hex, SkillKind, VOLLEY_FULL_RANGE_RANK};

/// Why a shot would do half damage. Only one halving ever applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weakened {
    /// The target is more than [`LONG_RANGE`] hexes away.
    Distance,
    /// An enemy stands next to the shooter.
    Pressed,
    /// The shot crosses an intact siege wall or tower.
    Wall,
}

/// Whether the target would strike back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It survives every possible roll and will strike back for this much damage.
    Certain { damage: (u64, u64) },
    /// It strikes back for this much unless the blow destroys it.
    IfItSurvives { damage: (u64, u64) },
    /// It cannot: see the reason.
    Never(NoAnswer),
}

/// Why a target cannot strike back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    /// Shots are never answered.
    Shot,
    /// The attacker is `Unanswerable`.
    Unanswerable,
    /// It has already struck back this round.
    Spent,
    /// Even the weakest blow destroys it.
    Destroyed,
    /// War machines never strike back.
    Machine,
}

/// The expected result of one attack, as [`Battle::preview_attack`] works it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub attacker: StackId,
    pub target: StackId,
    /// Lowest and highest damage of the blow, before luck.
    pub damage: (u64, u64),
    /// Creatures killed by the lowest and the highest damage.
    pub kills: (u32, u32),
    pub answer: Answer,
    /// Set for a shot that would be halved.
    pub weakened: Option<Weakened>,
    /// A second enemy that a `Cleave` blow would also strike.
    pub cleaves: Option<StackId>,
}

impl BattleStack {
    /// True if this stack can still strike back this round.
    pub fn can_retaliate(&self) -> bool {
        self.alive() && !self.is_machine() && (!self.retaliated || self.stats.has(Ability::Vigilant))
    }
}

impl Battle {
    /// Why a shot by `shooter` at `target` from where it stands would be halved, if it would.
    pub fn shot_weakness(&self, shooter: &BattleStack, target: &BattleStack) -> Option<Weakened> {
        let range = shooter
            .footprint()
            .flat_map(|a| target.footprint().map(move |b| a.distance(b)))
            .min()
            .unwrap_or(0);
        // Volley Drill at its top rank keeps long shots at full strength.
        let full_range = self.skill_rank(shooter.side, SkillKind::Volley) >= VOLLEY_FULL_RANGE_RANK;
        if range > LONG_RANGE && !full_range {
            Some(Weakened::Distance)
        } else if self.has_adjacent_enemy(shooter) {
            Some(Weakened::Pressed)
        } else if self.shot_crosses_wall(shooter, target) {
            Some(Weakened::Wall)
        } else {
            None
        }
    }

    /// What `attacker` striking `target` would do: in melee from `Some(hex)` (where its front
    /// would stand; it may be where it already is), or a shot with `None`. Gives `None` if
    /// either stack is missing or dead, or both are on the same side. It does not check that
    /// the attack is legal: use [`Battle::legal_actions`] for that.
    pub fn preview_attack(&self, attacker: StackId, target: StackId, from: Option<Hex>) -> Option<Preview> {
        let mut striker = self.stack(attacker).filter(|s| s.alive())?.clone();
        let victim = self.stack(target).filter(|s| s.alive() && s.side != striker.side)?;
        if let Some(hex) = from {
            striker.position = hex;
        }
        let weakened = match from {
            None => self.shot_weakness(&striker, victim),
            Some(_) => None,
        };
        let (low, high) = self.damage_range(&striker, victim, from.is_none());
        let kills = (victim.kills_from(low), victim.kills_from(high));
        let answer = match from {
            None => Answer::Never(NoAnswer::Shot),
            Some(_) if victim.is_machine() => Answer::Never(NoAnswer::Machine),
            Some(_) if striker.stats.has(Ability::Unanswerable) => Answer::Never(NoAnswer::Unanswerable),
            Some(_) if !victim.can_retaliate() => Answer::Never(NoAnswer::Spent),
            Some(_) if kills.0 >= victim.count => Answer::Never(NoAnswer::Destroyed),
            Some(_) => {
                // The answer comes after the walk (the moat may weaken the attacker) and is
                // struck by whoever survived the blow: most after the weakest one.
                let after = |damage: u64| {
                    let mut left = victim.clone();
                    left.take_damage(damage);
                    left
                };
                let strongest = self.damage_range(&after(low), &striker, false).1;
                // A lucky blow doubles the damage, and may leave no one to answer.
                let worst = if striker.luck > 0 { high.saturating_mul(2) } else { high };
                let survivors = after(worst);
                if survivors.alive() {
                    let weakest = self.damage_range(&survivors, &striker, false).0;
                    Answer::Certain { damage: (weakest, strongest) }
                } else {
                    // At worst a single creature is left standing.
                    let last = after(victim.total_hp().saturating_sub(1).unsigned_abs());
                    let weakest = self.damage_range(&last, &striker, false).0;
                    Answer::IfItSurvives { damage: (weakest, strongest) }
                }
            }
        };
        let cleaves = from.and_then(|_| self.cleave_victim_of(&striker, victim));
        Some(Preview {
            attacker,
            target,
            damage: (low, high),
            kills,
            answer,
            weakened,
            cleaves,
        })
    }
}
