//! Going to sea: a shipyard and a boat, once something worth having lies across the water.
//!
//! Sailing itself needs nothing special: route planning takes in every boat on the map, so
//! once one floats the heroes board it for whatever it brings within reach.

use crate::strength::army_strength;
use crate::targets::{beats_guards, main_hero};
use realm_adventure::{path, travel_costs, MapObject, World};
use realm_content::BuildingEffect;
use realm_core::{BuildingId, HeroId, PlayerId, Tile, TownId};
use realm_game::{GameSession, BOAT_COST};
use realm_town::Town;
use std::collections::HashMap;

/// Before this day a town has better things to build than a shipyard.
const FIRST_DAY: u32 = 10;
/// The farthest, as route planning prices it, that a prize is worth fitting out for: both
/// boarding and landing, and a couple of days' travel besides.
const SEA_REACH: i32 = 4000;

/// If a boat from the town's slip would bring a prize within the main hero's reach that
/// nothing else does, puts up the shipyard, or with one standing launches the boat.
pub(crate) fn go_to_sea(session: &mut GameSession, town: TownId) {
    if session.world.date.day < FIRST_DAY {
        return;
    }
    let player = session.world.current_player;
    let (Some(slip), Some(hero)) = (session.harbour_tile(town), main_hero(session, player)) else {
        return;
    };
    // What today's step would be: pricing it first spares the route finding.
    let shipyard = if session.has_shipyard(town) {
        None
    } else {
        let Some(shipyard) = session
            .town(town)
            .filter(|t| !t.built_today)
            .and_then(|t| affordable_shipyard(session, t))
        else {
            return;
        };
        Some(shipyard)
    };
    let boat_paid = session.current_player().resources.covers(&BOAT_COST);
    if (shipyard.is_none() && !boat_paid) || !opens_the_way(session, hero, slip) {
        return;
    }
    // Neither is refused: both were checked above.
    let _ = match shipyard {
        Some(shipyard) => session.build(town, &shipyard),
        None => session.build_boat(town).map(|_| ()),
    };
}

/// The shipyard, if the town can put it up now.
fn affordable_shipyard(session: &GameSession, town: &Town) -> Option<BuildingId> {
    let stock = session.current_player().resources;
    session
        .content
        .buildings
        .iter()
        .find(|b| {
            b.effect == BuildingEffect::Shipyard
                && !town.has_building(&b.id)
                && b.requires.iter().all(|r| town.has_building(r))
                && stock.covers(&b.cost)
        })
        .map(|b| b.id.clone())
}

/// Whether it is time to go to sea: nothing is left to take within [`SEA_REACH`] as things
/// stand, and a boat floating on `slip` would bring a prize that close that is out of reach
/// now.
fn opens_the_way(session: &GameSession, hero: HeroId, slip: Tile) -> bool {
    let now = travel_costs(&session.world, hero);
    // Rival towns do not count as something left to do: they take an army to storm.
    let ashore =
        |at: &Tile, o: &MapObject| !matches!(o, MapObject::Town(_)) && now.contains_key(at);
    if takes_any(session, &session.world, hero, &now, ashore) {
        return false;
    }
    let mut with_boat = session.world.clone();
    with_boat.objects.insert(slip, MapObject::Boat);
    let then = travel_costs(&with_boat, hero);
    let across = |at: &Tile, _: &MapObject| !now.contains_key(at);
    takes_any(session, &with_boat, hero, &then, across)
}

/// Whether, in `world`, the hero could take some prize `counts` accepts, soon enough and
/// past no guard it would lose to. `costs` are the hero's travel costs there.
fn takes_any(
    session: &GameSession,
    world: &World,
    hero: HeroId,
    costs: &HashMap<Tile, i32>,
    counts: impl Fn(&Tile, &MapObject) -> bool,
) -> bool {
    let Some(mover) = world.hero(hero) else {
        return false;
    };
    let strength = army_strength(&session.content, &mover.army);
    let mut near: Vec<(i32, Tile)> = world
        .objects
        .iter()
        .filter(|(at, o)| wanted(session, mover.owner, o) && counts(at, o))
        .filter_map(|(&at, _)| Some((*costs.get(&at)?, at)))
        .filter(|&(cost, _)| cost <= SEA_REACH)
        .collect();
    // Nearest first, and always in the same order.
    near.sort_unstable();
    near.into_iter().any(|(_, at)| {
        path(world, mover.position, at, hero)
            .is_some_and(|walk| beats_guards(session, &walk, strength))
    })
}

/// Something worth sailing for.
fn wanted(session: &GameSession, me: PlayerId, object: &MapObject) -> bool {
    match object {
        MapObject::Mine { owner, .. } => *owner != Some(me),
        MapObject::Town(id) => session.town(*id).is_some_and(|t| t.owner != Some(me)),
        MapObject::Pile { .. } | MapObject::Chest { .. } | MapObject::Relic { .. } => true,
        _ => false,
    }
}
