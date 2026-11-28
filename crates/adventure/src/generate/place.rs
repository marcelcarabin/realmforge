//! Putting objects on the landscape and checking the result is playable.

mod deep;

use super::sea::Sea;
use super::terrain::{
    all_tiles, chebyshev, land_route, landscape, lay_roads, random_tile, square, town_sites,
};
use super::{GeneratedMap, MapParams};
use crate::landmarks::SIGNPOST_LINES;
use crate::map::{Map, Terrain};
use crate::object::{guard_covering, AttributeKind, MapObject};
use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use realm_core::{ArtifactId, ResourceKind, Tile, TownId, UnitId};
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

/// Piles at least this far from every town are anyone's; nearer ones are dealt out evenly.
const OPEN_PILES_FROM_TOWNS: i32 = 9;
/// With at most this many players every seat must get its mines in its own part of the map.
const MOST_SEATS_DEALT_STRICTLY: u8 = 4;

/// Rough strength of one creature by rank (0 is the weakest seventh of the unit pool),
/// counted in creatures of the lowest rank.
const RANK_WEIGHT: [u32; 7] = [1, 3, 13, 28, 70, 135, 310];

/// How strong a guard is: the ranks its creatures come from and the total weight they add
/// up to.
struct Watch {
    ranks: std::ops::RangeInclusive<usize>,
    weight: std::ops::RangeInclusive<u32>,
}

/// Guards within reach of an opening army.
const LIGHT_WATCH: Watch = Watch {
    ranks: 0..=2,
    weight: 14..=26,
};
/// Guards far from every town.
const HEAVY_WATCH: Watch = Watch {
    ranks: 2..=4,
    weight: 90..=170,
};
const RARE_MINE_WATCH: Watch = Watch {
    ranks: 1..=3,
    weight: 60..=80,
};
const GOLD_MINE_WATCH: Watch = Watch {
    ranks: 2..=3,
    weight: 100..=125,
};

/// Guards over relics, by the relic's rarity (1 to 3).
const RELIC_WATCH: [Watch; 3] = [
    Watch {
        ranks: 1..=2,
        weight: 40..=60,
    },
    Watch {
        ranks: 2..=3,
        weight: 90..=130,
    },
    Watch {
        ranks: 3..=5,
        weight: 170..=240,
    },
];
/// Lairs house creatures of the weakest ranks of the pool (tiers 1 to 4 of 7).
const LAIR_RANKS: usize = 4;
/// Sites keep at least this far from every town, and come in nearer only when they must.
const SITE_FROM_TOWNS: i32 = 6;
const SITE_FALLBACK_FROM_TOWNS: i32 = 4;

/// Creature caves house the middle ranks of the pool (tiers 3 to 5 of 7).
const CAVE_RANKS: std::ops::RangeInclusive<usize> = 2..=4;
/// A cave's keepers: creatures of one of those ranks.
const CAVE_WATCH: Watch = Watch {
    ranks: CAVE_RANKS,
    weight: 70..=130,
};
/// One of each landmark per this many tiles, never fewer than one where there is room.
const MILL_AREA: usize = 3000;
const CAVE_AREA: usize = 2600;
const HERMIT_AREA: usize = 3000;
const FONT_AREA: usize = 3500;
const SIGNPOST_AREA: usize = 900;

/// Random tries before `pick` scans the map.
const SAMPLES: u32 = 300;

