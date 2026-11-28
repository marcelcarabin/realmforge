//! Checks on the embedded game data: it loads, its references resolve, and the design rules hold.

use realm_content::{BuildingEffect, Content, ContentError, RonSources};
use realm_core::{Ability, BuildingId, FactionId, HeroClass, ResourceKind, SpellEffect, UnitId};
use std::collections::HashSet;

const FACTIONS: [&str; 3] = ["emberkin", "tidewardens", "thornfolk"];

fn content() -> Content {
    Content::load_embedded().expect("embedded content must load")
}

fn faction_id(name: &str) -> FactionId {
    FactionId::new(name)
}

#[test]
fn embedded_content_loads_with_expected_sizes() {
    let c = content();
    assert_eq!(c.factions.len(), 3);
    assert_eq!(c.units.len(), 21);
    assert_eq!(c.spells.len(), 17);
    assert_eq!(c.heroes.len(), 8);
    assert_eq!(c.buildings.len(), 64);
    assert_eq!(c.upgrades.len(), 21);
}

#[test]
fn every_creature_has_a_stronger_upgrade_unlocked_by_its_own_building() {
    let c = content();
    for base in &c.units {
        let up = c.upgrade_of(&base.id).unwrap_or_else(|| panic!("{} has an upgrade", base.id));
        assert_eq!((up.faction.clone(), up.tier), (base.faction.clone(), base.tier));
        assert!(up.attack > base.attack && up.hit_points > base.hit_points, "{} is stronger", up.id);
        assert!(up.cost.gold > base.cost.gold);
        assert_eq!(c.base_of(&up.id), Some(&base.id));
        assert_eq!(c.unit(&up.id), Some(up), "lookups find upgrades too");
        assert!(c.units_of(&base.faction).all(|u| u.id != up.id), "upgrades are not base units");
        let building = c
            .buildings
            .iter()
            .find(|b| b.faction.as_ref() == Some(&base.faction) && matches!(b.effect, BuildingEffect::DwellingUpgrade { tier, .. } if tier == base.tier))
            .expect("upgrade building");
        assert!(building.requires.iter().any(|r| r.as_str().ends_with(&format!("dwelling_{}", base.tier))));
    }
}

#[test]
fn every_hero_has_a_specialty_and_bad_ones_are_refused() {
    let c = content();
    assert!(c.heroes.iter().all(|h| h.specialty.is_some()));
    let mut parts = sources();
    let before = parts.4.clone();
    parts.4 = parts.4.replacen("emberkin.cinderling", "tidewardens.shoreling", 1);
    assert_ne!(parts.4, before);
    assert!(matches!(load(&parts), Err(ContentError::Invalid(_))), "a creature of another faction");
    parts.4 = before.replacen("\"ember_spark\", percent", "\"no_spell\", percent", 1);
    assert!(matches!(load(&parts), Err(ContentError::UnknownReference { .. })));
}

#[test]
fn ids_are_unique_within_each_kind() {
    let c = content();
    let unique = |ids: Vec<&str>| ids.iter().collect::<HashSet<_>>().len() == ids.len();
    assert!(unique(c.factions.iter().map(|f| f.id.as_str()).collect()));
    assert!(unique(c.units.iter().map(|u| u.id.as_str()).collect()));
    assert!(unique(c.buildings.iter().map(|b| b.id.as_str()).collect()));
    assert!(unique(c.spells.iter().map(|s| s.id.as_str()).collect()));
    assert!(unique(c.heroes.iter().map(|h| h.id.as_str()).collect()));
}

#[test]
fn every_reference_resolves() {
    let c = content();
    for f in &c.factions {
        for u in &f.units {
            assert!(c.unit(u).is_some(), "faction {} lists missing unit {u}", f.id);
        }
    }
    for b in &c.buildings {
        if let Some(f) = &b.faction {
            assert!(c.faction(f).is_some(), "building {} has missing faction {f}", b.id);
        }
        for r in &b.requires {
            assert!(c.building(r).is_some(), "building {} requires missing {r}", b.id);
        }
    }
    for h in &c.heroes {
        assert!(c.faction(&h.faction).is_some(), "hero {} has missing faction", h.id);
        for s in &h.starting_spells {
            assert!(c.spell(s).is_some(), "hero {} knows missing spell {s}", h.id);
        }
    }
    for u in &c.units {
        assert!(c.faction(&u.faction).is_some(), "unit {} has missing faction", u.id);
    }
}

