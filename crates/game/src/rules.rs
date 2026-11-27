//! Glue: implements the logic crates' lookup traits on top of the loaded `Content`.

use realm_content::{BuildingEffect, Content};
use realm_core::{BuildingId, Resources, UnitId, UnitStats};
use realm_combat::UnitLookup;
use realm_town::TownRules;

/// Read-only view of the game content that the rule crates query.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub content: &'a Content,
}

impl<'a> Rules<'a> {
    pub fn new(content: &'a Content) -> Self {
        Self { content }
    }

    /// The unit a faction dwelling of `tier` recruits.
    fn faction_unit(&self, building: &BuildingId, tier: u8) -> Option<&'a UnitStats> {
        let faction = self.content.building(building)?.faction.as_ref()?;
        self.content.units_of(faction).find(|u| u.tier == tier)
    }
}

impl TownRules for Rules<'_> {
    fn building_cost(&self, b: &BuildingId) -> Option<Resources> {
        self.content.building(b).map(|d| d.cost)
    }

    fn building_requires(&self, b: &BuildingId) -> Vec<BuildingId> {
        self.content.building(b).map(|d| d.requires.clone()).unwrap_or_default()
    }

    fn dwelling_unit(&self, b: &BuildingId) -> Option<UnitId> {
        match self.content.building(b)?.effect {
            BuildingEffect::Dwelling { tier } => self.faction_unit(b, tier).map(|u| u.id.clone()),
            _ => None,
        }
    }

    fn growth_bonus(&self, dwelling: &BuildingId, building: &BuildingId) -> i32 {
        let (Some(d), Some(b)) = (self.content.building(dwelling), self.content.building(building)) else {
            return 0;
        };
        match (d.effect, b.effect) {
            (BuildingEffect::Dwelling { tier }, BuildingEffect::DwellingUpgrade { tier: up, growth_bonus })
                if tier == up && d.faction == b.faction => growth_bonus,
            _ => 0,
        }
    }

    fn income(&self, b: &BuildingId) -> Resources {
        match self.content.building(b).map(|d| d.effect) {
            Some(BuildingEffect::Income(r)) => r,
            _ => Resources::default(),
        }
    }

    fn unit(&self, u: &UnitId) -> Option<UnitStats> {
        self.content.unit(u).cloned()
    }
}

impl UnitLookup for Rules<'_> {
    fn unit(&self, id: &UnitId) -> Option<&UnitStats> {
        self.content.unit(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::{Tile, TownId};
    use realm_town::{build, start_of_week, Town};

    #[test]
    fn every_faction_can_build_its_first_dwelling_and_recruit() {
        let content = Content::load_embedded().expect("content loads");
        let rules = Rules::new(&content);
        for faction in &content.factions {
            let dwelling = content
                .buildings
                .iter()
                .find(|b| b.faction.as_ref() == Some(&faction.id) && b.effect == BuildingEffect::Dwelling { tier: 1 })
                .expect("tier 1 dwelling");
            assert!(rules.dwelling_unit(&dwelling.id).is_some(), "{} recruits a unit", dwelling.id);

            let mut town = Town::new(TownId(1), "T", faction.id.clone(), Tile::new(0, 0), None);
            let mut stock = Resources { gold: 1_000_000, timber: 1000, stone: 1000, aether: 100, glimmer: 100, brimsalt: 100 };
            // Build prerequisites first, one per day.
            let mut queue = vec![dwelling.id.clone()];
            while let Some(next) = queue.pop() {
                let missing: Vec<_> = rules.building_requires(&next).into_iter().filter(|r| !town.has_building(r)).collect();
                if missing.is_empty() {
                    town.built_today = false;
                    stock = build(&mut town, &next, &stock, &rules).expect("buildable");
                } else {
                    queue.push(next);
                    queue.extend(missing);
                }
            }
            start_of_week(&mut town, &rules);
            assert!(!town.available.is_empty(), "{} has recruits", faction.id);
        }
    }
}
