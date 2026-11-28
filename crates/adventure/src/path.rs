//! A* and reachability over the adventure map.

use crate::map::{diagonal, Terrain, TravelStep, ROAD_COST};
use crate::object::{guard_covering, MapObject};
use crate::world::World;
use realm_core::{HeroId, Tile};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// A walk across the map. `tiles` lists each step in order and excludes the starting tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Path {
    pub tiles: Vec<Tile>,
    pub total_cost: i32,
}

/// Cheapest path for `hero`, over land and water, ignoring how much movement is left.
/// Water is entered only by boarding a boat, and is crossed until the hero goes ashore;
/// boarding and landing are each priced at [`crate::BOARD_PLAN_COST`]. Objects, other
/// heroes and guard zones are only entered as the destination (a guard may also be
/// approached through its own zone). Fog of war is not considered.
pub fn path(world: &World, from: Tile, to: Tile, hero: HeroId) -> Option<Path> {
    let ground = world.map.terrain(to)?;
    if !world.map.contains(from) || !(world.map.passable(to) || ground == Terrain::Water) {
        return None;
    }
    let rules = Rules::new(world, hero);
    astar(
        from,
        to,
        |at| {
            rules
                .steps(at, from, Some(to))
                .map(|(next, step)| (next, step.cost))
        },
        |at| estimate(at, to),
    )
}

/// Every tile the hero can end on with today's movement, with the movement it takes: all of
/// it where the way ends in boarding or landing. Excludes the tile the hero stands on.
pub fn reachable_today(world: &World, hero: HeroId) -> HashMap<Tile, i32> {
    let budget = world.hero(hero).map_or(0, |h| h.movement);
    flood(world, hero, |cost, step| {
        let fits = cost + step.needed() <= budget;
        fits.then_some(if step.ends_day {
            budget
        } else {
            cost + step.cost
        })
    })
}

/// The cost of the cheapest path to every tile the hero could ever walk or sail to, as
/// [`path`] prices it. Excludes the tile the hero stands on.
pub fn travel_costs(world: &World, hero: HeroId) -> HashMap<Tile, i32> {
    flood(world, hero, |cost, step| cost.checked_add(step.cost))
}

/// Dijkstra outwards from the hero. `total` gives the cost of arriving by `step` from a
/// tile that cost `cost`, or `None` if the step cannot be taken.
fn flood(
    world: &World,
    hero: HeroId,
    total: impl Fn(i32, TravelStep) -> Option<i32>,
) -> HashMap<Tile, i32> {
    let Some(from) = world.hero(hero).map(|h| h.position) else {
        return HashMap::new();
    };
    let rules = Rules::new(world, hero);
    let mut best = HashMap::from([(from, 0)]);
    let mut open = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((cost, at))) = open.pop() {
        if best.get(&at).is_some_and(|&b| cost > b) {
            continue;
        }
        for (next, step) in rules.steps(at, from, None) {
            let Some(total) = total(cost, step) else {
                continue;
            };
            if best.get(&next).is_none_or(|&b| total < b) {
                best.insert(next, total);
                open.push(Reverse((total, next)));
            }
        }
    }
    best.remove(&from);
    best
}

/// Octile distance at road prices: never more than the true cost.
fn estimate(a: Tile, b: Tile) -> i32 {
    let (dx, dy) = (a.x.abs_diff(b.x) as i32, a.y.abs_diff(b.y) as i32);
    dx.min(dy) * diagonal(ROAD_COST) + (dx - dy).abs() * ROAD_COST
}

/// A* from `from` to `to` over the edges `steps` yields. `estimate` must be consistent.
pub(crate) fn astar<I: IntoIterator<Item = (Tile, i32)>>(
    from: Tile,
    to: Tile,
    steps: impl Fn(Tile) -> I,
    estimate: impl Fn(Tile) -> i32,
) -> Option<Path> {
    let mut best: HashMap<Tile, (i32, Tile)> = HashMap::from([(from, (0, from))]);
    let mut open = BinaryHeap::from([Reverse((estimate(from), 0, from))]);
    while let Some(Reverse((_, cost, at))) = open.pop() {
        if at == to {
            let mut tiles = Vec::new();
            let mut back = to;
            while back != from {
                tiles.push(back);
                back = best.get(&back)?.1;
            }
            tiles.reverse();
            return Some(Path {
                tiles,
                total_cost: cost,
            });
        }
        if best.get(&at).is_some_and(|&(b, _)| cost > b) {
            continue;
        }
        for (next, step) in steps(at) {
            let total = cost + step;
            if best.get(&next).is_none_or(|&(b, _)| total < b) {
                best.insert(next, (total, at));
                open.push(Reverse((total + estimate(next), total, next)));
            }
        }
    }
    None
}

/// Which steps a given hero may plan.
struct Rules<'a> {
    world: &'a World,
    heroes: HashMap<Tile, HeroId>,
    mover: HeroId,
}

impl<'a> Rules<'a> {
    fn new(world: &'a World, mover: HeroId) -> Self {
        let heroes = world.heroes.iter().map(|h| (h.position, h.id)).collect();
        Self {
            world,
            heroes,
            mover,
        }
    }

    /// Steps out of `at`. `to` is the destination, or `None` when exploring every endpoint.
    fn steps(
        &self,
        at: Tile,
        from: Tile,
        to: Option<Tile>,
    ) -> impl Iterator<Item = (Tile, TravelStep)> + '_ {
        at.neighbors().into_iter().filter_map(move |next| {
            let step = self.world.map.travel_step(at, next)?;
            self.allowed(at, next, from, to).then_some((next, step))
        })
    }

    fn allowed(&self, at: Tile, next: Tile, from: Tile, to: Option<Tile>) -> bool {
        let world = self.world;
        let hero_on = |t: Tile| self.heroes.get(&t).is_some_and(|&h| h != self.mover);
        let occupied = |t: Tile| world.objects.contains_key(&t) || hero_on(t);
        let zone = |t: Tile| guard_covering(&world.map, &world.objects, t, None).is_some();
        let at_sea = world.map.is_water(at);
        if world.map.is_water(next) {
            let boat = world.objects.get(&next) == Some(&MapObject::Boat);
            // From the shore, only onto an empty boat, which is then sailed on from; from a
            // boat, only onto water without one.
            if boat == at_sea || (!at_sea && hero_on(next)) {
                return false;
            }
        }
        // A boat just boarded is no obstacle to sailing on.
        let occupied_here =
            |t: Tile| hero_on(t) || world.objects.get(&t).is_some_and(|o| *o != MapObject::Boat);
        // A walk ends on whatever it runs into; the one onward step is onto the guard
        // whose zone has just been entered.
        if at != from && (occupied_here(at) || zone(at)) {
            return matches!(world.objects.get(&next), Some(MapObject::Guard { .. }))
                && !occupied_here(at)
                && to.is_none_or(|to| to == next);
        }
        let Some(to) = to else { return true };
        if next == to {
            return true;
        }
        // A boat on the way is boarded and sailed on.
        if !at_sea && world.map.is_water(next) {
            return true;
        }
        !occupied(next)
            && (!zone(next)
                || guard_covering(&world.map, &world.objects, next, Some(to)) == Some(to))
    }
}
