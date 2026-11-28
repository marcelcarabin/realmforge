//! The damage formulas.
//!
//! A blow's base damage is one roll in `damage_min..=damage_max` per attacking creature. For
//! stacks above [`MAX_ROLLS`] creatures, that many rolls are made and scaled up.
//!
//! With `gap = (attack + might + buffs) - (defense + ward + buffs + defend bonus)` the base is
//! multiplied by `100 + 4*gap` percent when `gap >= 0` (at most 220%), or `100 + 3*gap`
//! percent when negative (at least 40%). Shots are then halved if the nearest part of the
//! target is more than [`LONG_RANGE`] hexes away or an enemy stands next to the shooter (once,
//! even if both). A blow always does at least 1 damage.
//!
//! A fort adds its bonus to the defense of every defending creature. In a siege, a shot that
//! crosses an intact wall is halved too, and the moat lowers defense (see `siege`).
//!
//! Defending adds `max(2, defense / 5)` defense until the round ends.
//!
//! A hero's Volley Drill adds a percentage to every shot of its side, after all of the
//! above; a Master's shots are no longer halved by long range.

use crate::state::{Battle, BattleStack, Side};
use rand::Rng;
use realm_core::{SkillKind, VOLLEY_FULL_RANGE_RANK, VOLLEY_PERCENT};

/// Shots beyond this many hexes do half damage.
pub const LONG_RANGE: u32 = 10;
/// Most individual dice thrown for one blow.
const MAX_ROLLS: u32 = 100;

/// Percentage applied to base damage for an attack/defense gap.
pub(crate) fn modifier_percent(gap: i32) -> i64 {
    let gap = i64::from(gap);
    if gap >= 0 {
        100 + (gap * 4).min(120)
    } else {
        100 + (gap * 3).max(-60)
    }
}

pub(crate) fn defend_bonus(defense: i32) -> i32 {
    (defense / 5).max(2)
}

impl Battle {
    fn gap(&self, attacker: &BattleStack, target: &BattleStack) -> i32 {
        let might = self.heroes[attacker.side.index()]
            .as_ref()
            .map_or(0, |h| h.attributes.might);
        let ward = self.heroes[target.side.index()]
            .as_ref()
            .map_or(0, |h| h.attributes.ward);
        let attack = attacker
            .stats
            .attack
            .saturating_add(might)
            .saturating_add(attacker.attack_bonus());
        let guard = if target.defending {
            defend_bonus(target.stats.defense)
        } else {
            0
        };
        let defense = target
            .stats
            .defense
            .saturating_add(ward)
            .saturating_add(target.defense_bonus())
            .saturating_add(guard)
            .saturating_add(self.fort_bonus(target.side))
            .saturating_sub(self.moat_penalty(target));
        attack.saturating_sub(defense)
    }

    /// Whether a shot from `shooter` at `target` would be halved.
    pub(crate) fn shot_is_weakened(&self, shooter: &BattleStack, target: &BattleStack) -> bool {
        let range = shooter
            .footprint()
            .flat_map(|a| target.footprint().map(move |b| a.distance(b)))
            .min()
            .unwrap_or(0);
        let full_range = self.skill_rank(shooter.side, SkillKind::Volley) >= VOLLEY_FULL_RANGE_RANK;
        (range > LONG_RANGE && !full_range)
            || self.has_adjacent_enemy(shooter)
            || self.shot_crosses_wall(shooter, target)
    }

    fn scale(&self, base: i64, attacker: &BattleStack, target: &BattleStack, half: bool) -> u64 {
        let percent = modifier_percent(self.gap(attacker, target));
        let divisor = if half { 200 } else { 100 };
        (base.saturating_mul(percent) / divisor)
            .max(1)
            .unsigned_abs()
    }

    /// Lowest and highest damage one blow could do right now, e.g. for a UI tooltip.
    /// `shot` selects ranged penalties.
    pub fn damage_range(
        &self,
        attacker: &BattleStack,
        target: &BattleStack,
        shot: bool,
    ) -> (u64, u64) {
        let half = shot && self.shot_is_weakened(attacker, target);
        let count = i64::from(attacker.count);
        let volley = if shot { self.volley_percent(attacker.side) } else { 0 };
        let at = |die: i32| {
            let hit = self.scale(count.saturating_mul(i64::from(die)), attacker, target, half);
            with_percent(hit, volley)
        };
        (at(attacker.stats.damage_min), at(attacker.stats.damage_max))
    }

