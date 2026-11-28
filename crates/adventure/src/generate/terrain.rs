//! Biomes, obstacles, starting grounds and roads.

use super::sea::{self, Sea};
use crate::map::{Map, Terrain};
use crate::path::{astar, Path};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use realm_core::Tile;
use std::f64::consts::TAU;

/// Tiles around a town that are always open grass.
const HOMELAND: i32 = 2;

pub(super) fn chebyshev(a: Tile, b: Tile) -> i32 {
    a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)) as i32
}

pub(super) fn random_tile(map: &Map, rng: &mut ChaCha8Rng) -> Tile {
    Tile::new(
        rng.gen_range(0..map.width as i32),
        rng.gen_range(0..map.height as i32),
    )
}

/// The tiles within `radius` steps of `center`, on or off the map.
pub(super) fn square(center: Tile, radius: i32) -> impl Iterator<Item = Tile> {
    (-radius..=radius).flat_map(move |dy| {
        (-radius..=radius).map(move |dx| Tile::new(center.x + dx, center.y + dy))
    })
}

/// Every tile of the map in row-major order.
pub(super) fn all_tiles(map: &Map) -> impl Iterator<Item = Tile> {
    let (w, h) = (map.width as i32, map.height as i32);
    (0..h).flat_map(move |y| (0..w).map(move |x| Tile::new(x, y)))
}

/// Town sites spread evenly round an oval, at a random rotation.
pub(super) fn town_sites(width: u32, height: u32, players: u8, rng: &mut ChaCha8Rng) -> Vec<Tile> {
    let turn: f64 = rng.gen_range(0.0..TAU);
    let (cx, cy) = (f64::from(width - 1) / 2.0, f64::from(height - 1) / 2.0);
    (0..players)
        .map(|i| {
            let angle = turn + TAU * f64::from(i) / f64::from(players);
            let x = cx + angle.cos() * (cx - 5.0);
            let y = cy + angle.sin() * (cy - 5.0);
            Tile::new(x.round() as i32, y.round() as i32)
        })
        .collect()
}

/// Patchwork biomes with lakes, mountain ridges and seas, keeping the ground round towns
/// open.
pub(super) fn landscape(
    width: u32,
    height: u32,
    towns: &[Tile],
    water: super::Water,
    rng: &mut ChaCha8Rng,
) -> (Map, Vec<Sea>) {
    use Terrain::*;
    const BIOMES: [Terrain; 9] = [
        Grass, Grass, Forest, Forest, Hills, Sand, Snow, Swamp, Grass,
    ];

    let mut map = Map::filled(width, height, Grass);
    let area = (width * height) as usize;
    let seeds: Vec<(Tile, Terrain)> = (0..area / 60)
        .map(|_| {
            (
                random_tile(&map, rng),
                BIOMES[rng.gen_range(0..BIOMES.len())],
            )
        })
        .collect();
    let tiles: Vec<Tile> = all_tiles(&map).collect();
    for &at in &tiles {
        let nearest = seeds.iter().min_by_key(|(s, _)| {
            let (dx, dy) = (s.x - at.x, s.y - at.y);
            dx * dx + dy * dy
        });
        if let Some(&(_, terrain)) = nearest {
            map.set_terrain(at, terrain);
        }
    }

    // Ponds; a dry map has none.
    let ponds = if water == super::Water::None { 0 } else { area / 450 };
    for _ in 0..ponds {
        let center = random_tile(&map, rng);
        let radius: i32 = rng.gen_range(1..=3);
        for &at in &tiles {
            let (dx, dy) = (at.x - center.x, at.y - center.y);
            if dx * dx + dy * dy <= radius * radius + rng.gen_range(0..=radius) {
                map.set_terrain(at, Water);
            }
        }
    }

    for _ in 0..area / 130 {
        let mut at = random_tile(&map, rng);
        let heading: usize = rng.gen_range(0..8);
        for _ in 0..rng.gen_range(4..14) {
            map.set_terrain(at, Mountain);
            // Wander, mostly keeping the ridge's heading.
            let direction = if rng.gen_bool(0.7) {
                heading
            } else {
                rng.gen_range(0..8)
            };
            at = at.neighbors()[direction];
        }
    }

    // Groves and knolls break up open ground so no stretch of the map is featureless.
    for _ in 0..area / 30 {
        let center = random_tile(&map, rng);
        if map.terrain(center) != Some(Grass)
            && map.terrain(center) != Some(Sand)
            && map.terrain(center) != Some(Snow)
        {
            continue;
        }
        let feature = if rng.gen_bool(0.7) { Forest } else { Hills };
        for at in square(center, 1) {
            if map.terrain(at).is_some_and(|t| t != Water && t != Mountain) && rng.gen_bool(0.55) {
                map.set_terrain(at, feature);
            }
        }
    }

    let seas = sea::plan(&map, towns, water, rng);
    for s in &seas {
        sea::carve(&mut map, s, rng);
    }

    for &town in towns {
        for &at in &tiles {
            let from = chebyshev(at, town);
            // A home sea reaches the edge of its town's grounds.
            let harbour =
                from == HOMELAND && map.terrain(at) == Some(Water) && seas.iter().any(|s| s.home);
            if from <= HOMELAND && !harbour {
                map.set_terrain(at, Grass);
            }
        }
    }
    (map, seas)
}

/// The cheapest overland route, ignoring objects.
pub(super) fn land_route(map: &Map, from: Tile, to: Tile) -> Option<Path> {
    astar(
        from,
        to,
        |at| {
            at.neighbors()
                .into_iter()
                .filter_map(move |n| Some((n, map.step_cost(at, n)?)))
        },
        // Roads laid earlier cost 50, so assume the whole way could be road.
        |at| chebyshev(at, to) * crate::map::ROAD_COST,
    )
}

/// Joins each town to the next one round the oval. Returns the routes, or `None` if two
/// towns have no land between them.
pub(super) fn lay_roads(map: &mut Map, towns: &[Tile]) -> Option<Vec<Vec<Tile>>> {
    // One town gets a road to the middle; two need only one road between them.
    let links = match towns.len() {
        0 => 0,
        1 | 2 => towns.len() - 1,
        n => n,
    };
    let mut routes = Vec::new();
    for i in 0..links {
        let route = land_route(map, towns[i], towns[(i + 1) % towns.len()])?.tiles;
        for &at in &route {
            map.set_road(at, true);
        }
        routes.push(route);
    }
    Some(routes)
}
