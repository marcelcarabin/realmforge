//! Better creatures: putting up dwelling upgrades and upgrading the troops in town.

use realm_content::BuildingEffect;
use realm_core::{ResourceKind, TownId};
use realm_game::GameSession;

/// Gold a town keeps after paying for an upgrade building.
const BUILD_RESERVE: i64 = 3000;
/// Gold the treasury keeps after upgrading troops.
const TROOP_RESERVE: i64 = 1500;
/// Upgrades wait until the town has this many dwellings: more creatures come first.
const DWELLINGS_FIRST: usize = 4;

/// Builds the best dwelling upgrade the town can spare the resources for, if it has not
/// built today.
pub(crate) fn build_upgrade(session: &mut GameSession, town: TownId) {
    let Some(t) = session.town(town).filter(|t| !t.built_today) else { return };
    let content = &session.content;
    let built: Vec<_> = t.built.iter().filter_map(|b| content.building(b)).collect();
    let dwellings = built.iter().filter(|b| matches!(b.effect, BuildingEffect::Dwelling { .. })).count();
    if dwellings < DWELLINGS_FIRST {
        return;
    }
    let stock = session.current_player().resources;
    let spare = |cost: &realm_core::Resources| {
        stock.gold - cost.gold >= BUILD_RESERVE
            && ResourceKind::ALL.iter().all(|&k| stock.get(k) >= cost.get(k))
    };
    let choice = content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref() == Some(&t.faction) && !t.has_building(&b.id))
        .filter_map(|b| match b.effect {
            BuildingEffect::DwellingUpgrade { tier, .. } => Some((tier, b)),
            _ => None,
        })
        .filter(|(_, b)| b.requires.iter().all(|r| t.has_building(r)) && spare(&b.cost))
        .max_by_key(|(tier, _)| *tier)
        .map(|(_, b)| b.id.clone());
    if let Some(building) = choice {
        let _ = session.build(town, &building);
    }
}

/// Upgrades the stacks in town, the most valuable first, while the treasury can spare it.
pub(crate) fn upgrade_troops(session: &mut GameSession, town: TownId) {
    let mut todo = session.upgradable_stacks(town);
    todo.sort_by_key(|(_, _, cost)| std::cmp::Reverse(cost.gold));
    for (holder, slot, cost) in todo {
        let stock = session.current_player().resources;
        if stock.gold - cost.gold >= TROOP_RESERVE && stock.covers(&cost) {
            let _ = session.upgrade_stack(town, holder, slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::{BuildingId, Resources, Stack, UnitId};

    #[test]
    fn a_rich_town_builds_an_upgrade_and_upgrades_its_garrison() {
        let mut s = two_computers();
        let me = s.world.current_player;
        let town = s.towns.iter().find(|t| t.owner == Some(me)).unwrap().id;
        let faction = s.town(town).unwrap().faction.clone();
        for tier in 3..=4 {
            let id = BuildingId::new(format!("{faction}.dwelling_{tier}"));
            s.towns[town.0 as usize].built.push(id);
        }
        s.towns[town.0 as usize].built.push(BuildingId::new("common.tavern"));
        s.world.player_mut(me).unwrap().resources = Resources { gold: 50_000, timber: 50, stone: 50, aether: 20, glimmer: 20, brimsalt: 20 };
        build_upgrade(&mut s, town);
        let upgrade = BuildingId::new(format!("{faction}.upgrade_4"));
        assert!(s.town(town).unwrap().has_building(&upgrade), "the best tier first");

        let base = s.content.units_of(&faction).find(|u| u.tier == 4).unwrap().id.clone();
        s.towns[town.0 as usize].garrison.slots[0] = Some(Stack { unit: base.clone(), count: 5 });
        upgrade_troops(&mut s, town);
        let up: &UnitId = &s.content.upgrade_of(&base).unwrap().id;
        assert_eq!(s.town(town).unwrap().garrison.slots[0].as_ref().map(|st| &st.unit), Some(up));
    }

    #[test]
    fn upgrades_wait_for_dwellings_and_spare_gold() {
        let mut s = two_computers();
        let me = s.world.current_player;
        let town = s.towns.iter().find(|t| t.owner == Some(me)).unwrap().id;
        s.world.player_mut(me).unwrap().resources = Resources { gold: 50_000, timber: 50, stone: 50, ..Resources::default() };
        build_upgrade(&mut s, town);
        assert!(!s.town(town).unwrap().built_today, "only two dwellings yet");
        s.world.player_mut(me).unwrap().resources.gold = 1000;
        let before = s.town(town).unwrap().clone();
        upgrade_troops(&mut s, town);
        assert_eq!(s.town(town).unwrap(), &before);
    }
}
