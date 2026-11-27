//! Putting objects on the landscape and checking the result is playable.

use super::terrain::{
    all_tiles, chebyshev, land_route, landscape, lay_roads, random_tile, square, town_sites,
};
use super::{GeneratedMap, MapParams};
use crate::map::Map;
use crate::object::{guard_covering, AttributeKind, MapObject};
use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use realm_core::{ResourceKind, Tile, TownId, UnitId};
use std::collections::{HashMap, HashSet, VecDeque};

/// Distance from a town within which its two starting mines sit.
const NEAR_MINE: std::ops::RangeInclusive<i32> = 4..=NEAR_MINE_LIMIT;
const NEAR_MINE_LIMIT: i32 = 7;
/// Rare mines and portals are at least this far from every town.
const FAR_FROM_TOWNS: i32 = 10;
/// On crowded maps rare mines may come this close, still beyond the starting mines.
const CROWDED_FAR_FROM_TOWNS: i32 = NEAR_MINE_LIMIT + 1;
/// Guards keep this far from towns, so their zones leave the starting mines free.
const GUARD_FROM_TOWNS: i32 = 9;

/// Random tries before `pick` scans the map.
const SAMPLES: u32 = 300;

/// One try at a map; `None` if some requirement could not be met.
pub(super) fn attempt(
    params: MapParams,
    pool: &[UnitId],
    rng: &mut ChaCha8Rng,
) -> Option<GeneratedMap> {
    let towns = town_sites(params.width, params.height, params.players, rng);
    let mut map = landscape(params.width, params.height, &towns, rng);
    let starts: Vec<Tile> = towns.iter().map(|t| Tile::new(t.x, t.y + 1)).collect();
    let routes = match towns.as_slice() {
        [only] => {
            let middle = Tile::new(params.width as i32 / 2, params.height as i32 / 2);
            lay_roads(&mut map, &[*only, middle])?
        }
        _ => lay_roads(&mut map, &towns)?,
    };

    let mut builder = Builder {
        map,
        objects: HashMap::new(),
        towns,
        starts,
        pool,
        rng,
    };
    for (i, town) in builder.towns.clone().into_iter().enumerate() {
        builder
            .objects
            .insert(town, MapObject::Town(TownId(i as u32)));
    }
    builder.near_mines()?;
    builder.far_mines(params.players)?;
    builder.chokepoint_guards(&routes)?;
    let area = (params.width * params.height) as usize;
    builder.treasures(area)?;
    builder.portals(area);
    builder.playable().then_some(GeneratedMap {
        map: builder.map,
        objects: builder.objects,
        start_tiles: builder.starts,
        town_tiles: builder.towns,
    })
}

struct Builder<'a> {
    map: Map,
    objects: HashMap<Tile, MapObject>,
    towns: Vec<Tile>,
    starts: Vec<Tile>,
    pool: &'a [UnitId],
    rng: &'a mut ChaCha8Rng,
}

