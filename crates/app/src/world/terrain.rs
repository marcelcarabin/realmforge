//! The ground of the adventure map: terrain tiles, ragged borders between kinds, and roads.
//!
//! All variation comes from the tile position, so the picture never flickers.

use super::widgets::Ui;
use crate::sprites::{SpriteRef, ROAD_EAST, ROAD_NORTH, ROAD_SOUTH, ROAD_WEST};
use macroquad::prelude::*;
use realm_adventure::{Map, Terrain};
use realm_core::Tile;

/// The four edge neighbours, in the order the edge arrays use: north, east, south, west.
const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// A fixed pseudo-random number for a tile; `salt` picks independent streams.
pub fn noise(tile: Tile, salt: u32) -> u32 {
    // An integer hash with good low bits.
    let mut h = (tile.x as u32).wrapping_mul(0x8da6_b343)
        ^ (tile.y as u32).wrapping_mul(0xd816_3841)
        ^ salt.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn offset(tile: Tile, (dx, dy): (i32, i32)) -> Tile {
    Tile::new(tile.x + dx, tile.y + dy)
}

/// For each side, the neighbouring terrain that spills over onto this tile. Only one of two
/// different neighbours spills, so borders do not just swap colours.
pub fn spill(map: &Map, tile: Tile) -> [Option<Terrain>; 4] {
    let Some(own) = map.terrain(tile) else { return [None; 4] };
    SIDES.map(|side| map.terrain(offset(tile, side)).filter(|&other| rank(other) > rank(own)))
}

/// Higher ranks spill over lower ones at a border.
fn rank(terrain: Terrain) -> u8 {
    match terrain {
        Terrain::Water => 0,
        Terrain::Mountain => 1,
        Terrain::Swamp => 2,
        Terrain::Sand => 3,
        Terrain::Grass => 4,
        Terrain::Hills => 5,
        Terrain::Forest => 6,
        Terrain::Snow => 7,
    }
}

/// The colour a terrain shows from far away (for the minimap).
pub fn color(terrain: Terrain) -> Color {
    let rgb = |r, g, b| Color::from_rgba(r, g, b, 255);
    match terrain {
        Terrain::Grass => rgb(109, 170, 44),
        Terrain::Forest => rgb(52, 101, 36),
        Terrain::Hills => rgb(150, 140, 62),
        Terrain::Sand => rgb(210, 170, 120),
        Terrain::Snow => rgb(222, 238, 214),
        Terrain::Swamp => rgb(78, 74, 78),
        Terrain::Water => rgb(89, 125, 206),
        Terrain::Mountain => rgb(133, 76, 48),
    }
}

/// A flat wash laid over each ground tile: the floor art is busy enough to fight with whatever
/// stands on it. It also tells forest floor from meadow.
fn wash(terrain: Terrain) -> Color {
    let rgba = |r, g, b, a| Color::from_rgba(r, g, b, a);
    match terrain {
        Terrain::Grass => rgba(104, 156, 50, 150),
        Terrain::Forest => rgba(50, 94, 42, 160),
        Terrain::Hills => rgba(142, 142, 56, 165),
        Terrain::Sand => rgba(206, 168, 118, 110),
        Terrain::Snow => rgba(214, 230, 220, 90),
        Terrain::Swamp => rgba(70, 76, 58, 120),
        Terrain::Mountain => rgba(92, 72, 62, 90),
        Terrain::Water => rgba(0, 0, 0, 0),
    }
}

/// A road crosses `tile` or, where a road runs diagonally, turns its corner here: the road
/// art only joins edge to edge.
pub fn paved(map: &Map, tile: Tile) -> bool {
    if map.has_road(tile) {
        return true;
    }
    if !map.contains(tile) {
        return false;
    }
    let passable = |t: Tile| {
        map.terrain(t).is_some_and(|k| !matches!(k, Terrain::Water | Terrain::Mountain))
    };
    (0..4).any(|i| {
        let (a, b) = (SIDES[i], SIDES[(i + 1) % 4]);
        let other = offset(tile, (a.0 + b.0, a.1 + b.1));
        if !map.has_road(offset(tile, a)) || !map.has_road(offset(tile, b)) || map.has_road(other) {
            return false;
        }
        // Of the two possible corners exactly one is used: dry ground first, else the upper.
        match (passable(tile), passable(other)) {
            (true, false) => true,
            (false, true) => false,
            _ => tile.y < other.y,
        }
    })
}

/// Which neighbours the road on `tile` runs on into.
pub fn road_mask(map: &Map, tile: Tile) -> u8 {
    SIDES
        .into_iter()
        .zip([ROAD_NORTH, ROAD_EAST, ROAD_SOUTH, ROAD_WEST])
        .filter(|&(side, _)| paved(map, offset(tile, side)))
        .fold(0, |mask, (_, bit)| mask | bit)
}

/// Copies the part `from` (source pixels) of a tile sprite onto the same spot of `r`.
fn patch(sprite: &SpriteRef<'_>, r: Rect, scale: f32, from: Rect, time: f32) {
    let frame = sprite.frames[((time.max(0.0) / 0.5) as usize) % 2];
    draw_texture_ex(
        sprite.texture,
        r.x + from.x * scale,
        r.y + from.y * scale,
        WHITE,
        DrawTextureParams {
            dest_size: Some(from.size() * scale),
            source: Some(Rect::new(frame.x + from.x, frame.y + from.y, from.w, from.h)),
            ..Default::default()
        },
    );
}

/// A strip of source pixels `depth` deep along a side, `at..at + 2` along it.
fn tooth(side: usize, at: f32, depth: f32) -> Rect {
    match side {
        0 => Rect::new(at, 0.0, 2.0, depth),
        1 => Rect::new(16.0 - depth, at, depth, 2.0),
        2 => Rect::new(at, 16.0 - depth, 2.0, depth),
        _ => Rect::new(0.0, at, depth, 2.0),
    }
}

/// A patch of flat colour waiting to be laid.
type Wash = (Rect, Color);

/// The teeth that neighbouring ground bites into one tile; their washes and any surf are
/// pushed onto `washes`.
fn borders(ui: &Ui, map: &Map, tile: Tile, r: Rect, time: f32, washes: &mut Vec<Wash>) {
    let Some(kind) = map.terrain(tile) else { return };
    let scale = r.w / 16.0;
    let on_screen = |part: Rect| Rect::new(r.x + part.x * scale, r.y + part.y * scale, part.w * scale, part.h * scale);
    for (side, other) in spill(map, tile).into_iter().enumerate() {
        let Some(other) = other else { continue };
        let paint = ui.art.terrain(other, noise(offset(tile, SIDES[side]), 0));
        let bits = noise(tile, 40 + side as u32);
        for i in 0..8 {
            // Depths of one to three pixels, with deeper bites away from the corners.
            let wobble = (bits >> (i * 3)) & 7;
            let depth = if i == 0 || i == 7 { 1.0 } else { [1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 4.0][wobble as usize] };
            let bite = tooth(side, i as f32 * 2.0, depth);
            patch(&paint, r, scale, bite, time);
            // Washed like the ground it comes from.
            washes.push((on_screen(bite), wash(other)));
        }
        if kind == Terrain::Water {
            // A broken line of surf just off the shore.
            for i in (0..8).filter(|i| (bits >> (i + 20)) & 1 == 1) {
                let along = i as f32 * 2.0;
                let surf = match side {
                    0 => Rect::new(along, 5.0, 2.0, 1.0),
                    1 => Rect::new(10.0, along, 1.0, 2.0),
                    2 => Rect::new(along, 10.0, 2.0, 1.0),
                    _ => Rect::new(5.0, along, 1.0, 2.0),
                };
                washes.push((on_screen(surf), Color::new(0.87, 0.93, 0.84, 0.55)));
            }
        }
    }
}

/// The ground of every tile in `tiles`, each given with where it goes on screen.
///
/// Drawn in layers, sprites apart from flat colour: switching between the two on every tile
/// would cost a draw call each time and far too much of the frame.
pub fn ground(ui: &Ui, map: &Map, tiles: &[(Tile, Rect)], time: f32) {
    let fill = |(r, colour): Wash| draw_rectangle(r.x, r.y, r.w, r.h, colour);
    for &(tile, r) in tiles {
        if let Some(kind) = map.terrain(tile) {
            ui.sprite(&ui.art.terrain(kind, noise(tile, 0)), r.point(), r.w / 16.0, time, WHITE);
        }
    }
    for &(tile, r) in tiles {
        if let Some(kind) = map.terrain(tile) {
            fill((r, wash(kind)));
        }
    }
    let mut washes = Vec::new();
    for &(tile, r) in tiles {
        borders(ui, map, tile, r, time, &mut washes);
    }
    washes.into_iter().for_each(fill);
}

/// The road piece for `tile`, if a road crosses it.
pub fn road(ui: &Ui, map: &Map, tile: Tile, r: Rect) {
    if paved(map, tile) {
        ui.sprite(&ui.art.road(road_mask(map, tile)), r.point(), r.w / 16.0, 0.0, WHITE);
    }
}

/// The trees, hill or peak standing on `tile`. Roads stay clear. With `loose`, trees stray a
/// few pixels outside their tile.
pub fn overlay(ui: &Ui, map: &Map, tile: Tile, r: Rect, loose: bool) {
    let Some(kind) = map.terrain(tile) else { return };
    if paved(map, tile) {
        return;
    }
    let dice = noise(tile, 5);
    // A mound on every hill tile reads as wallpaper; the tile's own wash marks the rest.
    if kind == Terrain::Hills && noise(tile, 11) % 5 < 2 {
        return;
    }
    // Each stretch of forest is mostly one kind of tree, with strays.
    let variant = match kind {
        Terrain::Forest if !dice.is_multiple_of(3) => noise(Tile::new(tile.x.div_euclid(4), tile.y.div_euclid(4)), 6),
        _ => dice,
    };
    if let Some(sprite) = ui.art.terrain_overlay(kind, variant) {
        let scale = r.w / 16.0;
        // Woods and hills stand a little off the grid so that they do not look planted in rows.
        let stray = |salt, spread: u32| (noise(tile, salt) % spread) as f32 - (spread / 2) as f32;
        let nudge = match kind {
            Terrain::Forest if loose => vec2(stray(9, 5), stray(10, 4)),
            Terrain::Hills if loose => vec2(stray(9, 7), stray(10, 5)),
            _ => Vec2::ZERO,
        };
        // Warmed to sit with the ground: woods a little, the glassy hill tops a lot.
        let tint = match kind {
            Terrain::Forest => Color::new(0.94, 0.96, 0.80, 1.0),
            Terrain::Hills => Color::new(1.0, 0.84, 0.46, 1.0),
            _ => WHITE,
        };
        ui.sprite(&sprite, r.point() + nudge * scale, scale, 0.0, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_fixed_per_tile_and_varies_between_tiles_and_salts() {
        let a = Tile::new(4, 9);
        assert_eq!(noise(a, 1), noise(a, 1));
        assert_ne!(noise(a, 1), noise(a, 2));
        let distinct: std::collections::HashSet<u32> =
            (0..64).map(|i| noise(Tile::new(i % 8, i / 8), 0) % 16).collect();
        assert!(distinct.len() > 8, "{distinct:?}");
    }

    #[test]
    fn only_one_side_of_a_border_spills() {
        let mut map = Map::filled(3, 3, Terrain::Grass);
        map.set_terrain(Tile::new(1, 0), Terrain::Sand);
        let grass_gets_sand = spill(&map, Tile::new(1, 1))[0];
        let sand_gets_grass = spill(&map, Tile::new(1, 0))[2];
        assert_eq!(grass_gets_sand, None);
        assert_eq!(sand_gets_grass, Some(Terrain::Grass));
        // Equal ground has no border to soften.
        assert_eq!(spill(&map, Tile::new(0, 2)), [None; 4]);
    }

    #[test]
    fn land_spills_onto_water_and_the_rim_spills_nothing() {
        let mut map = Map::filled(2, 1, Terrain::Water);
        map.set_terrain(Tile::new(1, 0), Terrain::Grass);
        assert_eq!(spill(&map, Tile::new(0, 0)), [None, Some(Terrain::Grass), None, None]);
    }

    fn roads(tiles: &[(i32, i32)]) -> Map {
        let mut map = Map::filled(5, 5, Terrain::Grass);
        for &(x, y) in tiles {
            map.set_road(Tile::new(x, y), true);
        }
        map
    }

    #[test]
    fn a_straight_road_joins_only_along_its_length() {
        let map = roads(&[(0, 2), (1, 2), (2, 2)]);
        assert_eq!(road_mask(&map, Tile::new(1, 2)), ROAD_EAST | ROAD_WEST);
        assert_eq!(road_mask(&map, Tile::new(0, 2)), ROAD_EAST);
    }

    #[test]
    fn a_diagonal_step_gets_exactly_one_corner_piece() {
        let map = roads(&[(1, 1), (2, 2)]);
        let corners = [Tile::new(2, 1), Tile::new(1, 2)];
        assert_eq!(corners.map(|t| paved(&map, t)), [true, false]);
        assert_eq!(road_mask(&map, corners[0]), ROAD_SOUTH | ROAD_WEST);
        assert_eq!(road_mask(&map, Tile::new(1, 1)), ROAD_EAST);
        assert_eq!(road_mask(&map, Tile::new(2, 2)), ROAD_NORTH);
    }

    #[test]
    fn the_corner_avoids_water_and_a_turned_corner_needs_no_help() {
        let mut map = roads(&[(1, 1), (2, 2)]);
        map.set_terrain(Tile::new(2, 1), Terrain::Water);
        assert!(!paved(&map, Tile::new(2, 1)));
        assert!(paved(&map, Tile::new(1, 2)));
        let turned = roads(&[(1, 1), (1, 2), (2, 2)]);
        assert!(!paved(&turned, Tile::new(2, 1)));
    }
}
