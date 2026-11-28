//! The big waters: seas with an island in the middle, which only a boat can reach.
//!
//! On maps with room, every town gets a home sea of its own two tiles from its walls, so
//! that all of them can build a shipyard or none can. Larger maps also have open seas away
//! from every town, each with an abandoned boat moored on its shore.

use super::terrain::{all_tiles, chebyshev, random_tile};
use crate::map::{Map, Terrain};
use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use realm_core::Tile;

/// How far the water of a home sea lies from its town.
pub(super) const HARBOUR_REACH: i32 = 2;
/// The nominal radius of a home sea.
const HOME_RADIUS: i32 = 5;
/// Open seas are this large, at random.
const OPEN_RADIUS: std::ops::RangeInclusive<i32> = 6..=7;
/// One open sea per this much of the map.
const AREA_PER_OPEN_SEA: usize = 2500;
/// The width of water round an island.
const CHANNEL: i32 = 3;
/// Random tries to find room for an open sea.
const TRIES: u32 = 200;

/// A sea and the island in its middle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sea {
    pub center: Tile,
    pub radius: i32,
    /// A town's own sea; the others are open to whoever gets there.
    pub home: bool,
}

/// Whether `at` lies in the rounded disc of `radius` round `center`.
fn in_disc(at: Tile, center: Tile, radius: i32) -> bool {
    let (dx, dy) = (at.x - center.x, at.y - center.y);
    dx * dx + dy * dy <= radius * radius + radius
}

impl Sea {
    fn island_radius(&self) -> i32 {
        self.radius - CHANNEL
    }

    pub fn on_island(&self, at: Tile) -> bool {
        in_disc(at, self.center, self.island_radius())
    }

    /// Whether `at` lies in the sea's water, not counting its ragged edge.
    fn is_open_water(&self, at: Tile) -> bool {
        in_disc(at, self.center, self.radius) && !self.on_island(at)
    }

    /// Whether the sea fits on the map with its channel unbroken.
    fn fits(&self, map: &Map) -> bool {
        let inset = self.radius - 1;
        (inset..map.width as i32 - inset).contains(&self.center.x)
            && (inset..map.height as i32 - inset).contains(&self.center.y)
    }

    /// Whether `other` leaves a strip of land between the two.
    fn clear_of(&self, other: &Sea) -> bool {
        chebyshev(self.center, other.center) >= self.radius + other.radius + 3
    }
}

/// Floods the sea, with a ragged outer shore, and raises its island.
pub(super) fn carve(map: &mut Map, sea: &Sea, rng: &mut ChaCha8Rng) {
    let shore = sea.radius * sea.radius + sea.radius;
    for at in all_tiles(map).collect::<Vec<_>>() {
        let (dx, dy) = (at.x - sea.center.x, at.y - sea.center.y);
        let d = dx * dx + dy * dy;
        if sea.on_island(at) {
            let ground = if in_disc(at, sea.center, sea.island_radius() - 1) {
                Terrain::Grass
            } else {
                Terrain::Sand
            };
            map.set_terrain(at, ground);
        } else if sea.is_open_water(at) || (d <= shore + sea.radius && rng.gen_bool(0.4)) {
            map.set_terrain(at, Terrain::Water);
        }
    }
}

/// Home seas for every town, or for none, and the open seas.
pub(super) fn plan(map: &Map, towns: &[Tile], water: super::Water, rng: &mut ChaCha8Rng) -> Vec<Sea> {
    if water == super::Water::None {
        return Vec::new();
    }
    let wide = water == super::Water::Islands;
    let mut seas = home_seas(map, towns, rng).unwrap_or_default();
    let open = (map.width * map.height) as usize / AREA_PER_OPEN_SEA;
    // Island maps: three times the open seas, each a few tiles wider.
    let (open, widen) = if wide { (open * 3 + 2, 3) } else { (open, 0) };
    for _ in 0..open {
        let radius = rng.gen_range(OPEN_RADIUS) + widen;
        if let Some(sea) = open_sea(map, towns, &seas, radius, radius + 5, rng) {
            seas.push(sea);
        }
    }
    // A small or crowded map still gets one sea, wherever one will go.
    if seas.is_empty() {
        seas.extend(open_sea(
            map,
            towns,
            &seas,
            HOME_RADIUS,
            HOME_RADIUS + 3,
            rng,
        ));
    }
    seas
}

/// A sea due north, south, east or west of each town, its nearest water exactly
/// [`HARBOUR_REACH`] tiles off. `None` unless every town has room for one.
fn home_seas(map: &Map, towns: &[Tile], rng: &mut ChaCha8Rng) -> Option<Vec<Sea>> {
    let mut seas: Vec<Sea> = Vec::new();
    for &town in towns {
        let mut ways = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        ways.shuffle(rng);
        let offset = HOME_RADIUS + HARBOUR_REACH;
        let sea = ways
            .into_iter()
            .map(|(dx, dy)| Sea {
                center: Tile::new(town.x + dx * offset, town.y + dy * offset),
                radius: HOME_RADIUS,
                home: true,
            })
            .find(|sea| {
                sea.fits(map)
                    && seas.iter().all(|s| sea.clear_of(s))
                    && towns
                        .iter()
                        .all(|&t| t == town || chebyshev(sea.center, t) >= sea.radius + 5)
            })?;
        seas.push(sea);
    }
    Some(seas)
}

/// A sea of `radius` at least `from_towns` from every town, if one is found.
fn open_sea(
    map: &Map,
    towns: &[Tile],
    seas: &[Sea],
    radius: i32,
    from_towns: i32,
    rng: &mut ChaCha8Rng,
) -> Option<Sea> {
    (0..TRIES).find_map(|_| {
        let sea = Sea {
            center: random_tile(map, rng),
            radius,
            home: false,
        };
        let apart = towns
            .iter()
            .all(|&t| chebyshev(sea.center, t) >= from_towns);
        (apart && sea.fits(map) && seas.iter().all(|s| sea.clear_of(s))).then_some(sea)
    })
}
