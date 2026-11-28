//! Hero progression: experience and levels, the class-weighted attribute each level raises,
//! the class-weighted skill choices it offers, and the skills that act once a battle is over
//! (Field Surgery and Insight).
//!
//! Every roll comes from the session's seeded sequence, so the same game always offers the
//! same choices.

use super::{experience_for_level, GameError, GameSession};
use realm_combat::{Battle, Side};
use realm_content::ClassDef;
use realm_core::{
    Attribute, Controller, HeroClass, HeroId, SkillKind, SpellId, UnitId, INSIGHT_MAX_LEVEL, INSIGHT_PERCENT,
    SURGERY_PERCENT,
};
use std::cmp::Reverse;

/// Skills with their class weights.
type Weighted = Vec<(SkillKind, u32)>;

impl GameSession {
    /// How `hero` grows: its faction's description of its class.
    pub fn hero_class(&self, hero: HeroId) -> ClassDef {
        self.world
            .hero(hero)
            .and_then(|h| self.content.hero_class(&h.def))
            .map_or_else(|| ClassDef::fallback(HeroClass::Warden), std::borrow::Cow::into_owned)
    }

    /// One of `items`, picked with chances in proportion to their weights; evenly when every
    /// weight is 0. `None` only for an empty list.
    fn pick_weighted<T: Copy>(&mut self, items: &[(T, u32)]) -> Option<T> {
        if items.is_empty() {
            return None;
        }
        let total: u64 = items.iter().map(|(_, w)| u64::from(*w)).sum();
        if total == 0 {
            return Some(items[self.roll(items.len() as u64) as usize].0);
        }
        let mut r = self.roll(total);
        for &(item, weight) in items {
            if r < u64::from(weight) {
                return Some(item);
            }
            r -= u64::from(weight);
        }
        None
    }

    /// Adds experience and applies level-ups; returns how many levels were gained.
    pub(super) fn grant_experience(&mut self, hero: HeroId, amount: u64) -> u32 {
        let Some(h) = self.world.hero(hero) else { return 0 };
        let learning = u64::from(h.skill_rank(SkillKind::Learning));
        let amount = self.week_experience(amount * (100 + 15 * learning) / 100);
        let start = h.level;
        let gains = self.raise_levels(hero, amount);
        for &gain in &gains {
            self.offer_skills(hero, Some(gain));
        }
        let gained = gains.len() as u32;
        if gained > 0 {
            let name = self.hero_name(hero);
            self.log(format!("{name} reaches level {}.", start + gained));
        }
        gained
    }

    /// Adds experience and raises levels; returns the attribute each new level raised,
    /// picked with the hero's class weights.
    fn raise_levels(&mut self, hero: HeroId, amount: u64) -> Vec<Attribute> {
        let class = self.hero_class(hero);
        let weights: Vec<(Attribute, u32)> = Attribute::ALL.iter().map(|&a| (a, class.attribute_weight(a))).collect();
        let mut gains = Vec::new();
        let Some(h) = self.world.hero_mut(hero) else { return gains };
        h.experience += amount;
        while self.world.hero(hero).is_some_and(|h| h.experience >= experience_for_level(h.level)) {
            let gain = self.pick_weighted(&weights).unwrap_or(Attribute::Might);
            if let Some(h) = self.world.hero_mut(hero) {
                h.level += 1;
                gain.raise(&mut h.attributes);
            }
            gains.push(gain);
        }
        gains
    }

    /// The skills `hero` could be offered now, each with its class weight: those it knows
    /// (to raise) and those it does not (to learn).
    fn weighted_pools(&self, hero: HeroId) -> (Weighted, Weighted) {
        let Some(h) = self.world.hero(hero) else { return (Vec::new(), Vec::new()) };
        let class = self.hero_class(hero);
        let (known, fresh): (Vec<_>, Vec<_>) =
            h.learnable().into_iter().map(|k| (k, class.skill_weight(k))).partition(|&(k, _)| h.skill_rank(k) > 0);
        (known, fresh)
    }

    /// Rolls a level-up choice of two skills for `hero`, weighted by its class. Usually one
    /// raises a skill it knows and one is new.
    pub(super) fn roll_offer(&mut self, hero: HeroId) -> Vec<SkillKind> {
        let (known, fresh) = self.weighted_pools(hero);
        let mut offer = Vec::new();
        if !known.is_empty() && !fresh.is_empty() && self.roll(3) != 0 {
            offer.extend(self.pick_weighted(&known));
            offer.extend(self.pick_weighted(&fresh));
        } else {
            let mut pool: Vec<_> = known.into_iter().chain(fresh).collect();
            while offer.len() < 2 {
                let Some(pick) = self.pick_weighted(&pool) else { break };
                pool.retain(|&(k, _)| k != pick);
                offer.push(pick);
            }
        }
        offer
    }

    /// Queues a level-up choice of two skills; `gain` is the attribute that level raised.
    /// Computer heroes choose at once, see [`GameSession::preferred_skill`].
    fn offer_skills(&mut self, hero: HeroId, gain: Option<Attribute>) {
        let offer = self.roll_offer(hero);
        if offer.is_empty() {
            return;
        }
        let Some(owner) = self.world.hero(hero).map(|h| h.owner) else { return };
        if self.controller(owner) == Controller::Computer {
            if let Some(pick) = self.preferred_skill(hero, &offer) {
                self.apply_skill(hero, pick);
            }
        } else if let Some(h) = self.world.hero_mut(hero) {
            // Old saves may hold offers without a recorded gain: keep the two lists in step.
            h.level_gains.resize(h.skill_offers.len(), None);
            h.skill_offers.push(offer);
            h.level_gains.push(gain);
        }
    }

