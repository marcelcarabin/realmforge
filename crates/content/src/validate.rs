//! Consistency checks run once at load time: unique ids, resolvable references and structural rules.

use crate::content::Content;
use crate::defs::{BuildingDef, BuildingEffect};
use crate::error::ContentError;
use realm_core::{Ability, Bonus, Perk, Slot, ResourceKind, SpellDef, UnitStats};
use std::collections::{HashMap, HashSet};

/// Highest creature tier and dwelling tier.
pub const MAX_TIER: u8 = 7;
/// Highest spell level and spell guild level.
pub const MAX_SPELL_LEVEL: u8 = 4;
/// Highest fortification level.
pub const MAX_FORTIFICATION: u8 = 3;

impl Content {
    /// Checks that ids are unique, every reference resolves and the structural rules hold.
    pub fn validate(&self) -> Result<(), ContentError> {
        check_unique("faction", self.factions.iter().map(|f| f.id.as_str()))?;
        check_unique("unit", self.units.iter().chain(self.upgrades.iter().map(|u| &u.unit)).map(|u| u.id.as_str()))?;
        check_unique("building", self.buildings.iter().map(|b| b.id.as_str()))?;
        check_unique("spell", self.spells.iter().map(|s| s.id.as_str()))?;
        check_unique("hero", self.heroes.iter().map(|h| h.id.as_str()))?;
        check_unique("artifact", self.artifacts.iter().map(|a| a.id.as_str()))?;
        for a in &self.artifacts {
            if !(1..=3).contains(&a.rarity) {
                return Err(invalid(format!("artifact `{}` has rarity {}, expected 1..=3", a.id, a.rarity)));
            }
        }
        self.check_sets()?;

        for faction in &self.factions {
            let owner = format!("faction `{}`", faction.id);
            for unit_id in &faction.units {
                let unit = self.unit(unit_id).ok_or_else(|| unknown("unit", unit_id, &owner))?;
                if unit.faction != faction.id {
                    return Err(invalid(format!("{owner} lists `{}`, which belongs to `{}`", unit_id, unit.faction)));
                }
            }
            let owned = self.units_of(&faction.id).count();
            if owned != faction.units.len() {
                return Err(invalid(format!("{owner} lists {} units but has {owned}", faction.units.len())));
            }
            for class in [realm_core::HeroClass::Warden, realm_core::HeroClass::Mystic] {
                let n = faction.classes.iter().filter(|c| c.class == class).count();
                if n != 1 {
                    return Err(invalid(format!("{owner} must describe class {class:?} exactly once, not {n} times")));
                }
            }
            for c in &faction.classes {
                let w = c.attribute_weights;
                if [w.might, w.ward, w.arcana, w.lore].iter().any(|&v| v < 0) || w.might + w.ward + w.arcana + w.lore <= 0 {
                    return Err(invalid(format!("{owner} class `{}` needs non-negative attribute weights", c.title)));
                }
                check_unique("class skill weight", c.skill_weights.iter().map(|(k, _)| k.name()))?;
            }
            let mut tiers: Vec<u8> = faction.units.iter().filter_map(|u| self.unit(u)).map(|u| u.tier).collect();
            tiers.sort_unstable();
            if tiers != (1..=MAX_TIER).collect::<Vec<u8>>() {
                return Err(invalid(format!("{owner} must have exactly one unit of each tier 1..={MAX_TIER}")));
            }
        }

        for unit in &self.units {
            self.check_unit(unit)?;
        }
        self.check_upgrades()?;
        for building in &self.buildings {
            self.check_building_refs(building)?;
        }
        check_building_cycles(self)?;
        for spell in &self.spells {
            check_spell(spell)?;
        }
        for hero in &self.heroes {
            let owner = format!("hero `{}`", hero.id);
            if self.faction(&hero.faction).is_none() {
                return Err(unknown("faction", &hero.faction, &owner));
            }
            for spell in &hero.starting_spells {
                if self.spell(spell).is_none() {
                    return Err(unknown("spell", spell, &owner));
                }
            }
            match hero.specialty.as_ref().map(|s| &s.perk) {
                Some(Perk::Creature { unit, .. }) => {
                    let stats = self.units.iter().find(|u| &u.id == unit).ok_or_else(|| unknown("unit", unit, &owner))?;
                    if stats.faction != hero.faction {
                        return Err(invalid(format!("{owner} specialises in `{unit}` of another faction")));
                    }
                }
                Some(Perk::Spell { spell, .. }) if self.spell(spell).is_none() => {
                    return Err(unknown("spell", spell, &owner));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Each upgrade improves one base creature, keeps its faction and tier, costs at least as
    /// much of everything, and its dwelling has an upgrade building to unlock it.
    fn check_upgrades(&self) -> Result<(), ContentError> {
        let mut seen = HashSet::new();
        for up in &self.upgrades {
            let owner = format!("upgrade `{}`", up.unit.id);
            let base = self.units.iter().find(|u| u.id == up.from).ok_or_else(|| unknown("unit", &up.from, &owner))?;
            if !seen.insert(up.from.as_str()) {
                return Err(invalid(format!("`{}` has more than one upgrade", up.from)));
            }
            if base.faction != up.unit.faction || base.tier != up.unit.tier {
                return Err(invalid(format!("{owner} must keep the faction and tier of `{}`", up.from)));
            }
            if ResourceKind::ALL.iter().any(|&k| up.unit.cost.get(k) < base.cost.get(k)) {
                return Err(invalid(format!("{owner} must cost at least as much as `{}`", up.from)));
            }
            self.check_unit(&up.unit)?;
            let unlocked = self.buildings.iter().any(|b| {
                b.faction.as_ref() == Some(&base.faction)
                    && matches!(b.effect, BuildingEffect::DwellingUpgrade { tier, .. } if tier == base.tier)
            });
            if !unlocked {
                return Err(invalid(format!("{owner} has no dwelling upgrade building to unlock it")));
            }
        }
        for b in &self.buildings {
            if let BuildingEffect::DwellingUpgrade { tier, .. } = b.effect {
                if b.faction.is_none() {
                    return Err(invalid(format!("building `{}` upgrades a dwelling but has no faction", b.id)));
                }
                let needs_dwelling = b.requires.iter().filter_map(|r| self.building(r)).any(|r| {
                    r.faction == b.faction && r.effect == BuildingEffect::Dwelling { tier }
                });
                if !needs_dwelling {
                    return Err(invalid(format!("building `{}` must require the tier {tier} dwelling", b.id)));
                }
            }
        }
        Ok(())
    }

    /// Every set an artifact names exists; each set has two or more pieces that can all be
    /// worn at once, and a bonus worth the trouble.
    fn check_sets(&self) -> Result<(), ContentError> {
        check_unique("artifact set", self.sets.iter().map(|s| s.id.as_str()))?;
        for a in &self.artifacts {
            if let Some(set) = a.set.as_ref().filter(|id| self.set(id).is_none()) {
                return Err(unknown("artifact set", set, &format!("artifact `{}`", a.id)));
            }
        }
        for set in &self.sets {
            let kinds: Vec<_> = self.pieces_of(&set.id).map(|a| a.slot).collect();
            if kinds.len() < 2 || set.bonus == Bonus::default() {
                return Err(invalid(format!("set `{}` needs two or more pieces and a bonus", set.id)));
            }
            let places = |kind| Slot::ALL.iter().filter(|s| s.kind() == kind).count();
            if kinds.iter().any(|&k| kinds.iter().filter(|&&other| other == k).count() > places(k)) {
                return Err(invalid(format!("set `{}` cannot be worn whole", set.id)));
            }
        }
        Ok(())
    }

    fn check_unit(&self, unit: &UnitStats) -> Result<(), ContentError> {
        let owner = format!("unit `{}`", unit.id);
        if self.faction(&unit.faction).is_none() {
            return Err(unknown("faction", &unit.faction, &owner));
        }
        if !(1..=MAX_TIER).contains(&unit.tier) {
            return Err(invalid(format!("{owner} has tier {}, expected 1..={MAX_TIER}", unit.tier)));
        }
        if unit.hit_points <= 0 || unit.speed <= 0 {
            return Err(invalid(format!("{owner} needs positive hit points and speed")));
        }
        if unit.damage_min < 0 || unit.damage_min > unit.damage_max {
            return Err(invalid(format!("{owner} has a damage range that is empty or negative")));
        }
        if unit.has(Ability::Ranged) != (unit.shots > 0) {
            return Err(invalid(format!("{owner} must have shots > 0 exactly when it is Ranged")));
        }
        let mut seen = HashSet::new();
        if !unit.abilities.iter().all(|a| seen.insert(*a)) {
            return Err(invalid(format!("{owner} lists an ability twice")));
        }
        Ok(())
    }

    fn check_building_refs(&self, building: &BuildingDef) -> Result<(), ContentError> {
        let owner = format!("building `{}`", building.id);
        if let Some(faction) = &building.faction {
            if self.faction(faction).is_none() {
                return Err(unknown("faction", faction, &owner));
            }
        }
        for req in &building.requires {
            if self.building(req).is_none() {
                return Err(unknown("building", req, &owner));
            }
        }
        match building.effect {
            BuildingEffect::Dwelling { tier } | BuildingEffect::DwellingUpgrade { tier, .. }
                if !(1..=MAX_TIER).contains(&tier) =>
            {
                Err(invalid(format!("{owner} has dwelling tier {tier}, expected 1..={MAX_TIER}")))
            }
            BuildingEffect::SpellGuild { level } if !(1..=MAX_SPELL_LEVEL).contains(&level) => {
                Err(invalid(format!("{owner} has guild level {level}, expected 1..={MAX_SPELL_LEVEL}")))
            }
            BuildingEffect::Fortification { level } if !(1..=MAX_FORTIFICATION).contains(&level) => {
                Err(invalid(format!("{owner} has fortification level {level}, expected 1..={MAX_FORTIFICATION}")))
            }
            BuildingEffect::Fortification { level } if level > 1 => {
                // Each level is built on the one below it.
                let below = building.requires.iter().filter_map(|r| self.building(r)).any(|r| {
                    r.faction == building.faction && r.effect == BuildingEffect::Fortification { level: level - 1 }
                });
                if below {
                    Ok(())
                } else {
                    Err(invalid(format!("{owner} must require the level {} fortification", level - 1)))
                }
            }
            _ => Ok(()),
        }
    }
}

fn check_spell(spell: &SpellDef) -> Result<(), ContentError> {
    if !(1..=MAX_SPELL_LEVEL).contains(&spell.level) {
        return Err(invalid(format!("spell `{}` has level {}, expected 1..={MAX_SPELL_LEVEL}", spell.id, spell.level)));
    }
    if spell.focus_cost <= 0 {
        return Err(invalid(format!("spell `{}` needs a positive focus cost", spell.id)));
    }
    if spell.on_map() != spell.map_effect().is_some() {
        return Err(invalid(format!("spell `{}`: a Map target goes with a Map effect, and only with one", spell.id)));
    }
    Ok(())
}

/// Rejects `requires` chains that loop back on themselves, since those buildings could never be built.
fn check_building_cycles(content: &Content) -> Result<(), ContentError> {
    let index: HashMap<&str, usize> =
        content.buildings.iter().enumerate().map(|(i, b)| (b.id.as_str(), i)).collect();
    // 0 = unvisited, 1 = on the current path, 2 = done.
    let mut state = vec![0u8; content.buildings.len()];
    for start in 0..content.buildings.len() {
        visit(content, &index, start, &mut state)?;
    }
    Ok(())
}

fn visit(
    content: &Content,
    index: &HashMap<&str, usize>,
    at: usize,
    state: &mut [u8],
) -> Result<(), ContentError> {
    if state[at] != 0 {
        return Ok(());
    }
    state[at] = 1;
    let building = &content.buildings[at];
    for req in &building.requires {
        let next = *index.get(req.as_str()).ok_or_else(|| unknown("building", req, &building.id.to_string()))?;
        if state[next] == 1 {
            return Err(invalid(format!("building requirements form a cycle through `{}`", building.id)));
        }
        visit(content, index, next, state)?;
    }
    state[at] = 2;
    Ok(())
}

fn check_unique<'a>(kind: &'static str, ids: impl Iterator<Item = &'a str>) -> Result<(), ContentError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ContentError::DuplicateId { kind, id: id.to_string() });
        }
    }
    Ok(())
}

fn unknown(kind: &'static str, id: &impl std::fmt::Display, referenced_by: &str) -> ContentError {
    ContentError::UnknownReference { kind, id: id.to_string(), referenced_by: referenced_by.to_string() }
}

fn invalid(message: String) -> ContentError {
    ContentError::Invalid(message)
}