impl Builder<'_> {
    fn town_distance(&self, at: Tile) -> i32 {
        self.towns
            .iter()
            .map(|&t| chebyshev(at, t))
            .min()
            .unwrap_or(i32::MAX)
    }

    /// Index of the town closest to `at`.
    fn sector(&self, at: Tile) -> Option<usize> {
        (0..self.towns.len()).min_by_key(|&i| chebyshev(at, self.towns[i]))
    }

    /// Open, road-free land with a clear ring of two tiles to any other object.
    fn is_free(&self, at: Tile) -> bool {
        self.map.passable(at)
            && !self.map.has_road(at)
            && self.starts.iter().all(|&s| chebyshev(at, s) > 1)
            && !self.crowded(at, None)
    }

    /// Whether any object other than `except` is within two tiles.
    fn crowded(&self, at: Tile, except: Option<Tile>) -> bool {
        square(at, 2).any(|t| Some(t) != except && self.objects.contains_key(&t))
    }

    /// A random free tile satisfying `want`.
    fn pick(&mut self, want: impl Fn(&Self, Tile) -> bool) -> Option<Tile> {
        // Sampling usually succeeds at once; scan the whole map only when matches are rare.
        for _ in 0..SAMPLES {
            let at = random_tile(&self.map, self.rng);
            if want(self, at) && self.is_free(at) {
                return Some(at);
            }
        }
        let candidates: Vec<Tile> = all_tiles(&self.map)
            .filter(|&at| want(self, at) && self.is_free(at))
            .collect();
        candidates.choose(self.rng).copied()
    }

    fn near_mines(&mut self) -> Option<()> {
        for town in self.towns.clone() {
            for kind in [ResourceKind::Timber, ResourceKind::Stone] {
                let at = self.pick(|b, at| {
                    NEAR_MINE.contains(&chebyshev(at, town))
                        && b.town_distance(at) >= *NEAR_MINE.start()
                })?;
                self.objects
                    .insert(at, MapObject::Mine { kind, owner: None });
            }
        }
        Some(())
    }

    /// Guarded rare and gold mines, dealt round the players' parts of the map.
    fn far_mines(&mut self, players: u8) -> Option<()> {
        use ResourceKind::*;
        let players = usize::from(players);
        let rare = [Aether, Glimmer, Brimsalt]
            .into_iter()
            .cycle()
            .take(players.max(3));
        let gold = std::iter::repeat_n(Gold, (players / 2).max(1));
        for (i, kind) in rare.chain(gold).enumerate() {
            let at = self.far_site(i % players)?;
            self.objects
                .insert(at, MapObject::Mine { kind, owner: None });
            if !self.guard_beside(at) {
                return None;
            }
        }
        Some(())
    }

    /// A site well away from every town, in `player`'s part of the map if there is room.
    fn far_site(&mut self, player: usize) -> Option<Tile> {
        (CROWDED_FAR_FROM_TOWNS..=FAR_FROM_TOWNS)
            .rev()
            .find_map(|min| {
                let far =
                    move |b: &Builder, at: Tile| b.town_distance(at) >= min && b.has_guard_spot(at);
                self.pick(|b, at| far(b, at) && b.sector(at) == Some(player))
                    .or_else(|| self.pick(far))
            })
    }

    /// A guard of a strength that grows with distance from the towns.
    fn new_guard(&mut self, at: Tile) -> MapObject {
        let remote = self.town_distance(at) >= 2 * FAR_FROM_TOWNS - 4;
        let half = self.pool.len().div_ceil(2);
        let tier = if remote {
            self.pool.len() - half..self.pool.len()
        } else {
            0..half
        };
        let unit = self.pool[self.rng.gen_range(tier)].clone();
        let count = if remote {
            self.rng.gen_range(14..=32)
        } else {
            self.rng.gen_range(7..=18)
        };
        MapObject::Guard { unit, count }
    }

    fn guard_fits(&self, at: Tile, treasure: Option<Tile>) -> bool {
        // A guard beside a crowded-in treasure may stand as close to town as the treasure.
        let keep_away = treasure.map_or(GUARD_FROM_TOWNS, |t| {
            self.town_distance(t).min(GUARD_FROM_TOWNS)
        });
        self.map.passable(at) && self.town_distance(at) >= keep_away && !self.crowded(at, treasure)
    }

    fn guard_spots(&self, treasure: Tile) -> Vec<Tile> {
        treasure
            .neighbors()
            .into_iter()
            .filter(|&n| !self.map.has_road(n) && self.guard_fits(n, Some(treasure)))
            .collect()
    }

    fn has_guard_spot(&self, treasure: Tile) -> bool {
        !self.guard_spots(treasure).is_empty()
    }

    /// Posts a guard next to `treasure`, so that its zone covers it.
    fn guard_beside(&mut self, treasure: Tile) -> bool {
        let spots = self.guard_spots(treasure);
        let Some(&at) = spots.choose(self.rng) else {
            return false;
        };
        let guard = self.new_guard(at);
        self.objects.insert(at, guard);
        true
    }

    /// How hemmed in a tile is: impassable tiles within two steps.
    fn narrowness(&self, at: Tile) -> usize {
        square(at, 2).filter(|&t| !self.map.passable(t)).count()
    }

    /// One guard at the tightest point of each road between towns, away from both ends.
    fn chokepoint_guards(&mut self, routes: &[Vec<Tile>]) -> Option<()> {
        for route in routes {
            let spot = route
                .iter()
                .enumerate()
                .filter(|&(_, &at)| self.guard_fits(at, None))
                // Tightest first, then nearest the middle of the road.
                .min_by_key(|&(i, &at)| {
                    (
                        std::cmp::Reverse(self.narrowness(at)),
                        i.abs_diff(route.len() / 2),
                    )
                })
                .map(|(_, &at)| at);
            // A short road may already be watched, or lie too near towns throughout.
            if let Some(at) = spot {
                let guard = self.new_guard(at);
                self.objects.insert(at, guard);
            }
        }
        let guards = self
            .objects
            .values()
            .filter(|o| matches!(o, MapObject::Guard { .. }))
            .count();
        (guards >= self.towns.len()).then_some(())
    }

    /// Piles, chests and shrines. Fails if not even one of each fits.
    fn treasures(&mut self, area: usize) -> Option<()> {
        const KINDS: [ResourceKind; 6] = ResourceKind::ALL;
        // Two easy piles beside every town.
        for town in self.towns.clone() {
            for _ in 0..2 {
                if let Some(at) = self.pick(|_, at| (3..=8).contains(&chebyshev(at, town))) {
                    let kind = KINDS[self.rng.gen_range(0..3)];
                    let pile = self.new_pile(kind);
                    self.objects.insert(at, pile);
                }
            }
        }
        let shrines = (area / 450).max(2);
        for _ in 0..shrines {
            let Some(at) = self.pick(|b, at| b.town_distance(at) >= 6) else {
                break;
            };
            const ATTRIBUTES: [AttributeKind; 4] = [
                AttributeKind::Might,
                AttributeKind::Ward,
                AttributeKind::Arcana,
                AttributeKind::Lore,
            ];
            let attribute = ATTRIBUTES[self.rng.gen_range(0..ATTRIBUTES.len())];
            self.objects.insert(
                at,
                MapObject::Shrine {
                    attribute,
                    amount: 1,
                },
            );
        }
        for _ in 0..(area / 220).max(3) {
            let Some(at) = self.pick(|b, at| b.town_distance(at) >= 6) else {
                break;
            };
            let gold = 250 * self.rng.gen_range(2..=6);
            self.objects.insert(at, MapObject::Chest { gold });
            if self.rng.gen_bool(0.5) {
                self.guard_beside(at);
            }
        }
        for _ in 0..area / 100 {
            let Some(at) = self.pick(|b, at| b.town_distance(at) >= 6) else {
                break;
            };
            let kind = KINDS[self.rng.gen_range(0..KINDS.len())];
            let pile = self.new_pile(kind);
            self.objects.insert(at, pile);
            if self.rng.gen_bool(0.2) {
                self.guard_beside(at);
            }
        }
        let has = |f: fn(&MapObject) -> bool| self.objects.values().any(f);
        (has(|o| matches!(o, MapObject::Pile { .. }))
            && has(|o| matches!(o, MapObject::Chest { .. }))
            && has(|o| matches!(o, MapObject::Shrine { .. })))
        .then_some(())
    }

    fn new_pile(&mut self, kind: ResourceKind) -> MapObject {
        let amount = match kind {
            ResourceKind::Gold => 100 * self.rng.gen_range(3..=8),
            ResourceKind::Timber | ResourceKind::Stone => self.rng.gen_range(4..=9),
            _ => self.rng.gen_range(2..=5),
        };
        MapObject::Pile { kind, amount }
    }

    /// Linked portal pairs across larger maps.
    fn portals(&mut self, area: usize) {
        for _ in 0..area / 4000 {
            let far = |b: &Builder, at: Tile| b.town_distance(at) >= FAR_FROM_TOWNS;
            let Some(a) = self.pick(far) else { return };
            let reach = self.map.width.min(self.map.height) as i32 / 3;
            // `a` is not placed yet, so the distance rule also keeps the two apart.
            let Some(b) = self.pick(|s, at| far(s, at) && chebyshev(a, at) >= reach) else {
                return;
            };
            self.objects.insert(a, MapObject::Portal { to: b });
            self.objects.insert(b, MapObject::Portal { to: a });
        }
    }

    /// Tiles walkable from `from` without passing through any object. With `peaceful`,
    /// guard zones are closed too; otherwise guards can be beaten and walked over.
    fn flood(&self, from: Tile, peaceful: bool) -> HashSet<Tile> {
        let mut seen = HashSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            for n in at.neighbors() {
                let open = match self.objects.get(&n) {
                    None => {
                        !peaceful || guard_covering(&self.map, &self.objects, n, None).is_none()
                    }
                    Some(MapObject::Guard { .. }) => !peaceful,
                    Some(_) => false,
                };
                if open && self.map.passable(n) && seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// All starts connected by land, nothing sealed off, starting mines free to take.
    fn playable(&self) -> bool {
        let Some(&first) = self.starts.first() else {
            return false;
        };
        let touches =
            |land: &HashSet<Tile>, at: Tile| at.neighbors().iter().any(|n| land.contains(n));
        let land = self.flood(first, false);
        let connected = self.starts.iter().all(|s| land.contains(s))
            && self.objects.keys().all(|&at| touches(&land, at))
            // Towns must also be connected by terrain alone.
            && self.towns.iter().all(|&t| land_route(&self.map, first, t).is_some() || t == first);
        connected
            && self.starts.iter().zip(&self.towns).all(|(&start, &town)| {
                let safe = self.flood(start, true);
                self.map.passable(start)
                    && self
                        .objects
                        .iter()
                        .filter(|(&at, o)| {
                            matches!(
                                o,
                                MapObject::Mine {
                                    kind: ResourceKind::Timber | ResourceKind::Stone,
                                    ..
                                }
                            ) && NEAR_MINE.contains(&chebyshev(at, town))
                        })
                        .all(|(&at, _)| touches(&safe, at))
            })
    }
}