/// One try at a map; `None` if some requirement could not be met.
pub(super) fn attempt(
    params: MapParams,
    pool: &[UnitId],
    relics: &[(ArtifactId, u8)],
    underground: bool,
    water: super::Water,
    rng: &mut ChaCha8Rng,
) -> Option<GeneratedMap> {
    let towns = town_sites(params.width, params.height, params.players, rng);
    let (mut map, seas) = landscape(params.width, params.height, &towns, water, rng);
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
        seas,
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
    builder.islands()?;
    builder.moorings()?;
    let area = (params.width * params.height) as usize;
    builder.treasures(area)?;
    builder.portals(area);
    builder.sites(area)?;
    builder.relics(area, relics)?;
    if !builder.playable() {
        return None;
    }
    // Laid once the surface stands, so that a seed's earlier objects stay where they are, and
    // before the underground is dug, so that they all lie under the open sky.
    builder.landmarks(area);
    if underground {
        builder.underground(relics)?;
    }
    Some(GeneratedMap {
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
    seas: Vec<Sea>,
    pool: &'a [UnitId],
    rng: &'a mut ChaCha8Rng,
}

/// How many of each site a map of `area` tiles gets: never fewer than one.
pub(super) fn site_counts(area: usize) -> [usize; 4] {
    [
        (area / 1200).max(1), // lairs
        (area / 3000).max(1), // trading posts
        (area / 2500).max(1), // observatories
        (area / 2000).max(1), // wellsprings
    ]
}

/// How many relics a map of `area` tiles gets.
pub(super) fn relic_count(area: usize) -> usize {
    (area / 1600).clamp(1, 8)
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

    fn on_island(&self, at: Tile) -> bool {
        self.seas.iter().any(|s| s.on_island(at))
    }

    /// Open, road-free land off the islands, with a clear ring of two tiles to any other
    /// object.
    fn is_free(&self, at: Tile) -> bool {
        self.map.passable(at)
            && !self.on_island(at)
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
        for (seat, town) in self.towns.clone().into_iter().enumerate() {
            for kind in [ResourceKind::Timber, ResourceKind::Stone] {
                let at = self.pick(|b, at| {
                    NEAR_MINE.contains(&chebyshev(at, town))
                        && b.town_distance(at) >= *NEAR_MINE.start()
                        && b.sector(at) == Some(seat)
                })?;
                self.objects
                    .insert(at, MapObject::Mine { kind, owner: None });
            }
        }
        Some(())
    }

    /// Guarded rare and gold mines in each player's part of the map. Every seat gets as
    /// many as the others, behind identical guards.
    fn far_mines(&mut self, players: u8) -> Option<()> {
        use ResourceKind::*;
        const RARE: [ResourceKind; 3] = [Aether, Glimmer, Brimsalt];
        let seats = usize::from(players);
        // Enough for all three rare kinds to be on the map.
        let rare_each = RARE.len().div_ceil(seats);
        for slot in 0..=rare_each {
            let watch = if slot < rare_each {
                &RARE_MINE_WATCH
            } else {
                &GOLD_MINE_WATCH
            };
            let guard = self.guard_of(watch);
            for seat in 0..seats {
                let kind = if slot < rare_each {
                    RARE[(slot * seats + seat) % RARE.len()]
                } else {
                    Gold
                };
                let at = self.far_site(seat, players <= MOST_SEATS_DEALT_STRICTLY)?;
                self.objects
                    .insert(at, MapObject::Mine { kind, owner: None });
                if !self.guard_beside(at, guard.clone()) {
                    return None;
                }
            }
        }
        Some(())
    }

    /// A site well away from every town, in `player`'s part of the map. Unless `strictly`,
    /// another part will do when that one has no room.
    fn far_site(&mut self, player: usize, strictly: bool) -> Option<Tile> {
        (CROWDED_FAR_FROM_TOWNS..=FAR_FROM_TOWNS)
            .rev()
            .find_map(|min| {
                let far =
                    move |b: &Builder, at: Tile| b.town_distance(at) >= min && b.has_guard_spot(at);
                let own = self.pick(|b, at| far(b, at) && b.sector(at) == Some(player));
                match own {
                    None if !strictly => self.pick(far),
                    own => own,
                }
            })
    }

    /// Creatures drawn from the ranks `watch` names, as many as make up its weight, so that
    /// a handful of strong creatures and a crowd of weak ones are about as hard to beat.
    fn guard_of(&mut self, watch: &Watch) -> MapObject {
        let len = self.pool.len();
        let ranks = RANK_WEIGHT.len();
        let first = (watch.ranks.start() * len / ranks).min(len - 1);
        let end = ((watch.ranks.end() + 1) * len / ranks).clamp(first + 1, len);
        let index = self.rng.gen_range(first..end);
        let each = RANK_WEIGHT[index * ranks / len];
        let weight = self.rng.gen_range(watch.weight.clone());
        let count = ((weight + each / 2) / each).max(1);
        MapObject::Guard {
            unit: self.pool[index].clone(),
            count,
        }
    }

    /// A guard of a strength that grows with distance from the towns.
    fn new_guard(&mut self, at: Tile) -> MapObject {
        if self.town_distance(at) >= 2 * FAR_FROM_TOWNS - 4 {
            self.guard_of(&HEAVY_WATCH)
        } else {
            self.guard_of(&LIGHT_WATCH)
        }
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

    /// Posts `guard` next to `treasure`, so that its zone covers it.
    fn guard_beside(&mut self, treasure: Tile, guard: MapObject) -> bool {
        let spots = self.guard_spots(treasure);
        let Some(&at) = spots.choose(self.rng) else {
            return false;
        };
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

    /// A guarded hoard on every island. The home seas' islands all hold the same; the
    /// others hold a mine.
    fn islands(&mut self) -> Option<()> {
        let kinds = ResourceKind::ALL;
        let home_kind = kinds[self.rng.gen_range(1..kinds.len())];
        let home_guard = self.guard_of(&RARE_MINE_WATCH);
        let home_pile = self.new_pile(home_kind);
        let home_gold = 250 * self.rng.gen_range(5..=7);
        for sea in self.seas.clone() {
            if sea.home {
                let chest = MapObject::Chest { gold: home_gold };
                self.hoard(sea, chest, home_pile.clone(), home_guard.clone())?;
            } else {
                let kind = [
                    ResourceKind::Gold,
                    ResourceKind::Aether,
                    ResourceKind::Glimmer,
                    ResourceKind::Brimsalt,
                ][self.rng.gen_range(0..4)];
                let guard = self.guard_of(&GOLD_MINE_WATCH);
                let chest = MapObject::Chest {
                    gold: 250 * self.rng.gen_range(6..=10),
                };
                self.hoard(sea, MapObject::Mine { kind, owner: None }, chest, guard)?;
            }
        }
        Some(())
    }

    /// Lays `prize` in the middle of the sea's island, `guard` beside it and `extra`
    /// somewhere else on the island.
    fn hoard(
        &mut self,
        sea: Sea,
        prize: MapObject,
        extra: MapObject,
        guard: MapObject,
    ) -> Option<()> {
        let middle = sea.center;
        self.objects.insert(middle, prize);
        let spots: Vec<Tile> = middle
            .neighbors()
            .into_iter()
            .filter(|&t| sea.on_island(t) && self.map.passable(t))
            .collect();
        let post = *spots.choose(self.rng)?;
        self.objects.insert(post, guard);
        let rest: Vec<Tile> = square(middle, sea.radius)
            .filter(|&t| sea.on_island(t) && chebyshev(t, post) > 1 && t != middle)
            .collect();
        let spare = *rest.choose(self.rng)?;
        self.objects.insert(spare, extra);
        Some(())
    }

    /// An abandoned boat on the mainland shore of every open sea.
    fn moorings(&mut self) -> Option<()> {
        let first = *self.starts.first()?;
        let mainland = self.flood(first, false);
        for sea in self.seas.clone().into_iter().filter(|s| !s.home) {
            let shore: Vec<Tile> = square(sea.center, sea.radius + 1)
                .filter(|&t| {
                    self.map.is_water(t)
                        && t.neighbors().iter().any(|n| mainland.contains(n))
                        && !t.neighbors().iter().any(|n| self.objects.contains_key(n))
                })
                .collect();
            let at = *shore.choose(self.rng)?;
            self.objects.insert(at, MapObject::Boat);
        }
        Some(())
    }

    /// Piles, chests and shrines. Fails if not even one of each fits.
    fn treasures(&mut self, area: usize) -> Option<()> {
        const KINDS: [ResourceKind; 6] = ResourceKind::ALL;
        // Two easy piles beside every town, the same for each.
        for _ in 0..2 {
            let kind = KINDS[self.rng.gen_range(0..3)];
            let pile = self.new_pile(kind);
            for (seat, town) in self.towns.clone().into_iter().enumerate() {
                let at = self.pick(|b, at| {
                    (3..OPEN_PILES_FROM_TOWNS).contains(&chebyshev(at, town))
                        && b.sector(at) == Some(seat)
                })?;
                self.objects.insert(at, pile.clone());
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
                let guard = self.new_guard(at);
                self.guard_beside(at, guard);
            }
        }
        for _ in 0..area / 100 {
            let Some(at) = self.pick(|b, at| b.town_distance(at) >= OPEN_PILES_FROM_TOWNS) else {
                break;
            };
            let kind = KINDS[self.rng.gen_range(0..KINDS.len())];
            let pile = self.new_pile(kind);
            self.objects.insert(at, pile);
            if self.rng.gen_bool(0.2) {
                let guard = self.new_guard(at);
                self.guard_beside(at, guard);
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

    /// A free tile at least `far` from every town, or nearer if the map has no room.
    fn site(&mut self, far: i32, want: impl Fn(&Self, Tile) -> bool) -> Option<Tile> {
        let want = &want;
        self.pick(|b, at| b.town_distance(at) >= far && want(b, at))
            .or_else(|| {
                self.pick(|b, at| b.town_distance(at) >= SITE_FALLBACK_FROM_TOWNS && want(b, at))
            })
    }

    /// Lairs, trading posts, observatories and wellsprings. Fails unless each fits once.
    fn sites(&mut self, area: usize) -> Option<()> {
        let [lairs, posts, observatories, wells] = site_counts(area);
        for i in 0..lairs {
            let Some(at) = self.site(SITE_FROM_TOWNS, |_, _| true) else {
                if i == 0 {
                    return None;
                }
                break;
            };
            let weakest = (LAIR_RANKS * self.pool.len() / RANK_WEIGHT.len()).max(1);
            let unit = self.pool[self.rng.gen_range(0..weakest)].clone();
            self.objects.insert(
                at,
                MapObject::Lair {
                    unit,
                    available: 0,
                    owner: None,
                },
            );
            if self.rng.gen_bool(0.4) {
                let guard = self.new_guard(at);
                self.guard_beside(at, guard);
            }
        }
        type Make = fn() -> MapObject;
        let kinds: [(usize, i32, Make); 3] = [
            (posts, SITE_FROM_TOWNS, || MapObject::TradingPost),
            (observatories, SITE_FROM_TOWNS + 2, || {
                MapObject::Observatory {
                    seen_by: Vec::new(),
                }
            }),
            (wells, SITE_FROM_TOWNS, || MapObject::Wellspring {
                drawn: Vec::new(),
            }),
        ];
        for (count, far, make) in kinds {
            for i in 0..count {
                let Some(at) = self.site(far, |_, _| true) else {
                    if i == 0 {
                        return None;
                    }
                    break;
                };
                self.objects.insert(at, make());
            }
        }
        Some(())
    }

    /// Relics from `pool`, each a different artifact. The rarer, the further out and the
    /// stronger the guard; most common ones are guarded too. Fails unless one fits.
    fn relics(&mut self, area: usize, pool: &[(ArtifactId, u8)]) -> Option<()> {
        if pool.is_empty() {
            return Some(());
        }
        let mut laid: Vec<&ArtifactId> = Vec::new();
        for i in 0..relic_count(area).min(pool.len()) {
            let roll = self.rng.gen_range(0..100);
            let rarity = match roll {
                0..50 => 1,
                50..85 => 2,
                _ => 3,
            };
            let fresh: Vec<&(ArtifactId, u8)> =
                pool.iter().filter(|(id, _)| !laid.contains(&id)).collect();
            let of_rarity: Vec<_> = fresh
                .iter()
                .copied()
                .filter(|(_, r)| *r == rarity)
                .collect();
            let choices = if of_rarity.is_empty() {
                fresh
            } else {
                of_rarity
            };
            let Some(chosen) = choices.choose(self.rng).copied() else {
                break;
            };
            let (id, rarity) = (&chosen.0, chosen.1.clamp(1, 3));
            let guarded = rarity > 1 || self.rng.gen_bool(0.7);
            let far = if rarity == 3 {
                FAR_FROM_TOWNS
            } else {
                SITE_FROM_TOWNS + 2
            };
            let at = self.site(far, |b, at| !guarded || b.has_guard_spot(at));
            let Some(at) = at else {
                if i == 0 {
                    return None;
                }
                break;
            };
            self.objects.insert(
                at,
                MapObject::Relic {
                    artifact: id.clone(),
                },
            );
            if guarded {
                let guard = self.guard_of(&RELIC_WATCH[usize::from(rarity) - 1]);
                if !self.guard_beside(at, guard) {
                    return None;
                }
            }
            laid.push(id);
        }
        Some(())
    }

    /// Mills, creature caves, hermits, charm fonts and signposts, as many as fit. Mills
    /// favour the waterside and signposts the roadside.
    fn landmarks(&mut self, area: usize) {
        let many = |per: usize| (area / per).max(1);
        let mut laid = Vec::new();
        for _ in 0..many(MILL_AREA) {
            let waterside = |b: &Builder, at: Tile| b.beside(at, Terrain::Water);
            let spot = self
                .pick(|b, at| b.town_distance(at) >= SITE_FROM_TOWNS && waterside(b, at))
                .or_else(|| self.site(SITE_FROM_TOWNS, |_, _| true));
            self.lay(
                &mut laid,
                spot,
                MapObject::Watermill {
                    visited: Vec::new(),
                },
            );
        }
        for _ in 0..many(MILL_AREA) {
            let seed = self.rng.gen();
            let spot = self.site(SITE_FROM_TOWNS, |_, _| true);
            self.lay(
                &mut laid,
                spot,
                MapObject::Windmill {
                    seed,
                    visited: Vec::new(),
                },
            );
        }
        for _ in 0..many(CAVE_AREA) {
            let spot = self.site(SITE_FROM_TOWNS + 2, |_, _| true);
            let cave = self.new_cave();
            self.lay(&mut laid, spot, cave);
        }
        for _ in 0..many(HERMIT_AREA) {
            let spot = self.site(SITE_FROM_TOWNS, |_, _| true);
            self.lay(&mut laid, spot, MapObject::Hermit { taught: Vec::new() });
        }
        for _ in 0..many(FONT_AREA) {
            let spot = self.site(SITE_FROM_TOWNS, |_, _| true);
            self.lay(&mut laid, spot, MapObject::CharmFont { drunk: Vec::new() });
        }
        let first_line = self.rng.gen_range(0..SIGNPOST_LINES);
        for i in 0..many(SIGNPOST_AREA).min(usize::from(SIGNPOST_LINES)) {
            let roadside = |b: &Builder, at: Tile| {
                at.neighbors()
                    .iter()
                    .any(|&n| b.map.contains(n) && b.map.has_road(n))
            };
            let spot = self
                .pick(|b, at| b.town_distance(at) >= SITE_FALLBACK_FROM_TOWNS && roadside(b, at))
                .or_else(|| self.site(SITE_FROM_TOWNS, |_, _| true));
            let line = (first_line + i as u8) % SIGNPOST_LINES;
            self.lay(&mut laid, spot, MapObject::Signpost { line });
        }
        self.keep_playable(laid);
    }

    fn beside(&self, at: Tile, terrain: Terrain) -> bool {
        at.neighbors()
            .iter()
            .any(|&n| self.map.terrain(n) == Some(terrain))
    }

    /// Takes back whichever of the objects on `laid` would seal something off or close the
    /// safe way to a starting mine.
    fn keep_playable(&mut self, laid: Vec<Tile>) {
        if self.playable() {
            return;
        }
        // Rare: take them all up and put them back one at a time.
        let held: Vec<(Tile, MapObject)> = laid
            .into_iter()
            .filter_map(|at| Some((at, self.objects.remove(&at)?)))
            .collect();
        for (at, object) in held {
            self.objects.insert(at, object);
            if !self.playable() {
                self.objects.remove(&at);
            }
        }
    }

    /// Puts `object` on `spot`, if there is one, and notes it in `laid`.
    fn lay(&mut self, laid: &mut Vec<Tile>, spot: Option<Tile>, object: MapObject) {
        let Some(at) = spot else { return };
        self.objects.insert(at, object);
        laid.push(at);
    }

    fn new_cave(&mut self) -> MapObject {
        let (unit, guards) = match self.guard_of(&CAVE_WATCH) {
            MapObject::Guard { unit, count } => (unit, count.max(2)),
            _ => (self.pool[0].clone(), 2),
        };
        MapObject::Cave {
            unit,
            guards,
            available: 0,
            owner: None,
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

    /// Tiles a hero could get to from `from` with a boat wherever one is wanted.
    fn flood_by_sea(&self, from: Tile) -> HashSet<Tile> {
        let mut seen = HashSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            for n in at.neighbors() {
                let open = matches!(
                    self.objects.get(&n),
                    None | Some(MapObject::Guard { .. } | MapObject::Boat)
                );
                let ground = self.map.passable(n) || self.map.is_water(n);
                if open && ground && seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// All starts connected by land, nothing sealed off (the islands excepted, which lie
    /// across the water), starting mines free to take.
    fn playable(&self) -> bool {
        let Some(&first) = self.starts.first() else {
            return false;
        };
        let touches =
            |land: &HashSet<Tile>, at: Tile| at.neighbors().iter().any(|n| land.contains(n));
        let land = self.flood(first, false);
        let by_sea = self.flood_by_sea(first);
        let connected = self.starts.iter().all(|s| land.contains(s))
            && self.objects.keys().all(|&at| {
                touches(&land, at) || (self.on_island(at) && touches(&by_sea, at))
            })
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
