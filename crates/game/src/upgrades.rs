//! Upgraded creatures: a dwelling's upgrade building lets its town recruit the better form of
//! the creature, and upgrade stacks of the base creature for the difference in price.

use crate::session::{GameError, GameSession};
use realm_content::BuildingEffect;
use realm_core::{HeroId, ResourceKind, Resources, TownId, UnitId};
use realm_town::RecruitError;

/// Whose army an upgrade touches: the town's garrison or a hero standing in the town.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Garrison,
    Hero(HeroId),
}

impl GameSession {
    /// Whether `town` has built the upgrade of the dwelling that recruits `base`.
    pub fn has_upgrade_for(&self, town: TownId, base: &UnitId) -> bool {
        let (Some(t), Some(unit)) = (self.town(town), self.content.unit(base)) else {
            return false;
        };
        t.faction == unit.faction
            && t.built.iter().filter_map(|b| self.content.building(b)).any(|b| {
                b.faction.as_ref() == Some(&unit.faction)
                    && matches!(b.effect, BuildingEffect::DwellingUpgrade { tier, .. } if tier == unit.tier)
            })
    }

    /// What the town recruits from its pool of `base`: the upgraded creature once its
    /// building stands, else `base` itself.
    pub fn recruit_choice(&self, town: TownId, base: &UnitId) -> UnitId {
        match self.content.upgrade_of(base) {
            Some(up) if self.has_upgrade_for(town, base) => up.id.clone(),
            _ => base.clone(),
        }
    }

    /// What upgrading `count` creatures of `base` costs: the difference in price.
    pub fn upgrade_cost(&self, base: &UnitId, count: u32) -> Option<Resources> {
        let from = self.content.unit(base)?;
        let to = self.content.upgrade_of(base)?;
        let mut each = to.cost - from.cost;
        for k in ResourceKind::ALL {
            *each.get_mut(k) = each.get(k).max(0);
        }
        Some(each.scaled(i64::from(count)))
    }

    /// Recruits upgraded creatures from the pool of their base creature, into the hero in the
    /// town or else the garrison.
    pub(crate) fn recruit_upgraded(&mut self, town: TownId, unit: &UnitId, count: u32) -> Result<(), GameError> {
        let owner = self.town(town).and_then(|t| t.owner).ok_or(GameError::UnknownTown)?;
        if owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let base = self.content.base_of(unit).cloned().ok_or(GameError::Recruit(RecruitError::NotAvailable))?;
        if !self.has_upgrade_for(town, &base) {
            return Err(GameError::Recruit(RecruitError::NotAvailable));
        }
        let t = self.town(town).ok_or(GameError::UnknownTown)?;
        let in_pool = t.pool_count(&base);
        if in_pool == 0 {
            return Err(GameError::Recruit(RecruitError::NotAvailable));
        }
        if count > in_pool {
            return Err(GameError::Recruit(RecruitError::NotEnoughInPool));
        }
        let cost = self.content.unit(unit).map(|u| u.cost.scaled(i64::from(count))).unwrap_or_default();
        let stock = self.world.player(owner).map(|p| p.resources).unwrap_or_default();
        if !stock.covers(&cost) {
            return Err(GameError::Recruit(RecruitError::CannotAfford));
        }
        let position = t.position;
        let visitor = self.world.heroes.iter().position(|h| h.position == position && h.owner == owner);
        let index = town.0 as usize;
        let army = match visitor {
            Some(i) => &mut self.world.heroes[i].army,
            None => &mut self.towns[index].garrison,
        };
        if !army.add(unit, count) {
            return Err(GameError::Recruit(RecruitError::ArmyFull));
        }
        let t = &mut self.towns[index];
        if let Some(entry) = t.available.iter_mut().find(|(u, _)| *u == base) {
            entry.1 -= count;
        }
        t.available.retain(|(_, n)| *n > 0);
        if let Some(p) = self.world.player_mut(owner) {
            p.resources -= cost;
        }
        Ok(())
    }

