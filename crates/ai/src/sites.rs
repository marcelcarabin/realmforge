//! What the map's sites are worth to a hero, and recruiting at lairs and caves.

use crate::strength::{army_strength, outmatches, stack_strength};
use realm_adventure::MapObject;
use realm_core::{Hero, HeroId, ResourceKind, Resources, UnitId};
use realm_game::GameSession;

/// Flagging a lair, or looking out from a fresh observatory.
const CLAIM_VALUE: u64 = 1200;
const OBSERVATORY_VALUE: u64 = 1500;
/// Per point of rarity of a relic.
const RELIC_VALUE: u64 = 2500;
/// Per point of focus a wellspring would restore.
const FOCUS_VALUE: u64 = 60;
/// A hermit's lesson, a week's share of a mill, and a sip from a charm font.
const HERMIT_VALUE: u64 = 1800;
const WATERMILL_VALUE: u64 = 1500;
const WINDMILL_VALUE: u64 = 1200;
const FONT_VALUE: u64 = 500;
/// Clearing a cave: its flag, and creatures to hire every week after.
const CAVE_VALUE: u64 = 3000;
/// The advantage wanted over a cave's keepers, as over any guard, see `targets`.
const CAVE_PERCENT: u64 = 150;
/// The most that creatures waiting in a lair are worth: they are not a whole town's worth.
const MOST_FOR_A_LAIR: u64 = 12_000;
/// Gold kept back when buying at a lair, for the towns.
const LAIR_RESERVE: i64 = 1000;

/// What `object` is worth to `hero` in rough gold, for the sites this module knows; `main`
/// is the hero carrying the player's army.
pub(crate) fn value(session: &GameSession, hero: &Hero, main: bool, object: &MapObject) -> u64 {
    let me = hero.owner;
    match object {
        MapObject::Lair { unit, available, owner } => {
            let claim = if *owner == Some(me) { 0 } else { CLAIM_VALUE };
            claim + hires(session, hero, main, unit, *available)
        }
        MapObject::Cave { unit, guards: 0, available, owner } => {
            let claim = if *owner == Some(me) { 0 } else { CLAIM_VALUE };
            claim + hires(session, hero, main, unit, *available)
        }
        MapObject::Cave { unit, guards, .. } => {
            let wins = outmatches(
                army_strength(&session.content, &hero.army),
                stack_strength(&session.content, unit, *guards),
                CAVE_PERCENT,
            );
            if main && wins {
                CAVE_VALUE
            } else {
                0
            }
        }
        MapObject::Watermill { visited } if !visited.contains(&me) => WATERMILL_VALUE,
        MapObject::Windmill { visited, .. } if !visited.contains(&me) => WINDMILL_VALUE,
        MapObject::Hermit { taught } if !taught.contains(&hero.id) => HERMIT_VALUE,
        MapObject::CharmFont { drunk }
            if !drunk.contains(&hero.id) && session.world.fortune(hero.id) == 0 =>
        {
            FONT_VALUE
        }
        MapObject::Observatory { seen_by } if !seen_by.contains(&me) => OBSERVATORY_VALUE,
        MapObject::Wellspring { drawn } if !drawn.contains(&hero.id) && !hero.spells.is_empty() => {
            u64::try_from(hero.max_focus() - hero.focus).unwrap_or(0) * FOCUS_VALUE
        }
        MapObject::Relic { artifact } => {
            let rarity = session.content.artifact(artifact).map_or(1, |a| u64::from(a.rarity));
            // A hero with full packs only sells it.
            if !session.content.item(artifact).is_some_and(|item| hero.gear.can_receive(&item)) {
                rarity * 750
            } else {
                rarity * RELIC_VALUE
            }
        }
        _ => 0,
    }
}

/// What the creatures waiting at a lair or cave are worth to the main hero.
fn hires(session: &GameSession, hero: &Hero, main: bool, unit: &UnitId, available: u32) -> u64 {
    if !main {
        return 0;
    }
    let count = affordable(session, hero, unit, available);
    (stack_strength(&session.content, unit, count) * 3).min(MOST_FOR_A_LAIR)
}

