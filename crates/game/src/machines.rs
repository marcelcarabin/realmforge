//! Morale, luck and war machines: where a battle side's values come from.
//!
//! Morale starts from the army's mix of factions: +1 when every creature is of one faction,
//! 0 for two, and -1 for every faction beyond two. The hero's artifacts and skills add to it
//! and give luck. Wild creatures guarding the map ignore morale and luck altogether.
//!
//! War machines are bought for gold at a town's Forge Yard by a hero standing in it, at most
//! one of each kind per hero. Machines destroyed in battle are lost.

use crate::session::{GameError, GameSession};
use realm_core::{Army, FactionId, Hero, HeroId, MachineKind, TownId};

/// Morale from how many factions an army mixes.
pub fn faction_morale(factions: usize) -> i32 {
    match factions {
        0 | 2 => 0,
        1 => 1,
        n => 2 - i32::try_from(n).unwrap_or(i32::MAX),
    }
}

impl GameSession {
    /// Morale and luck the army would fight with, led by `hero` (if any), before clamping to
    /// -3..=3 and 0..=3.
    pub fn army_spirit(&self, army: &Army, hero: Option<&Hero>) -> (i32, i32) {
        let mut factions: Vec<&FactionId> = army
            .stacks()
            .filter_map(|s| self.content.unit(&s.unit))
            .map(|u| &u.faction)
            .collect();
        factions.sort();
        factions.dedup();
        let bonus = hero.map(Hero::bonus).unwrap_or_default();
        let fortune = hero.map_or(0, |h| self.world.fortune(h.id));
        (faction_morale(factions.len()) + bonus.morale, bonus.luck + fortune)
    }

    /// The hero's morale and luck as battles would use them, clamped.
    pub fn hero_spirit(&self, hero: &Hero) -> (i32, i32) {
        let (morale, luck) = self.army_spirit(&hero.army, Some(hero));
        (realm_combat::clamp_morale(morale), realm_combat::clamp_luck(luck))
    }

    /// Buys a war machine for the hero, who must stand in one of its owner's towns that has
    /// a Forge Yard.
    pub fn buy_machine(&mut self, hero: HeroId, kind: MachineKind) -> Result<(), GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let (owner, position) = (h.owner, h.position);
        if h.machines.contains(&kind) {
            return Err(GameError::Machine("the hero already has one"));
        }
        let town = self
            .towns
            .iter()
            .find(|t| t.position == position && t.owner == Some(owner))
            .map(|t| t.id)
            .ok_or(GameError::Machine("the hero must be in one of your towns"))?;
        if !self.has_forge_yard(town) {
            return Err(GameError::Machine("the town needs a Forge Yard"));
        }
        let player = self.world.player_mut(owner).ok_or(GameError::NotYourTurn)?;
        if player.resources.gold < kind.cost() {
            return Err(GameError::Machine("not enough gold"));
        }
        player.resources.gold -= kind.cost();
        if let Some(h) = self.world.hero_mut(hero) {
            h.machines.push(kind);
            h.machines.sort();
        }
        let name = self.hero_name(hero);
        self.log(format!("{name} takes a {} from the Forge Yard.", kind.name()));
        Ok(())
    }

    /// Machines a hero standing in `town` could buy there now, ignoring gold.
    pub fn machines_for_sale(&self, town: TownId, hero: HeroId) -> Vec<MachineKind> {
        let Some(h) = self.world.hero(hero) else { return Vec::new() };
        let in_town = self.town(town).is_some_and(|t| t.position == h.position && t.owner == Some(h.owner));
        if !in_town || !self.has_forge_yard(town) {
            return Vec::new();
        }
        MachineKind::ALL.into_iter().filter(|k| !h.machines.contains(k)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::faction_morale;

    #[test]
    fn one_faction_lifts_morale_and_every_extra_one_beyond_two_lowers_it() {
        assert_eq!(faction_morale(0), 0);
        assert_eq!(faction_morale(1), 1);
        assert_eq!(faction_morale(2), 0);
        assert_eq!(faction_morale(3), -1);
        assert_eq!(faction_morale(5), -3);
    }
}
