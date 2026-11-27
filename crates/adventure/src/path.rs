//! A* and reachability over the adventure map.

use crate::map::{diagonal, ROAD_COST};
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

/// Cheapest path for `hero`, ignoring how much movement is left. Objects, other heroes and
/// guard zones are only entered as the destination (a guard may also be approached through
/// its own zone). Fog of war is not considered.
pub fn path(world: &World, from: Tile, to: Tile, hero: HeroId) -> Option<Path> {
    if !world.map.contains(from) || !world.map.passable(to) {
        return None;
    }
    let rules = Rules::new(world, hero);
    astar(
        from,
        to,
        |at| rules.steps(at, from, Some(to)),
        |at| estimate(at, to),
    )
}

/// Every tile the hero can end on with today's movement, with its cheapest cost. Excludes
/// the tile the hero stands on.
pub fn reachable_today(world: &World, hero: HeroId) -> HashMap<Tile, i32> {
    let Some(mover) = world.hero(hero) else {
        return HashMap::new();
    };
    let (from, budget) = (mover.position, mover.movement);
    let rules = Rules::new(world, hero);
    let mut best = HashMap::from([(from, 0)]);
    let mut open = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((cost, at))) = open.pop() {
        if best.get(&at).is_some_and(|&b| cost > b) {
            continue;
        }
        for (next, step) in rules.steps(at, from, None) {
            let total = cost + step;
            if total <= budget && best.get(&next).is_none_or(|&b| total < b) {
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
    ) -> impl Iterator<Item = (Tile, i32)> + '_ {
        at.neighbors().into_iter().filter_map(move |next| {
            let cost = self.world.map.step_cost(at, next)?;
            self.allowed(at, next, from, to).then_some((next, cost))
        })
    }

    fn allowed(&self, at: Tile, next: Tile, from: Tile, to: Option<Tile>) -> bool {
        let world = self.world;
        let occupied = |t: Tile| {
            world.objects.contains_key(&t) || self.heroes.get(&t).is_some_and(|&h| h != self.mover)
        };
        let zone = |t: Tile| guard_covering(&world.map, &world.objects, t, None).is_some();
        // A walk ends on whatever it runs into; the one onward step is onto the guard
        // whose zone has just been entered.
        if at != from && (occupied(at) || zone(at)) {
            return matches!(world.objects.get(&next), Some(MapObject::Guard { .. }))
                && !occupied(at)
                && to.is_none_or(|to| to == next);
        }
        let Some(to) = to else { return true };
        if next == to {
            return true;
        }
        !occupied(next)
            && (!zone(next)
                || guard_covering(&world.map, &world.objects, next, Some(to)) == Some(to))
    }
}
