//! Hero spellcasting.
//!
//! A hero casts at most once per round, paying the spell's focus cost. Effects:
//! - `Damage` / `Heal`: `base + per_arcana * arcana` hit points (never negative). Healing
//!   revives dead creatures of a surviving stack, up to its starting count.
//! - Buffs: add `amount`, lasting `rounds + arcana / 4` rounds counting the current one.
//!   Recasting a spell refreshes its buff instead of stacking it.
//! - `Stun`: the target loses its next turn.
//! - `Map` spells belong to the adventure map and cannot be cast in battle.
//!
//! A hero's Warding gives each of its stacks a chance to shrug off every spell the enemy
//! casts on it (see [`realm_core::WARDING_PERCENT`]); `Hex` spells the side casts itself are
//! never resisted.
//!
//! `Spellproof` stacks cannot be targeted and are skipped by area spells. `Hex` spells hit
//! friend and foe alike. If an area spell destroys both armies, the caster loses.

use crate::actions::{Action, ActionError, CastTarget};
use crate::event::BattleEvent;
use crate::field::{all_hexes, in_bounds};
use crate::state::{Battle, BattleStack, Buff, BuffKind, Side, StackId};
use rand::Rng;
use realm_core::{Ability, SkillKind, SpellDef, SpellEffect, SpellId, SpellTarget, WARDING_PERCENT};

/// Hit points dealt or restored by a `Damage` or `Heal` formula.
pub(crate) fn spell_power(base: i32, per_arcana: i32, arcana: i32) -> u64 {
    let total =
        i64::from(base).saturating_add(i64::from(per_arcana).saturating_mul(i64::from(arcana)));
    total.max(0).unsigned_abs()
}

fn affectable(stack: &BattleStack) -> bool {
    stack.alive() && !stack.stats.has(Ability::Spellproof)
}

impl Battle {
    /// The side's spell, if its hero knows it and can cast it right now.
    pub(crate) fn castable(&self, side: Side, id: &SpellId) -> Result<&SpellDef, ActionError> {
        let hero = self.heroes[side.index()]
            .as_ref()
            .ok_or(ActionError::NoHero)?;
        let spell = hero
            .spells
            .iter()
            .find(|s| &s.id == id)
            .ok_or(ActionError::UnknownSpell)?;
        if hero.has_cast {
            return Err(ActionError::AlreadyCast);
        }
        if hero.focus < spell.focus_cost {
            return Err(ActionError::NotEnoughFocus);
        }
        Ok(spell)
    }

    /// Stacks a cast would affect; empty when the aim is invalid.
    pub(crate) fn spell_victims(
        &self,
        side: Side,
        spell: &SpellDef,
        target: CastTarget,
    ) -> Vec<StackId> {
        let pick = |keep: &dyn Fn(&BattleStack) -> bool| -> Vec<StackId> {
            self.stacks
                .iter()
                .filter(|s| affectable(s) && keep(s))
                .map(|s| s.id)
                .collect()
        };
        match (spell.target, target) {
            (SpellTarget::Ally, CastTarget::Stack(id)) => pick(&|s| s.id == id && s.side == side),
            (SpellTarget::Enemy, CastTarget::Stack(id)) => pick(&|s| s.id == id && s.side != side),
            (SpellTarget::AllAllies, CastTarget::All) => pick(&|s| s.side == side),
            (SpellTarget::AllEnemies, CastTarget::All) => pick(&|s| s.side != side),
            (SpellTarget::Hex, CastTarget::Hex(centre)) if in_bounds(centre) => {
                pick(&|s| s.footprint().any(|h| h.distance(centre) <= 1))
            }
            _ => Vec::new(),
        }
    }

    /// Every aim worth trying for a spell.
    pub(crate) fn spell_aims(&self, spell: &SpellDef) -> Vec<CastTarget> {
        match spell.target {
            SpellTarget::Ally | SpellTarget::Enemy => self
                .stacks
                .iter()
                .map(|s| CastTarget::Stack(s.id))
                .collect(),
            SpellTarget::AllAllies | SpellTarget::AllEnemies => vec![CastTarget::All],
            SpellTarget::Hex => all_hexes().map(CastTarget::Hex).collect(),
            // Adventure-map spells have nothing to aim at in battle.
            SpellTarget::Map => Vec::new(),
        }
    }