    /// Percent more damage that `side`'s shots do, from its hero's Volley Drill.
    pub(crate) fn volley_percent(&self, side: Side) -> i64 {
        VOLLEY_PERCENT[usize::from(self.skill_rank(side, SkillKind::Volley).min(3))]
    }

    /// Rolls the damage of one blow.
    pub(crate) fn roll_damage(&mut self, attacker: usize, target: usize, half: bool) -> u64 {
        let stats = &self.stacks[attacker].stats;
        let (low, high) = (stats.damage_min, stats.damage_max);
        let count = self.stacks[attacker].count;
        let rolls = count.min(MAX_ROLLS);
        let sum: i64 = (0..rolls)
            .map(|_| i64::from(self.rng.gen_range(low..=high)))
            .sum();
        // Widened so huge stacks cannot overflow while scaling the sample up.
        let base = i128::from(sum) * i128::from(count) / i128::from(rolls.max(1));
        let base = i64::try_from(base).unwrap_or(i64::MAX);
        self.scale(base, &self.stacks[attacker], &self.stacks[target], half)
    }
}

/// `damage` raised by `percent` percent.
pub(crate) fn with_percent(damage: u64, percent: i64) -> u64 {
    let factor = u64::try_from(100 + percent.max(0)).unwrap_or(100);
    damage.saturating_mul(factor) / 100
}

impl BattleStack {
    /// Creatures that would die if the stack took `damage`.
    pub(crate) fn kills_from(&self, damage: u64) -> u32 {
        self.vitals().take(damage, self.stats.hit_points)
    }

    fn vitals(&self) -> Vitals {
        Vitals {
            count: self.count,
            top_hp: self.top_hp,
        }
    }

    /// Removes hit points, wounding the top creature first. Returns creatures killed.
    pub(crate) fn take_damage(&mut self, damage: u64) -> u32 {
        let mut vitals = self.vitals();
        let killed = vitals.take(damage, self.stats.hit_points);
        self.count = vitals.count;
        self.top_hp = vitals.top_hp;
        killed
    }

    /// Restores hit points, reviving the dead up to the starting count. A destroyed stack
    /// cannot be healed. Returns `(hit points restored, creatures revived)`.
    pub(crate) fn heal(&mut self, amount: u64) -> (u64, u32) {
        if !self.alive() {
            return (0, 0);
        }
        let hp = i64::from(self.stats.hit_points);
        let before = self.total_hp();
        let full = i64::from(self.initial_count) * hp;
        let gain = i64::try_from(amount).unwrap_or(i64::MAX);
        let after = before.saturating_add(gain).min(full);
        let old_count = self.count;
        self.set_total_hp(after);
        ((after - before).unsigned_abs(), self.count - old_count)
    }

    fn set_total_hp(&mut self, total: i64) {
        let mut vitals = self.vitals();
        vitals.set_total(total, self.stats.hit_points);
        self.count = vitals.count;
        self.top_hp = vitals.top_hp;
    }
}

struct Vitals {
    count: u32,
    top_hp: i32,
}

impl Vitals {
    fn take(&mut self, damage: u64, hit_points: i32) -> u32 {
        if self.count == 0 {
            return 0;
        }
        let total = i64::from(self.count - 1) * i64::from(hit_points) + i64::from(self.top_hp);
        let damage = i64::try_from(damage).unwrap_or(i64::MAX);
        let before = self.count;
        self.set_total(total.saturating_sub(damage).max(0), hit_points);
        before - self.count
    }

    fn set_total(&mut self, total: i64, hit_points: i32) {
        let hp = i64::from(hit_points);
        // `total` never exceeds the starting stack's hit points, so both values fit.
        let count = (total + hp - 1) / hp;
        self.count = count as u32;
        self.top_hp = if count == 0 {
            0
        } else {
            (total - (count - 1) * hp) as i32
        };
    }
}
