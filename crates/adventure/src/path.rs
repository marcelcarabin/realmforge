//! A* and reachability over the adventure map.

use crate::map::{diagonal, Map, Terrain, TravelStep, ROAD_COST};
use crate::object::{guard_covering, MapObject};
use crate::world::World;
use realm_core::{HeroId, Tile};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// A walk across the map. `tiles` lists each step in order and excludes the starting tile.
/// Where the way takes a Deepway, the mouth stepped onto is followed by its far mouth, on
/// the other layer: the two are not neighbours, and the jump between them costs nothing.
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
    // Taking either mouth of a Deepway brings the hero out at the other, so a walk to one
    // ends with whichever of the two is entered first.
    let other = deepway(world, to);
    let goals = std::iter::once(to).chain(other);
    let estimate = Estimate::new(world, goals.clone());
    let mut found = astar_until(
        from,
        // Standing on the far mouth is not yet having walked to the near one.
        |at| at == to || (at != from && Some(at) == other),
        |at| {
            rules
                .steps(at, from, Some(to))
                .map(|step| (step.lands, step.travel.cost))
        },
        |at| estimate.from(at),
    )?;
    name_mouths(world, from, &mut found.tiles);
    Some(found)
}

/// The far mouth of the Deepway whose mouth is on `at`.
fn deepway(world: &World, at: Tile) -> Option<Tile> {
    match world.objects.get(&at) {
        Some(MapObject::Deepway { to }) => Some(*to),
        _ => None,
    }
}

/// The search runs over where a hero stands, which after a Deepway is its far mouth. Puts
/// the mouth that was stepped onto back in front of each such jump.
fn name_mouths(world: &World, from: Tile, tiles: &mut Vec<Tile>) {
    let mut named = Vec::with_capacity(tiles.len());
    let mut at = from;
    for &next in tiles.iter() {
        if world.map.layer_of(at) != world.map.layer_of(next) {
            if let Some(mouth) = deepway(world, next) {
                named.push(mouth);
            }
        }
        named.push(next);
        at = next;
    }
    *tiles = named;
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
    // Mouths of Deepways, which are passed through rather than stood on.
    let mut mouths: HashMap<Tile, i32> = HashMap::new();
    let mut open = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((cost, at))) = open.pop() {
        if best.get(&at).is_some_and(|&b| cost > b) {
            continue;
        }
        for step in rules.steps(at, from, None) {
            let Some(total) = total(cost, step.travel) else {
                continue;
            };
            if step.lands != step.enters {
                let cheapest = mouths.entry(step.enters).or_insert(total);
                *cheapest = total.min(*cheapest);
            }
            let next = step.lands;
            if best.get(&next).is_none_or(|&b| total < b) {
                best.insert(next, total);
                open.push(Reverse((total, next)));
            }
        }
    }
    // Aiming at either mouth takes the nearer way through.
    for (&mouth, &cost) in &mouths {
        for end in std::iter::once(mouth).chain(deepway(world, mouth)) {
            let cheapest = best.entry(end).or_insert(cost);
            *cheapest = cost.min(*cheapest);
        }
    }
    best.remove(&from);
    best
}

/// A lower bound on the cost left to the nearest goal, for the search.
struct Estimate<'a> {
    map: &'a Map,
    goals: Vec<Tile>,
    /// Each Deepway mouth, with where it leads and the least it can cost from there on.
    mouths: Vec<(Tile, Tile, i32)>,
}

impl<'a> Estimate<'a> {
    fn new(world: &'a World, goals: impl Iterator<Item = Tile>) -> Self {
        let mut found = Self {
            map: &world.map,
            goals: goals.collect(),
            mouths: Vec::new(),
        };
        if world.map.layers() == 1 {
            return found;
        }
        let mut mouths: Vec<(Tile, Tile, i32)> = world
            .objects
            .iter()
            .filter_map(|(&at, o)| match o {
                MapObject::Deepway { to } => Some((at, *to, found.direct(*to))),
                _ => None,
            })
            .collect();
        mouths.sort_unstable();
        // Relaxed until no way through further mouths is cheaper: there are only a few.
        for _ in 0..mouths.len() {
            for i in 0..mouths.len() {
                let exit = mouths[i].1;
                let onward = mouths
                    .iter()
                    .filter(|m| world.map.layer_of(m.0) == world.map.layer_of(exit))
                    .map(|m| octile(exit, m.0).saturating_add(m.2))
                    .min();
                if let Some(onward) = onward {
                    mouths[i].2 = mouths[i].2.min(onward);
                }
            }
        }
        found.mouths = mouths;
        found
    }