#[test]
fn every_faction_has_one_unit_per_tier_1_to_7() {
    let c = content();
    for name in FACTIONS {
        let id = faction_id(name);
        let mut tiers: Vec<u8> = c.units_of(&id).map(|u| u.tier).collect();
        tiers.sort_unstable();
        assert_eq!(tiers, vec![1, 2, 3, 4, 5, 6, 7], "{name} tiers");
    }
}

#[test]
fn every_faction_has_one_dwelling_per_tier_1_to_7() {
    let c = content();
    for name in FACTIONS {
        let id = faction_id(name);
        let mut tiers: Vec<u8> = c
            .buildings
            .iter()
            .filter(|b| b.faction.as_ref() == Some(&id))
            .filter_map(|b| match b.effect {
                BuildingEffect::Dwelling { tier } => Some(tier),
                _ => None,
            })
            .collect();
        tiers.sort_unstable();
        assert_eq!(tiers, vec![1, 2, 3, 4, 5, 6, 7], "{name} dwellings");
    }
}

#[test]
fn faction_unit_lists_match_unit_ownership() {
    let c = content();
    for f in &c.factions {
        let owned: HashSet<&UnitId> = c.units_of(&f.id).map(|u| &u.id).collect();
        let listed: HashSet<&UnitId> = f.units.iter().collect();
        assert_eq!(owned, listed, "faction {}", f.id);
    }
}

#[test]
fn every_faction_has_a_ranged_and_a_flying_unit() {
    let c = content();
    for name in FACTIONS {
        let id = faction_id(name);
        assert!(c.units_of(&id).any(|u| u.has(Ability::Ranged)), "{name} needs a Ranged unit");
        assert!(c.units_of(&id).any(|u| u.has(Ability::Flying)), "{name} needs a Flying unit");
    }
}

#[test]
fn ranged_units_have_shots_and_only_they_do() {
    for u in &content().units {
        assert_eq!(u.has(Ability::Ranged), u.shots > 0, "unit {}", u.id);
    }
}

#[test]
fn tier_balance_bounds_and_rising_costs() {
    let c = content();
    for name in FACTIONS {
        let id = faction_id(name);
        let mut units: Vec<_> = c.units_of(&id).collect();
        units.sort_by_key(|u| u.tier);
        let t1 = units[0];
        let t7 = units[6];
        assert!((5..=8).contains(&t1.hit_points), "{} tier 1 hp {}", t1.id, t1.hit_points);
        assert!((150..=250).contains(&t7.hit_points), "{} tier 7 hp {}", t7.id, t7.hit_points);
        for pair in units.windows(2) {
            assert!(
                pair[1].cost.gold > pair[0].cost.gold,
                "{} should cost more gold than {}",
                pair[1].id,
                pair[0].id
            );
            assert!(pair[1].hit_points > pair[0].hit_points, "{} hp should rise", pair[1].id);
        }
    }
}

#[test]
fn tier_7_units_need_their_faction_rare_resource() {
    let c = content();
    for f in &c.factions {
        let top = c.units_of(&f.id).find(|u| u.tier == 7).expect("tier 7 exists");
        assert!(
            top.cost.get(f.rare_resource) > 0,
            "{} tier 7 must cost {:?}",
            top.id,
            f.rare_resource
        );
        assert!(matches!(
            f.rare_resource,
            ResourceKind::Aether | ResourceKind::Glimmer | ResourceKind::Brimsalt
        ));
    }
}

#[test]
fn both_hero_classes_and_two_to_three_heroes_per_faction() {
    let c = content();
    let classes: HashSet<HeroClass> = c.heroes.iter().map(|h| h.class).collect();
    assert!(classes.contains(&HeroClass::Warden));
    assert!(classes.contains(&HeroClass::Mystic));
    for name in FACTIONS {
        let id = faction_id(name);
        let n = c.heroes.iter().filter(|h| h.faction == id).count();
        assert!((2..=3).contains(&n), "{name} has {n} heroes");
    }
}