    /// The skill a computer hero takes from `offer`: the one its class weighs most, raising
    /// one it knows when that ties, and the first offered after that. `None` for an empty
    /// offer or an unknown hero.
    pub fn preferred_skill(&self, hero: HeroId, offer: &[SkillKind]) -> Option<SkillKind> {
        let h = self.world.hero(hero)?;
        let class = self.hero_class(hero);
        offer
            .iter()
            .copied()
            .enumerate()
            .max_by_key(|&(i, k)| (class.skill_weight(k), h.skill_rank(k) > 0, Reverse(i)))
            .map(|(_, k)| k)
    }

    fn apply_skill(&mut self, hero: HeroId, kind: SkillKind) {
        let Some(h) = self.world.hero_mut(hero) else { return };
        if !h.learn(kind) {
            return;
        }
        let rank = h.skill_rank(kind);
        let (owner, at, sight) = (h.owner, h.position, realm_adventure::hero_sight(h));
        if kind == SkillKind::Scouting {
            self.world.reveal(owner, at, sight);
        }
        let name = self.hero_name(hero);
        let verb = if rank == 1 { "learns" } else { "improves" };
        self.log(format!("{name} {verb} {} ({}).", kind.name(), realm_core::rank_name(rank)));
    }

    /// Rolls waiting level-up choices again if any offers a skill `hero` can no longer take.
    pub(super) fn mend_skill_offers(&mut self, hero: HeroId) {
        let Some(h) = self.world.hero_mut(hero) else { return };
        let able = h.learnable();
        if h.skill_offers.iter().all(|offer| offer.iter().all(|k| able.contains(k))) {
            return;
        }
        let owed = std::mem::take(&mut h.skill_offers).len();
        let gains = std::mem::take(&mut h.level_gains);
        for i in 0..owed {
            self.offer_skills(hero, gains.get(i).copied().flatten());
        }
    }

    /// Settles the hero's oldest level-up choice with `kind`, which must be on offer.
    pub fn choose_skill(&mut self, hero: HeroId, kind: SkillKind) -> Result<(), GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        if !h.skill_offers.first().is_some_and(|o| o.contains(&kind)) {
            return Err(GameError::NoSkillChoice);
        }
        let (later, gains) = match self.world.hero_mut(hero) {
            Some(h) => {
                h.skill_offers.remove(0);
                if !h.level_gains.is_empty() {
                    h.level_gains.remove(0);
                }
                (std::mem::take(&mut h.skill_offers).len(), std::mem::take(&mut h.level_gains))
            }
            None => (0, Vec::new()),
        };
        self.apply_skill(hero, kind);
        // Later choices were rolled before this one; roll them again against what the hero
        // knows now, so none offers a skill it can no longer take.
        for i in 0..later {
            self.offer_skills(hero, gains.get(i).copied().flatten());
        }
        Ok(())
    }

    /// Field Surgery: after a won battle, part of the creatures `hero`'s side lost rejoin.
    pub(super) fn field_surgery(&mut self, hero: HeroId, battle: &Battle, side: Side) {
        let Some(rank) = self.world.hero(hero).map(|h| h.skill_rank(SkillKind::FieldSurgery)) else { return };
        let percent = SURGERY_PERCENT[usize::from(rank.min(3))];
        if percent == 0 {
            return;
        }
        let mut lost: Vec<(UnitId, u32)> = Vec::new();
        for s in battle.stacks().iter().filter(|s| s.side == side && !s.is_machine()) {
            let n = s.initial_count.saturating_sub(s.count);
            match lost.iter_mut().find(|(u, _)| *u == s.stats.id) {
                Some((_, total)) => *total += n,
                None => lost.push((s.stats.id.clone(), n)),
            }
        }
        let mut saved = 0;
        if let Some(h) = self.world.hero_mut(hero) {
            for (unit, n) in lost {
                let back = (u64::from(n) * percent / 100) as u32;
                if back > 0 && h.army.add(&unit, back) {
                    saved += back;
                }
            }
        }
        if saved > 0 {
            let name = self.hero_name(hero);
            self.log(format!("{name}'s field surgeons return {saved} of the fallen to the ranks."));
        }
    }

    /// Insight: `hero`, which fought on `side`, may learn spells the other side cast.
    pub(super) fn battle_insight(&mut self, hero: HeroId, battle: &Battle, side: Side) {
        let Some(h) = self.world.hero(hero) else { return };
        let rank = usize::from(h.skill_rank(SkillKind::Insight).min(3));
        if rank == 0 {
            return;
        }
        let mut seen: Vec<SpellId> = Vec::new();
        for id in battle.spells_cast(side.opponent()) {
            if !seen.contains(id) && !h.spells.contains(id) {
                seen.push(id.clone());
            }
        }
        for id in seen {
            let Some((level, name)) = self.content.spell(&id).map(|s| (s.level, s.name.clone())) else { continue };
            if level > INSIGHT_MAX_LEVEL[rank] || self.roll(100) >= INSIGHT_PERCENT[rank] {
                continue;
            }
            if let Some(h) = self.world.hero_mut(hero) {
                h.spells.push(id);
            }
            let hero_name = self.hero_name(hero);
            self.log(format!("{hero_name} watched the foe closely and learns {name}."));
        }
    }
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
