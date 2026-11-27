//! Choosing where a hero should go next.

use crate::strength::{army_strength, outmatches, stack_strength};
use crate::towns;
use realm_adventure::{path, reachable_today, AdventureEvent, MapObject, Path, World};
use realm_core::{Hero, HeroId, ResourceKind, Tile, TownId};
use realm_game::GameSession;
use std::cmp::Reverse;
use std::collections::HashMap;

/// Added to path costs so that very close trifles do not drown out everything else.
const DISTANCE_BIAS: u64 = 200;
/// Enough movement to price any walk on the map.
const UNLIMITED: i32 = i32::MAX / 2;

/// The best tile for `hero`: the most value for the distance among those reachable today,
/// otherwise the nearest. Only walks whose fights the hero should win are considered.
pub(crate) fn choose(session: &GameSession, hero: HeroId) -> Option<Tile> {
    let world = &session.world;
    let mover = world.hero(hero)?;
    let own = army_strength(&session.content, &mover.army);
    let costs = walking_costs(world, hero);

    let mut wanted: Vec<(bool, u64, Tile)> = prizes(session, mover, own)
        .into_iter()
        .filter_map(|(at, value)| {
            let cost = u64::try_from(*costs.get(&at)?).ok()?;
            let today = costs[&at] <= mover.movement;
            // Smaller ranks first: best score today, or else shortest walk.
            let rank = if today {
                u64::MAX - value * 1000 / (cost + DISTANCE_BIAS)
            } else {
                cost
            };
            Some((today, rank, at))
        })
        .collect();
    wanted.sort_by_key(|&(today, rank, at)| (Reverse(today), rank, at));

    wanted.into_iter().map(|(_, _, at)| at).find(|&at| {
        path(world, mover.position, at, hero).is_some_and(|walk| safe(session, &walk, own))
    })
}

/// The cheapest cost to each tile the hero could ever end a walk on.
fn walking_costs(world: &World, hero: HeroId) -> HashMap<Tile, i32> {
    let mut unhurried = world.clone();
    if let Some(h) = unhurried.hero_mut(hero) {
        h.movement = UNLIMITED;
    }
    reachable_today(&unhurried, hero)
}

/// Everything worth walking to, with what it is worth in rough gold.
fn prizes(session: &GameSession, mover: &Hero, own: u64) -> Vec<(Tile, u64)> {
    let world = &session.world;
    let me = mover.owner;
    let mut found = Vec::new();
    for (&at, object) in &world.objects {
        let value = match object {
            MapObject::Mine { kind, owner } if *owner != Some(me) => mine_value(*kind),
            MapObject::Pile {
                kind: ResourceKind::Gold,
                amount,
            } => positive(*amount),
            MapObject::Pile { amount, .. } => positive(*amount) * 150,
            MapObject::Chest { gold } => positive(*gold),
            MapObject::Shrine { .. } if !shrine_visited(world, mover.id, at) => 1200,
            // Clearing a guard opens the way to what lies behind it.
            MapObject::Guard { .. } => 600,
            MapObject::Town(id) => town_value(session, mover, own, *id),
            _ => 0,
        };
        if value > 0 {
            found.push((at, value));
        }
    }
    // Walking onto a hero meets the hero, whatever else stands there: a friend blocks the
    // way, and an enemy must be fought first.
    found.retain(|&(at, _)| world.hero_at(at).is_none());
    for foe in world.heroes.iter().filter(|h| h.owner != me) {
        // A battle cannot be fought against a hero without creatures.
        let strength = army_strength(&session.content, &foe.army);
        if !foe.army.is_empty() && outmatches(own, strength) {
            found.push((foe.position, 4000));
        }
    }
    found
}

fn positive(amount: i64) -> u64 {
    u64::try_from(amount).unwrap_or(0)
}

fn mine_value(kind: ResourceKind) -> u64 {
    match kind {
        ResourceKind::Gold => 5000,
        ResourceKind::Timber | ResourceKind::Stone => 2500,
        ResourceKind::Aether | ResourceKind::Glimmer | ResourceKind::Brimsalt => 2000,
    }
}

/// An enemy or neutral town is worth taking if its garrison is weak enough; one of ours is
/// worth the creatures the hero could pick up there.
fn town_value(session: &GameSession, mover: &Hero, own: u64, id: TownId) -> u64 {
    let Some(town) = session.town(id) else {
        return 0;
    };
    if town.owner == Some(mover.owner) {
        return towns::recruits_worth(session, town, &mover.army);
    }
    let defenders = army_strength(&session.content, &town.garrison);
    let winnable = town.garrison.is_empty() || outmatches(own, defenders);
    match (winnable, town.owner) {
        (false, _) => 0,
        (true, Some(_)) => 9000,
        (true, None) => 7000,
    }
}

/// Whether the hero should win every fight a walk would start: guards on it or watching it.
/// Defenders at the destination itself are judged when the prize is listed.
fn safe(session: &GameSession, walk: &Path, own: u64) -> bool {
    walk.tiles
        .iter()
        .flat_map(|&t| t.neighbors().into_iter().chain([t]))
        .all(|t| match session.world.objects.get(&t) {
            Some(MapObject::Guard { unit, count }) => {
                outmatches(own, stack_strength(&session.content, unit, *count))
            }
            _ => true,
        })
}

/// The world does not say who has visited a shrine, so step onto it in a stripped copy.
fn shrine_visited(world: &World, hero: HeroId, shrine: Tile) -> bool {
    let mut copy = world.clone();
    copy.objects.retain(|&at, _| at == shrine);
    copy.heroes.retain(|h| h.id == hero);
    let Some(beside) = shrine
        .neighbors()
        .into_iter()
        .find(|&n| copy.map.passable(n))
    else {
        return false;
    };
    let Some(h) = copy.hero_mut(hero) else {
        return false;
    };
    h.position = beside;
    h.movement = UNLIMITED;
    let step = Path {
        tiles: vec![shrine],
        total_cost: 0,
    };
    copy.move_hero(hero, &step)
        .iter()
        .any(|e| matches!(e, AdventureEvent::ShrineAlreadyVisited { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_adventure::AttributeKind;

    #[test]
    fn a_visited_shrine_is_no_longer_a_prize() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].id;
        let start = s.world.heroes[0].position;
        s.world
            .objects
            .retain(|_, o| matches!(o, MapObject::Town(_)));
        let shrine = start
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
            .expect("open tile");
        s.world.objects.insert(
            shrine,
            MapObject::Shrine {
                attribute: AttributeKind::Might,
                amount: 1,
            },
        );
        assert!(!shrine_visited(&s.world, hero, shrine));
        let before = s.world.clone();
        shrine_visited(&s.world, hero, shrine);
        assert_eq!(s.world, before, "asking does not visit");

        s.move_hero(hero, shrine).expect("walks");
        assert!(shrine_visited(&s.world, hero, shrine));
    }
}