    pub(crate) fn legal_casts(&self, side: Side) -> Vec<Action> {
        let mut actions = Vec::new();
        for spell in self.spells(side) {
            if self.castable(side, &spell.id).is_err() {
                continue;
            }
            for target in self.spell_aims(spell) {
                if !self.spell_victims(side, spell, target).is_empty() {
                    actions.push(Action::Cast {
                        spell: spell.id.clone(),
                        target,
                    });
                }
            }
        }
        actions
    }

    pub(crate) fn cast(
        &mut self,
        side: Side,
        id: &SpellId,
        target: CastTarget,
        events: &mut Vec<BattleEvent>,
    ) -> Result<(), ActionError> {
        let spell = self.castable(side, id)?.clone();
        let victims = self.spell_victims(side, &spell, target);
        if victims.is_empty() {
            return Err(ActionError::BadSpellTarget);
        }
        let hero = self.heroes[side.index()]
            .as_mut()
            .ok_or(ActionError::NoHero)?;
        hero.focus = hero.focus.saturating_sub(spell.focus_cost);
        hero.has_cast = true;
        let arcana = hero.attributes.arcana;
        events.push(BattleEvent::SpellCast {
            side,
            spell: spell.id.clone(),
        });
        self.cast_log[side.index()].push(spell.id.clone());
        for victim in victims {
            if self.stacks[victim.0].side != side && self.wards_off(victim) {
                events.push(BattleEvent::SpellResisted { stack: victim });
                continue;
            }
            match spell.effect {
                SpellEffect::Damage { base, per_arcana } => {
                    self.hurt(victim, spell_power(base, per_arcana, arcana), events);
                }
                SpellEffect::Heal { base, per_arcana } => {
                    let (amount, revived) =
                        self.stacks[victim.0].heal(spell_power(base, per_arcana, arcana));
                    events.push(BattleEvent::Healed {
                        stack: victim,
                        amount,
                        revived,
                    });
                }
                SpellEffect::BuffAttack { amount, rounds }
                | SpellEffect::BuffDefense { amount, rounds }
                | SpellEffect::BuffSpeed { amount, rounds } => {
                    let kind = match spell.effect {
                        SpellEffect::BuffAttack { .. } => BuffKind::Attack,
                        SpellEffect::BuffDefense { .. } => BuffKind::Defense,
                        _ => BuffKind::Speed,
                    };
                    let bonus = (arcana.max(0) / 4).unsigned_abs();
                    let buff = Buff {
                        spell: spell.id.clone(),
                        kind,
                        amount,
                        rounds_left: u32::from(rounds).saturating_add(bonus),
                    };
                    self.buff(victim, buff, events);
                }
                SpellEffect::Stun => {
                    self.stacks[victim.0].stunned = true;
                    events.push(BattleEvent::Stunned { stack: victim });
                }
                // Never reached: a map spell has no victims in battle.
                SpellEffect::Map(_) => {}
            }
        }
        Ok(())
    }

    /// Rolls the Warding of `victim`'s hero against a hostile spell: true if it fails.
    fn wards_off(&mut self, victim: StackId) -> bool {
        let rank = self.skill_rank(self.stacks[victim.0].side, SkillKind::Warding);
        let chance = WARDING_PERCENT[usize::from(rank.min(3))];
        chance > 0 && self.rng.gen_range(0..100) < chance
    }

    fn buff(&mut self, id: StackId, buff: Buff, events: &mut Vec<BattleEvent>) {
        if buff.rounds_left == 0 {
            return;
        }
        events.push(BattleEvent::BuffApplied {
            stack: id,
            kind: buff.kind,
            amount: buff.amount,
            rounds: buff.rounds_left,
        });
        let buffs = &mut self.stacks[id.0].buffs;
        buffs.retain(|b| b.spell != buff.spell);
        buffs.push(buff);
    }
}