    /// Upgrades the stack in `slot` of the garrison or of a hero in the town, paying the
    /// difference in price: all of it, or as many creatures as the treasury covers. The
    /// upgraded creatures join a stack of their kind already there; a part upgraded alone
    /// needs a free slot. Returns how many creatures were upgraded.
    pub fn upgrade_stack(&mut self, town: TownId, holder: Holder, slot: usize) -> Result<u32, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let t = self.town(town).ok_or(GameError::UnknownTown)?;
        let owner = t.owner.filter(|&o| o == self.world.current_player).ok_or(GameError::NotYourTurn)?;
        let army = match holder {
            Holder::Garrison => &t.garrison,
            Holder::Hero(id) => {
                let h = self.world.hero(id).ok_or(GameError::UnknownHero)?;
                if h.owner != owner || h.position != t.position {
                    return Err(GameError::Transfer("the hero must be in the town"));
                }
                &h.army
            }
        };
        let stack = army
            .slots
            .get(slot)
            .cloned()
            .flatten()
            .ok_or(GameError::Transfer("that slot is empty"))?;
        let up = self.content.upgrade_of(&stack.unit).ok_or(GameError::Transfer("that creature has no upgrade"))?.id.clone();
        if !self.has_upgrade_for(town, &stack.unit) {
            return Err(GameError::Transfer("build the dwelling's upgrade first"));
        }
        let each = self.upgrade_cost(&stack.unit, 1).unwrap_or_default();
        let stock = self.world.player(owner).map(|p| p.resources).unwrap_or_default();
        let affordable = ResourceKind::ALL
            .into_iter()
            .filter(|&k| each.get(k) > 0)
            .map(|k| u32::try_from(stock.get(k).max(0) / each.get(k)).unwrap_or(u32::MAX))
            .min()
            .unwrap_or(u32::MAX);
        let n = affordable.min(stack.count);
        if n == 0 {
            return Err(GameError::Recruit(RecruitError::CannotAfford));
        }
        let joins = army.slots.iter().flatten().any(|s| s.unit == up);
        if n < stack.count && !joins && army.slots.iter().all(Option::is_some) {
            return Err(GameError::Transfer("no free slot for the upgraded creatures"));
        }
        let cost = each.scaled(i64::from(n));
        let army = match holder {
            Holder::Garrison => &mut self.towns[town.0 as usize].garrison,
            Holder::Hero(id) => &mut self.world.hero_mut(id).ok_or(GameError::UnknownHero)?.army,
        };
        if n == stack.count {
            army.slots[slot] = None;
        } else if let Some(s) = army.slots[slot].as_mut() {
            s.count -= n;
        }
        let upgraded = realm_core::Stack { unit: up.clone(), count: n };
        if let Some(s) = army.slots.iter_mut().flatten().find(|s| s.unit == up) {
            s.count += n;
        } else if army.slots[slot].is_none() {
            army.slots[slot] = Some(upgraded);
        } else if let Some(free) = army.slots.iter_mut().find(|s| s.is_none()) {
            *free = Some(upgraded);
        }
        if let Some(p) = self.world.player_mut(owner) {
            p.resources -= cost;
        }
        Ok(n)
    }

    /// Every stack in the town (garrison and visiting hero) that could be upgraded here, with
    /// what each costs.
    pub fn upgradable_stacks(&self, town: TownId) -> Vec<(Holder, usize, Resources)> {
        let Some(t) = self.town(town) else { return Vec::new() };
        let visitor = self.world.heroes.iter().find(|h| h.position == t.position && Some(h.owner) == t.owner);
        let armies = std::iter::once((Holder::Garrison, &t.garrison)).chain(visitor.map(|h| (Holder::Hero(h.id), &h.army)));
        let mut found = Vec::new();
        for (holder, army) in armies {
            for (slot, stack) in army.slots.iter().enumerate() {
                let Some(stack) = stack else { continue };
                if self.has_upgrade_for(town, &stack.unit) {
                    if let Some(cost) = self.upgrade_cost(&stack.unit, stack.count) {
                        found.push((holder, slot, cost));
                    }
                }
            }
        }
        found
    }

    /// Upgrades every stack in the town that the treasury can pay for, cheapest first; the
    /// last may be upgraded in part. Returns how many stacks were upgraded, wholly or in part.
    pub fn upgrade_all(&mut self, town: TownId) -> u32 {
        let mut done = 0;
        let mut todo = self.upgradable_stacks(town);
        todo.sort_by_key(|(_, _, cost)| cost.gold);
        for (holder, slot, _) in todo {
            if self.upgrade_stack(town, holder, slot).is_ok() {
                done += 1;
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{MapSize, NewGame, PlayerSetup};
    use realm_content::Content;
    use realm_core::{BuildingId, Controller, FactionId, PlayerId, Stack};

    fn game() -> (GameSession, TownId) {
        let content = Content::load_embedded().unwrap();
        let players = vec![
            PlayerSetup { name: "A".into(), faction: FactionId::new("emberkin"), controller: Controller::Human },
            PlayerSetup { name: "B".into(), faction: FactionId::new("tidewardens"), controller: Controller::Computer },
        ];
        let s = GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap();
        let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().id;
        (s, town)
    }

    const BASE: &str = "emberkin.cinderling";
    const UP: &str = "emberkin.cinder_warden";

    fn rich(s: &mut GameSession) {
        s.world.players[0].resources = Resources { gold: 100_000, timber: 100, stone: 100, aether: 50, glimmer: 50, brimsalt: 50 };
    }

    #[test]
    fn the_upgrade_building_unlocks_the_better_creature() {
        let (mut s, town) = game();
        rich(&mut s);
        let base = UnitId::new(BASE);
        assert_eq!(s.recruit_choice(town, &base), base);
        assert_eq!(s.recruit(town, &UnitId::new(UP), 1), Err(GameError::Recruit(RecruitError::NotAvailable)));
        s.build(town, &BuildingId::new("emberkin.upgrade_1")).unwrap();
        assert_eq!(s.recruit_choice(town, &base), UnitId::new(UP));
        let pool = s.town(town).unwrap().pool_count(&base);
        let gold = s.current_player().resources.gold;
        s.recruit(town, &UnitId::new(UP), 3).unwrap();
        assert_eq!(s.town(town).unwrap().pool_count(&base), pool - 3, "taken from the base pool");
        assert_eq!(s.current_player().resources.gold, gold - 3 * 50);
        assert!(s.town(town).unwrap().garrison.stacks().any(|st| st.unit.as_str() == UP && st.count == 3));
        assert_eq!(s.recruit(town, &UnitId::new(UP), pool), Err(GameError::Recruit(RecruitError::NotEnoughInPool)));
        // The base creature can still be had.
        s.recruit(town, &base, 1).unwrap();
    }

    #[test]
    fn stacks_upgrade_for_the_difference_and_merge() {
        let (mut s, town) = game();
        rich(&mut s);
        s.towns[town.0 as usize].garrison.slots[0] = Some(Stack { unit: UnitId::new(BASE), count: 10 });
        s.towns[town.0 as usize].garrison.slots[2] = Some(Stack { unit: UnitId::new(UP), count: 2 });
        assert!(s.upgrade_stack(town, Holder::Garrison, 0).is_err(), "no upgrade building yet");
        assert!(s.upgradable_stacks(town).is_empty());
        s.build(town, &BuildingId::new("emberkin.upgrade_1")).unwrap();
        assert_eq!(s.upgrade_cost(&UnitId::new(BASE), 10), Some(Resources::gold(100)));
        assert_eq!(s.upgradable_stacks(town).len(), 1);
        let gold = s.current_player().resources.gold;
        s.upgrade_stack(town, Holder::Garrison, 0).unwrap();
        assert_eq!(s.current_player().resources.gold, gold - 100);
        let g = &s.town(town).unwrap().garrison;
        assert!(g.slots[0].is_none());
        assert_eq!(g.slots[2], Some(Stack { unit: UnitId::new(UP), count: 12 }));
        assert!(s.upgrade_stack(town, Holder::Garrison, 2).is_err(), "already upgraded");
    }

    #[test]
    fn upgrading_a_visitor_needs_the_gold_and_the_hero_in_town() {
        let (mut s, town) = game();
        rich(&mut s);
        s.build(town, &BuildingId::new("emberkin.upgrade_1")).unwrap();
        let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let at = s.town(town).unwrap().position;
        let slot = s.world.hero(hero).unwrap().army.slots.iter().position(|x| x.as_ref().is_some_and(|x| x.unit.as_str() == BASE)).unwrap();
        s.world.hero_mut(hero).unwrap().position.x += 3;
        assert!(s.upgrade_stack(town, Holder::Hero(hero), slot).is_err(), "not in town");
        s.world.hero_mut(hero).unwrap().position = at;
        s.world.players[0].resources = Resources::default();
        assert_eq!(s.upgrade_stack(town, Holder::Hero(hero), slot), Err(GameError::Recruit(RecruitError::CannotAfford)));
        rich(&mut s);
        assert_eq!(s.upgrade_all(town), 1);
        assert_eq!(s.world.hero(hero).unwrap().army.slots[slot].as_ref().unwrap().unit.as_str(), UP);
    }

    #[test]
    fn a_stack_too_dear_to_upgrade_whole_is_upgraded_in_part() {
        let (mut s, town) = game();
        rich(&mut s);
        s.build(town, &BuildingId::new("emberkin.upgrade_1")).unwrap();
        s.towns[town.0 as usize].garrison = realm_core::Army::default();
        s.towns[town.0 as usize].garrison.add(&realm_core::UnitId::new(BASE), 10);
        let each = s.upgrade_cost(&realm_core::UnitId::new(BASE), 1).unwrap();
        s.world.players[0].resources = each.scaled(4);
        assert_eq!(s.upgrade_stack(town, Holder::Garrison, 0), Ok(4));
        let g = &s.towns[town.0 as usize].garrison;
        let count = |id: &str| g.slots.iter().flatten().find(|x| x.unit.as_str() == id).map_or(0, |x| x.count);
        assert_eq!((count(BASE), count(UP)), (6, 4));
        assert_eq!(s.world.players[0].resources, Resources::default());
        assert_eq!(s.upgrade_stack(town, Holder::Garrison, 0), Err(GameError::Recruit(RecruitError::CannotAfford)));
    }
}