#[test]
fn spells_cover_levels_one_to_four_three_battle_spells_each() {
    let c = content();
    for level in 1..=4u8 {
        let n = c.spells.iter().filter(|s| s.level == level && !s.on_map()).count();
        assert_eq!(n, 3, "level {level} battle spell count");
    }
    // Map spells across the circles, each with a map effect and a map target.
    let map: Vec<_> = c.spells.iter().filter(|s| s.on_map()).collect();
    assert_eq!(map.len(), 5);
    assert!(map.iter().all(|s| s.map_effect().is_some()));
    assert!(c.spells.iter().filter(|s| !s.on_map()).all(|s| s.map_effect().is_none()));
    let mut levels: Vec<u8> = map.iter().map(|s| s.level).collect();
    levels.dedup();
    assert_eq!(levels, [1, 2, 3, 4]);
    assert!(c.spells.iter().any(|s| matches!(s.effect, SpellEffect::Stun)));
}

#[test]
fn every_faction_has_a_three_level_fortification_chain() {
    let c = content();
    for name in FACTIONS {
        let id = faction_id(name);
        let mut levels: Vec<u8> = c
            .buildings
            .iter()
            .filter(|b| b.faction.as_ref() == Some(&id))
            .filter_map(|b| match b.effect {
                BuildingEffect::Fortification { level } => Some(level),
                _ => None,
            })
            .collect();
        levels.sort_unstable();
        assert_eq!(levels, vec![1, 2, 3], "{name}");
    }
}

#[test]
fn common_buildings_include_hall_line_guilds_fort_market_tavern() {
    let c = content();
    let common = |id: &str| c.building(&BuildingId::new(id)).unwrap_or_else(|| panic!("missing {id}"));
    let incomes: Vec<i64> = ["common.lesser_hall", "common.hall_of_tithes", "common.grand_exchequer"]
        .iter()
        .map(|id| match common(id).effect {
            BuildingEffect::Income(r) => r.gold,
            other => panic!("{id} should give income, got {other:?}"),
        })
        .collect();
    assert!(incomes.windows(2).all(|w| w[0] < w[1]), "income must rise: {incomes:?}");
    assert!(matches!(common("common.fort").effect, BuildingEffect::Fort { .. }));
    assert!(matches!(common("common.market").effect, BuildingEffect::Market));
    assert!(matches!(common("common.tavern").effect, BuildingEffect::Tavern));
    assert!(matches!(common("common.forge_yard").effect, BuildingEffect::ForgeYard));
    assert!(matches!(common("common.shipyard").effect, BuildingEffect::Shipyard));
    for level in 1..=4u8 {
        let id = format!("common.spell_guild_{level}");
        assert!(matches!(common(&id).effect, BuildingEffect::SpellGuild { level: l } if l == level));
    }
}

#[test]
fn lookups_find_items_by_id() {
    let c = content();
    assert_eq!(c.unit(&UnitId::new("thornfolk.worldroot_guardian")).map(|u| u.tier), Some(7));
    assert!(c.unit(&UnitId::new("nope")).is_none());
    assert!(c.spell(&realm_core::SpellId::new("ember_spark")).is_some());
    assert!(c.hero(&realm_core::HeroDefId::new("kestra_vael")).is_some());
    assert!(c.building(&BuildingId::new("common.tavern")).is_some());
    assert!(c.faction(&faction_id("tidewardens")).is_some());
}

fn sources() -> (String, String, String, String, String) {
    (
        include_str!("../data/factions.ron").to_string(),
        include_str!("../data/units.ron").to_string(),
        include_str!("../data/buildings.ron").to_string(),
        include_str!("../data/spells.ron").to_string(),
        include_str!("../data/heroes.ron").to_string(),
    )
}

fn load(parts: &(String, String, String, String, String)) -> Result<Content, ContentError> {
    Content::from_sources(&RonSources {
        factions: &parts.0,
        units: &parts.1,
        buildings: &parts.2,
        spells: &parts.3,
        heroes: &parts.4,
        artifacts: include_str!("../data/artifacts.ron"),
        upgrades: include_str!("../data/upgrades.ron"),
        weeks: include_str!("../data/weeks.ron"),
        sets: include_str!("../data/sets.ron"),
    })
}