    /// The bound for going to a goal on the same layer without any Deepway.
    fn direct(&self, from: Tile) -> i32 {
        self.goals
            .iter()
            .filter(|&&g| self.map.layer_of(g) == self.map.layer_of(from))
            .map(|&g| octile(from, g))
            .min()
            .unwrap_or(i32::MAX / 4)
    }

    fn from(&self, at: Tile) -> i32 {
        // Standing where the walk ends.
        if self.goals.contains(&at) {
            return 0;
        }
        self.mouths
            .iter()
            .filter(|m| self.map.layer_of(m.0) == self.map.layer_of(at))
            .map(|m| octile(at, m.0).saturating_add(m.2))
            .fold(self.direct(at), i32::min)
    }
}

/// Octile distance at road prices: never more than the true cost.
fn octile(a: Tile, b: Tile) -> i32 {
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
    astar_until(from, |at| at == to, steps, estimate)
}

/// [`astar`] to the cheapest tile that `arrived` accepts.
fn astar_until<I: IntoIterator<Item = (Tile, i32)>>(
    from: Tile,
    arrived: impl Fn(Tile) -> bool,
    steps: impl Fn(Tile) -> I,
    estimate: impl Fn(Tile) -> i32,
) -> Option<Path> {
    let mut best: HashMap<Tile, (i32, Tile)> = HashMap::from([(from, (0, from))]);
    let mut open = BinaryHeap::from([Reverse((estimate(from), 0, from))]);
    while let Some(Reverse((_, cost, at))) = open.pop() {
        if arrived(at) {
            let mut tiles = Vec::new();
            let mut back = at;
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

/// A planned step: the tile walked onto and where that leaves the hero, which differ only
/// at a Deepway.
struct Step {
    enters: Tile,
    lands: Tile,
    travel: TravelStep,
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
    fn steps(&self, at: Tile, from: Tile, to: Option<Tile>) -> impl Iterator<Item = Step> + '_ {
        at.neighbors().into_iter().filter_map(move |next| {
            let travel = self.world.map.travel_step(at, next)?;
            if !self.allowed(at, next, from, to) {
                return None;
            }
            let lands = match deepway(self.world, next) {
                Some(exit) => {
                    self.may_pass(next, exit, to)?;
                    exit
                }
                None => next,
            };
            Some(Step {
                enters: next,
                lands,
                travel,
            })
        })
    }

    /// Whether the way through the mouth on `next`, coming out on `exit`, may be planned. A
    /// walk ending there may meet whoever or whatever waits; one going further may not.
    fn may_pass(&self, next: Tile, exit: Tile, to: Option<Tile>) -> Option<()> {
        if !self.world.map.passable(exit) {
            return None;
        }
        if to.is_none_or(|to| to == next || to == exit) {
            // Only a friend at the far mouth bars it.
            let friend = self.heroes.get(&exit).is_some_and(|&h| {
                h != self.mover
                    && self.world.hero(h).map(|h| h.owner)
                        == self.world.hero(self.mover).map(|h| h.owner)
            });
            return (!friend).then_some(());
        }
        let held = self.heroes.get(&exit).is_some_and(|&h| h != self.mover);
        let watched = guard_covering(&self.world.map, &self.world.objects, exit, None);
        (!held && watched.is_none()).then_some(())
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
        // A boat just boarded is no obstacle to sailing on, nor the mouth of a Deepway
        // just come out of.
        let occupied_here = |t: Tile| {
            hero_on(t)
                || world
                    .objects
                    .get(&t)
                    .is_some_and(|o| !matches!(o, MapObject::Boat | MapObject::Deepway { .. }))
        };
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
        // So is a Deepway passed through, if its own tile is open; see `may_pass` for the
        // far side.
        if deepway(world, next).is_some() {
            return !hero_on(next)
                && guard_covering(&world.map, &world.objects, next, None).is_none();
        }
        !occupied(next)
            && (!zone(next)
                || guard_covering(&world.map, &world.objects, next, Some(to)) == Some(to))
    }
}
