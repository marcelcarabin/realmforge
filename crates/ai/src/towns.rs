//! Running towns: building, hiring and recruiting.

use realm_content::{BuildingDef, BuildingEffect};
use realm_core::{Army, BuildingId, ResourceKind, Resources, TownId, UnitId};
use realm_game::GameSession;
use realm_town::Town;

/// Gold that recruiting never touches.
const GOLD_RESERVE: i64 = 1000;
/// A further hero is hired only with more gold than this.
const HIRE_ABOVE_GOLD: i64 = 6000;
const MAX_HEROES: usize = 3;

/// Runs every town the current player owns.
pub(crate) fn manage_all(session: &mut GameSession) {
    let player = session.world.current_player;
    let owned: Vec<TownId> = session
        .towns
        .iter()
        .filter(|t| t.owner == Some(player))
        .map(|t| t.id)
        .collect();
    for town in owned {
        manage(session, town);
    }
}

/// Builds (once a day), hires, then recruits. Repeating it spends nothing twice.
pub(crate) fn manage(session: &mut GameSession, town: TownId) {
    build(session, town);
    hire(session, town);
    recruit(session, town);
    collect_garrison(session, town);
}

/// A hero standing in the town takes the garrison with it.
fn collect_garrison(session: &mut GameSession, town: TownId) {
    let Some(position) = session.town(town).map(|t| t.position) else { return };
    let player = session.world.current_player;
    let visitor = session.world.heroes.iter().find(|h| h.position == position && h.owner == player).map(|h| h.id);
    if let Some(hero) = visitor {
        let _ = session.take_garrison(hero);
    }
}

/// Lower sorts first: dwellings up the tiers, income, fort, tavern, guilds, then the rest.
fn priority(building: &BuildingDef) -> (u8, i64) {
    match building.effect {
        BuildingEffect::Dwelling { tier } => (0, i64::from(tier)),
        BuildingEffect::Income(income) => (1, income.gold),
        BuildingEffect::Fort { .. } => (2, 0),
        BuildingEffect::Tavern => (3, 0),
        BuildingEffect::SpellGuild { level } => (4, i64::from(level)),
        BuildingEffect::DwellingUpgrade { tier, .. } => (5, i64::from(tier)),
        BuildingEffect::Market => (6, 0),
    }
}

/// Puts up the first building by [`priority`] that the town accepts.
fn build(session: &mut GameSession, town: TownId) {
    let Some(t) = session.town(town).filter(|t| !t.built_today) else {
        return;
    };
    let mut options: Vec<((u8, i64), BuildingId)> = session
        .content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref().is_none_or(|f| f == &t.faction) && !t.has_building(&b.id))
        .map(|b| (priority(b), b.id.clone()))
        .collect();
    options.sort();
    // A refused build changes nothing, so trying in order is enough.
    let _ = options.iter().any(|(_, b)| session.build(town, b).is_ok());
}

fn hire(session: &mut GameSession, town: TownId) {
    let player = session.current_player();
    let heroes = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player.id)
        .count();
    if player.resources.gold > HIRE_ABOVE_GOLD && heroes < MAX_HEROES {
        // Refused without a tavern or with someone standing at the gate.
        let _ = session.hire_hero(town);
    }
}

/// How many of `unit` the stockpile pays for while keeping the gold reserve, up to `limit`.
fn affordable(cost: &Resources, stock: &Resources, limit: u32) -> u32 {
    ResourceKind::ALL
        .iter()
        .filter(|&&k| cost.get(k) > 0)
        .map(|&k| {
            let keep = if k == ResourceKind::Gold {
                GOLD_RESERVE
            } else {
                0
            };
            let most = (stock.get(k) - keep).max(0) / cost.get(k);
            u32::try_from(most).unwrap_or(u32::MAX)
        })
        .fold(limit, u32::min)
}

/// The town's pool, best tier first.
fn pool_by_tier(session: &GameSession, town: &Town) -> Vec<(UnitId, u32)> {
    let mut pool = town.available.clone();
    pool.sort_by_key(|(unit, _)| {
        let tier = session.content.unit(unit).map_or(0, |u| u.tier);
        (std::cmp::Reverse(tier), unit.clone())
    });
    pool
}

fn recruit(session: &mut GameSession, town: TownId) {
    let Some(t) = session.town(town) else { return };
    for (unit, waiting) in pool_by_tier(session, t) {
        let Some(cost) = session.content.unit(&unit).map(|u| u.cost) else {
            continue;
        };
        let count = affordable(&cost, &session.current_player().resources, waiting);
        if count > 0 {
            // Only a full army refuses here; other units may still fit.
            let _ = session.recruit(town, &unit, count);
        }
    }
}

/// The gold value of the creatures `army` could pick up at `town` right now.
pub(crate) fn recruits_worth(session: &GameSession, town: &Town, army: &Army) -> u64 {
    let mut stock = session.current_player().resources;
    let mut army = army.clone();
    let mut worth = 0;
    for (unit, waiting) in pool_by_tier(session, town) {
        let Some(cost) = session.content.unit(&unit).map(|u| u.cost) else {
            continue;
        };
        let count = affordable(&cost, &stock, waiting);
        if count > 0 && army.add(&unit, count) {
            let paid = cost.scaled(i64::from(count));
            stock -= paid;
            worth += u64::try_from(paid.gold).unwrap_or(0);
        }
    }
    worth
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::PlayerId;

    #[test]
    fn affordable_keeps_the_gold_reserve() {
        let cost = Resources {
            gold: 100,
            stone: 2,
            ..Resources::default()
        };
        let stock = Resources {
            gold: 1550,
            stone: 100,
            ..Resources::default()
        };
        assert_eq!(affordable(&cost, &stock, 50), 5);
        assert_eq!(affordable(&cost, &stock, 3), 3);
        assert_eq!(affordable(&cost, &Resources::gold(5000), 50), 0, "no stone");
        assert_eq!(affordable(&cost, &Resources::gold(900), 50), 0);
    }

    #[test]
    fn hires_a_hero_when_rich_and_the_gate_is_free() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        s.world.players[0].resources.gold = 100_000;
        s.build(town, &BuildingId::new("common.tavern"))
            .expect("tavern");
        let mine = |s: &GameSession| {
            s.world
                .heroes
                .iter()
                .filter(|h| h.owner == PlayerId(0))
                .count()
        };
        // The starter stands beside the town, so the gate is free for one hire.
        manage(&mut s, town);
        assert_eq!(mine(&s), 2);
        // The new hero now blocks the gate.
        manage(&mut s, town);
        assert_eq!(mine(&s), 2);
    }
}