#[test]
fn broken_text_is_reported_not_panicked() {
    let mut parts = sources();
    parts.3 = "[ (id: ".to_string();
    match load(&parts) {
        Err(ContentError::Parse { file, .. }) => assert_eq!(file, "spells.ron"),
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn missing_building_requirement_is_reported() {
    let mut parts = sources();
    let before = parts.2.clone();
    parts.2 = parts.2.replace("\"common.lesser_hall\"]", "\"common.no_such_hall\"]");
    assert_ne!(parts.2, before, "test edit must apply");
    match load(&parts) {
        Err(ContentError::UnknownReference { kind, id, .. }) => {
            assert_eq!(kind, "building");
            assert_eq!(id, "common.no_such_hall");
        }
        other => panic!("expected unknown reference, got {other:?}"),
    }
}

#[test]
fn missing_hero_spell_is_reported() {
    let mut parts = sources();
    parts.4 = parts.4.replace("\"ember_spark\"", "\"ember_spark_typo\"");
    assert!(matches!(
        load(&parts),
        Err(ContentError::UnknownReference { kind: "spell", .. })
    ));
}

#[test]
fn duplicate_unit_id_is_reported() {
    let mut c = content();
    let dup = c.units[0].clone();
    c.units.push(dup);
    assert!(matches!(c.validate(), Err(ContentError::DuplicateId { kind: "unit", .. })));
}

#[test]
fn missing_tier_is_reported() {
    let mut c = content();
    let id = UnitId::new("emberkin.kiln_colossus");
    c.factions[0].units.retain(|u| u != &id);
    c.units.retain(|u| u.id != id);
    assert!(c.validate().is_err());
}

#[test]
fn requirement_cycle_is_reported() {
    let mut c = content();
    let hall = BuildingId::new("common.lesser_hall");
    let exch = BuildingId::new("common.grand_exchequer");
    c.buildings.iter_mut().find(|b| b.id == hall).expect("hall").requires.push(exch);
    assert!(matches!(c.validate(), Err(ContentError::Invalid(_))));
}

#[test]
fn artifacts_load_with_sane_bonuses() {
    let c = Content::load_embedded().unwrap();
    assert!(c.artifacts.len() >= 12);
    for rarity in 1..=3 {
        assert!(c.artifacts.iter().any(|a| a.rarity == rarity), "rarity {rarity} present");
    }
    assert!(c.artifacts.iter().all(|a| a.bonus != realm_core::Bonus::default()), "every artifact does something");
}

#[test]
fn treasures_cover_every_slot_and_rarity() {
    let c = content();
    assert!(c.artifacts.len() >= 32);
    for slot in realm_core::Slot::ALL {
        let n = c.artifacts.iter().filter(|a| a.slot == slot.kind()).count();
        assert!(n >= 3, "a choice for the {} slot", slot.name());
    }
}

#[test]
fn sets_are_wearable_whole_and_their_pieces_say_so() {
    let c = content();
    assert!((2..=3).contains(&c.sets.len()));
    for set in &c.sets {
        let mut gear = realm_core::Equipment::default();
        let pieces: Vec<_> = c.pieces_of(&set.id).collect();
        assert!(pieces.len() >= 2, "{}", set.name);
        for def in &pieces {
            let item = c.item(&def.id).expect("a piece");
            assert_eq!(item.slot, def.slot);
            assert!(gear.receive(item).expect("room").is_some(), "{} has its own slot", def.name);
        }
        assert_eq!(gear.complete_sets().len(), 1, "{}", set.name);
        let mut parts = realm_core::Bonus::default();
        pieces.iter().for_each(|d| parts += d.bonus);
        parts += set.bonus;
        assert_eq!(gear.bonus(), parts);
    }
}

#[test]
fn a_set_nobody_defines_or_nobody_can_wear_is_refused() {
    let mut c = content();
    c.artifacts[0].set = Some(realm_core::ArtifactSetId::new("nope"));
    assert!(matches!(c.validate(), Err(ContentError::UnknownReference { .. } | ContentError::Invalid(_))));
    let mut c = content();
    let id = c.sets[0].id.clone();
    let heads: Vec<_> = c.artifacts.iter().enumerate().filter(|(_, a)| a.slot == realm_core::SlotKind::Head).map(|(i, _)| i).collect();
    for i in heads {
        c.artifacts[i].set = Some(id.clone());
    }
    assert!(matches!(c.validate(), Err(ContentError::Invalid(_))), "two helms in one set");
}