/// How many of `available` creatures of `unit` the hero's owner can pay for, keeping a
/// reserve of gold, if the hero's army has room for them.
fn affordable(session: &GameSession, hero: &Hero, unit: &UnitId, available: u32) -> u32 {
    let mut room = hero.army.clone();
    if !room.add(unit, 1) {
        return 0;
    }
    let Some(cost) = session.content.unit(unit).map(|u| u.cost) else { return 0 };
    let mut held = session.world.player(hero.owner).map(|p| p.resources).unwrap_or_default();
    held.gold -= LAIR_RESERVE;
    let most = ResourceKind::ALL
        .into_iter()
        .filter(|&k| cost.get(k) > 0)
        .map(|k| held.get(k).max(0) / cost.get(k))
        .min()
        .unwrap_or(0);
    available.min(u32::try_from(most).unwrap_or(0))
}

/// Buys what the lair the hero stands in offers, keeping a reserve of gold.
pub(crate) fn recruit_at_lair(session: &mut GameSession, hero: HeroId) {
    let (Some(lair), Some(h)) = (session.lair_under(hero), session.world.hero(hero)) else { return };
    let count = affordable(session, h, &lair.unit, lair.available);
    if count > 0 && Resources::default() != lair.cost {
        let _ = session.recruit_from_lair(hero, count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::targets;
    use crate::testing::two_computers;
    use crate::threats::Threats;
    use realm_core::{PlayerId, Tile};

    /// Strips the map to its towns and puts `object` two steps from the first hero.
    fn near_hero(s: &mut GameSession, object: MapObject) -> (HeroId, Tile) {
        s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
        let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap();
        let (id, at) = (hero.id, hero.position);
        let spot = [(2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, -2)]
            .map(|(dx, dy)| Tile::new(at.x + dx, at.y + dy))
            .into_iter()
            .find(|&t| s.world.map.passable(t) && s.world.hero_at(t).is_none() && s.town_at(t).is_none())
            .unwrap();
        s.world.objects.insert(spot, object);
        (id, spot)
    }

    #[test]
    fn heads_for_a_relic_nearby() {
        let mut s = two_computers();
        let artifact = s.content.artifacts[0].id.clone();
        let (hero, spot) = near_hero(&mut s, MapObject::Relic { artifact });
        // No troops waiting at home to compete with it.
        for t in &mut s.towns {
            t.available.clear();
        }
        assert_eq!(targets::choose(&s, hero, &Threats::none()), Some(spot));
    }

    #[test]
    fn values_sites_only_while_they_still_help() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].clone();
        let me = hero.owner;
        let seen = MapObject::Observatory { seen_by: vec![me] };
        assert_eq!(value(&s, &hero, true, &seen), 0);
        assert!(value(&s, &hero, true, &MapObject::Observatory { seen_by: Vec::new() }) > 0);
        let mut drained = hero.clone();
        drained.focus = 0;
        drained.attributes.lore = drained.attributes.lore.max(1);
        drained.spells = vec![realm_core::SpellId::new("x")];
        assert!(value(&s, &drained, true, &MapObject::Wellspring { drawn: Vec::new() }) > 0);
        assert_eq!(value(&s, &drained, true, &MapObject::Wellspring { drawn: vec![hero.id] }), 0);
        let unit = hero.army.stacks().next().unwrap().unit.clone();
        let full = MapObject::Lair { unit: unit.clone(), available: 10, owner: Some(me) };
        assert!(value(&s, &hero, true, &full) > 0, "creatures to buy");
        s.world.player_mut(me).unwrap().resources.gold = 0;
        assert_eq!(value(&s, &hero, true, &full), 0, "nothing to buy them with, already ours");
        assert!(value(&s, &hero, false, &MapObject::Lair { unit, available: 0, owner: None }) > 0, "worth flagging");
    }

    #[test]
    fn values_landmarks_only_while_they_still_help() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].clone();
        let (me, rival) = (hero.owner, PlayerId(1));
        let worth = |s: &GameSession, o: &MapObject| value(s, &hero, true, o);
        assert!(worth(&s, &MapObject::Watermill { visited: vec![rival] }) > 0);
        assert_eq!(worth(&s, &MapObject::Watermill { visited: vec![me] }), 0);
        assert!(worth(&s, &MapObject::Windmill { seed: 1, visited: Vec::new() }) > 0);
        assert_eq!(worth(&s, &MapObject::Windmill { seed: 1, visited: vec![me] }), 0);
        assert!(worth(&s, &MapObject::Hermit { taught: Vec::new() }) > 0);
        assert_eq!(worth(&s, &MapObject::Hermit { taught: vec![hero.id] }), 0);
        let font = MapObject::CharmFont { drunk: Vec::new() };
        assert!(worth(&s, &font) > 0);
        assert_eq!(worth(&s, &MapObject::CharmFont { drunk: vec![hero.id] }), 0);
        assert_eq!(worth(&s, &MapObject::Signpost { line: 0 }), 0);
        // Already lucky: another font adds nothing.
        let (id, at) = (hero.id, hero.position);
        let spot = at
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.passable(t) && s.world.hero_at(t).is_none() && s.town_at(t).is_none())
            .unwrap();
        s.world.objects.insert(spot, font.clone());
        s.world.hero_mut(id).unwrap().movement = 5000;
        s.move_hero(id, spot).unwrap();
        assert_eq!(worth(&s, &font), 0);
    }

    #[test]
    fn takes_on_only_the_caves_it_should_win() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].clone();
        let unit = s.content.units.iter().min_by_key(|u| u.tier).unwrap().id.clone();
        let cave = |guards, available, owner| MapObject::Cave { unit: unit.clone(), guards, available, owner };
        assert!(value(&s, &hero, true, &cave(2, 0, None)) > 0);
        assert_eq!(value(&s, &hero, true, &cave(5000, 0, None)), 0, "too strong");
        assert_eq!(value(&s, &hero, false, &cave(2, 0, None)), 0, "left to the army");
        assert!(value(&s, &hero, false, &cave(0, 0, Some(PlayerId(1)))) > 0, "worth taking the flag");
        assert!(value(&s, &hero, true, &cave(0, 6, Some(hero.owner))) > 0, "creatures to hire");
        s.world.player_mut(hero.owner).unwrap().resources.gold = 0;
        assert_eq!(value(&s, &hero, true, &cave(0, 6, Some(hero.owner))), 0);
    }

    #[test]
    fn heads_for_a_cave_and_hires_there_once_it_is_cleared() {
        let mut s = two_computers();
        let unit = s.content.units.iter().min_by_key(|u| u.tier).unwrap().id.clone();
        let (hero, spot) = near_hero(&mut s, MapObject::Cave { unit: unit.clone(), guards: 2, available: 0, owner: None });
        for t in &mut s.towns {
            t.available.clear();
        }
        assert_eq!(targets::choose(&s, hero, &Threats::none()), Some(spot));
        s.world.hero_mut(hero).unwrap().movement = 5000;
        s.move_hero(hero, spot).unwrap();
        s.auto_resolve().unwrap();
        s.move_hero(hero, spot).unwrap();
        assert_eq!(s.world.hero(hero).unwrap().position, spot);
        recruit_at_lair(&mut s, hero);
        assert_eq!(s.lair_under(hero).unwrap().available, 0);
    }

    #[test]
    fn recruits_what_a_lair_offers() {
        let mut s = two_computers();
        let unit = s.content.units.iter().min_by_key(|u| u.tier).unwrap().id.clone();
        let (hero, spot) = near_hero(&mut s, MapObject::Lair { unit: unit.clone(), available: 8, owner: None });
        s.world.hero_mut(hero).unwrap().position = spot;
        let count = |s: &GameSession| -> u32 {
            s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum()
        };
        let had = count(&s);
        recruit_at_lair(&mut s, hero);
        assert_eq!(count(&s), had + 8);
        assert_eq!(s.lair_under(hero).unwrap().available, 0);
    }
}
