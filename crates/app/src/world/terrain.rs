//! Painted ground: textured terrain, soft borders between kinds, roads and fog.
//!
//! All variation comes from the tile position, so the picture never flickers.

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

/// For each side, the neighbouring terrain that spills over onto this tile. Only one of two
/// different neighbours spills, so borders do not just swap colours.
pub fn spill(map: &Map, tile: Tile) -> [Option<Terrain>; 4] {
    let Some(own) = map.terrain(tile) else { return [None; 4] };
    SIDES.map(|(dx, dy)| {
        map.terrain(Tile::new(tile.x + dx, tile.y + dy)).filter(|&other| rank(other) > rank(own))
    })
}

/// Which sides of an explored tile border unexplored land. The map's rim is not fog.
pub fn fog_sides(map: &Map, tile: Tile, explored: impl Fn(Tile) -> bool) -> [bool; 4] {
    SIDES.map(|(dx, dy)| {
        let n = Tile::new(tile.x + dx, tile.y + dy);
        map.contains(n) && !explored(n)
    })
}

/// Higher ranks spill over lower ones at a border.
fn rank(terrain: Terrain) -> u8 {
    match terrain {
        Terrain::Water => 0,
        Terrain::Mountain => 1,
        Terrain::Swamp => 2,
        Terrain::Sand => 3,
        Terrain::Hills => 4,
        Terrain::Grass => 5,
        Terrain::Forest => 6,
        Terrain::Snow => 7,
    }
}

pub fn color(terrain: Terrain) -> Color {
    match terrain {
        Terrain::Grass => Color::new(0.37, 0.52, 0.23, 1.0),
        Terrain::Forest => Color::new(0.25, 0.41, 0.19, 1.0),
        Terrain::Hills => Color::new(0.52, 0.48, 0.25, 1.0),
        Terrain::Sand => Color::new(0.79, 0.67, 0.43, 1.0),
        Terrain::Snow => Color::new(0.85, 0.88, 0.90, 1.0),
        Terrain::Swamp => Color::new(0.29, 0.33, 0.22, 1.0),
        Terrain::Water => Color::new(0.14, 0.32, 0.50, 1.0),
        Terrain::Mountain => Color::new(0.40, 0.34, 0.30, 1.0),
    }
}

fn shaded(c: Color, by: f32) -> Color {
    Color::new((c.r + by).clamp(0.0, 1.0), (c.g + by).clamp(0.0, 1.0), (c.b + by).clamp(0.0, 1.0), c.a)
}

/// A pseudo-random number in 0..1.
fn chance(tile: Tile, salt: u32) -> f32 {
    (noise(tile, salt) >> 8) as f32 / 16_777_216.0
}

/// A point inside `r`, with both coordinates running 0..1.
fn pt(r: Rect, x: f32, y: f32) -> Vec2 {
    vec2(r.x + x * r.w, r.y + y * r.h)
}

fn fill(r: Rect, x: f32, y: f32, w: f32, h: f32, color: Color) {
    draw_rectangle(r.x + x * r.w, r.y + y * r.h, w * r.w, h * r.h, color);
}

fn tri(r: Rect, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
    draw_triangle(pt(r, a.0, a.1), pt(r, b.0, b.1), pt(r, c.0, c.1), color);
}

fn line(r: Rect, a: (f32, f32), b: (f32, f32), thickness: f32, color: Color) {
    let (a, b) = (pt(r, a.0, a.1), pt(r, b.0, b.1));
    draw_line(a.x, a.y, b.x, b.y, thickness * r.w, color);
}

/// Dabs of lighter and darker paint. Squares are far cheaper than circles.
fn speckles(tile: Tile, r: Rect, base: Color) {
    for i in 0..9 {
        let h = noise(tile, 100 + i);
        let x = (h % 89) as f32 / 100.0;
        let y = ((h >> 8) % 91) as f32 / 100.0;
        let size = 0.03 + ((h >> 16) % 6) as f32 / 100.0;
        let tone = if h & (1 << 24) == 0 { 0.055 } else { -0.05 };
        fill(r, x, y, size * 1.5, size, shaded(base, tone));
    }
}

fn tuft(r: Rect, x: f32, y: f32, color: Color) {
    for lean in [-0.07, 0.0, 0.07] {
        line(r, (x, y), (x + lean, y - 0.13), 0.022, color);
    }
}

/// A conifer of three stacked tiers, lit from the left.
fn tree(r: Rect, x: f32, y: f32, size: f32) {
    fill(r, x - 0.1 * size, y + 0.34 * size, 0.55 * size, 0.1 * size, Color::new(0.0, 0.0, 0.0, 0.25));
    fill(r, x - 0.05 * size, y + 0.2 * size, 0.1 * size, 0.2 * size, Color::new(0.30, 0.17, 0.08, 1.0));
    let dark = Color::new(0.09, 0.24, 0.12, 1.0);
    let lit = Color::new(0.20, 0.38, 0.16, 1.0);
    for (tier, width) in [(0.0, 0.62), (1.0, 0.50), (2.0, 0.38)] {
        let foot = y + (0.24 - tier * 0.2) * size;
        let tip = foot - 0.34 * size;
        let half = width * size / 2.0;
        tri(r, (x - half, foot), (x + half, foot), (x, tip), dark);
        tri(r, (x - half, foot), (x - half * 0.1, foot - 0.04 * size), (x, tip), lit);
    }
}

fn peak(r: Rect, x: f32, foot: f32, half: f32, height: f32) {
    let tip = foot - height;
    tri(r, (x - half, foot), (x + half, foot), (x, tip), Color::new(0.36, 0.30, 0.28, 1.0));
    tri(r, (x - half, foot), (x, foot), (x, tip), Color::new(0.60, 0.53, 0.47, 1.0));
    // A ragged snow cap.
    let (cap, w) = (tip + height * 0.34, half * 0.34);
    tri(r, (x - w, cap), (x + w, cap), (x, tip), Color::new(0.93, 0.94, 0.96, 1.0));
    tri(r, (x - w, cap), (x - w * 0.2, cap + height * 0.12), (x, cap), Color::new(0.93, 0.94, 0.96, 1.0));
    tri(r, (x, cap), (x + w * 0.55, cap + height * 0.09), (x + w, cap), Color::new(0.80, 0.82, 0.88, 1.0));
}

/// A rounded rise with a sunlit left face.
fn hump(r: Rect, x: f32, foot: f32, base: Color) {
    let (dark, lit) = (shaded(base, -0.10), shaded(base, 0.07));
    let crest = [(x - 0.28, foot), (x - 0.16, foot - 0.14), (x, foot - 0.2), (x + 0.16, foot - 0.13), (x + 0.28, foot)];
    for pair in crest.windows(2) {
        tri(r, (x, foot), pair[0], pair[1], if pair[1].0 <= x { lit } else { dark });
    }
}

fn decorate(tile: Tile, r: Rect, kind: Terrain, base: Color, time: f32) {
    let jitter = (chance(tile, 1) - 0.5) * 0.14;
    let pick = noise(tile, 2) % 6;
    match kind {
        Terrain::Grass => {
            if pick < 3 {
                tuft(r, 0.3 + jitter, 0.42, shaded(base, 0.14));
                tuft(r, 0.68 - jitter, 0.80, shaded(base, -0.11));
            }
            if pick == 3 {
                for (x, y) in [(0.55, 0.32), (0.64, 0.40), (0.48, 0.43)] {
                    fill(r, x + jitter, y, 0.05, 0.05, Color::new(0.95, 0.88, 0.55, 1.0));
                }
            }
        }
        Terrain::Forest => {
            tree(r, 0.28 + jitter, 0.36, 0.72);
            tree(r, 0.74 + jitter * 0.5, 0.44, 0.62);
            tree(r, 0.48 - jitter, 0.60, 0.80);
        }
        Terrain::Mountain => {
            peak(r, 0.70 - jitter, 0.84, 0.28, 0.52);
            peak(r, 0.38 + jitter, 0.94, 0.38, 0.82);
        }
        Terrain::Hills => {
            hump(r, 0.36 + jitter, 0.52, base);
            hump(r, 0.64 - jitter, 0.84, base);
        }
        Terrain::Water => {
            // Crests drift to and fro, each tile out of step with its neighbours.
            let sway = (time * 1.3 + chance(tile, 3)  * std::f32::consts::TAU).sin() * 0.07;
            let foam = Color::new(0.55, 0.74, 0.86, 0.65);
            for (x, y) in [(0.14 + sway, 0.36 + jitter), (0.50 - sway, 0.74 + jitter * 0.5)] {
                line(r, (x, y), (x + 0.12, y - 0.07), 0.035, foam);
                line(r, (x + 0.12, y - 0.07), (x + 0.24, y), 0.035, foam);
                line(r, (x + 0.24, y), (x + 0.36, y - 0.03), 0.025, foam);
            }
        }
        Terrain::Swamp => {
            for (x, y) in [(0.28, 0.36), (0.68, 0.70)] {
                fill(r, x - 0.17 + jitter, y + 0.05, 0.34, 0.09, Color::new(0.15, 0.24, 0.23, 1.0));
                tuft(r, x + jitter, y + 0.08, Color::new(0.55, 0.57, 0.26, 1.0));
            }
        }
        Terrain::Sand => {
            let ripple = shaded(base, -0.10);
            for (x, y) in [(0.16, 0.34), (0.46, 0.72)] {
                line(r, (x + jitter, y), (x + 0.18 + jitter, y - 0.05), 0.022, ripple);
                line(r, (x + 0.18 + jitter, y - 0.05), (x + 0.36 + jitter, y), 0.022, ripple);
            }
        }
        Terrain::Snow => {
            for (x, y) in [(0.26, 0.66), (0.70, 0.28), (0.58, 0.80)] {
                fill(r, x + jitter, y, 0.06, 0.04, WHITE);
                fill(r, x + 0.04 + jitter, y + 0.04, 0.07, 0.02, Color::new(0.66, 0.74, 0.86, 1.0));
            }
        }
    }
}

/// Maps a point `along` a side and `depth` in from it to tile coordinates.
fn on_side(side: usize, along: f32, depth: f32) -> (f32, f32) {
    match side {
        0 => (along, depth),
        1 => (1.0 - depth, along),
        2 => (along, 1.0 - depth),
        _ => (depth, along),
    }
}

/// A strip along a side, between two depths.
fn band(r: Rect, side: usize, from: f32, to: f32, color: Color) {
    let (ax, ay) = on_side(side, 0.0, from);
    let (bx, by) = on_side(side, 1.0, to);
    fill(r, ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs(), color);
}

/// The neighbouring terrain feathering in: fading washes, then dabs that thin out with depth.
fn blend(map: &Map, tile: Tile, r: Rect, kind: Terrain) {
    for (side, other) in spill(map, tile).into_iter().enumerate() {
        let Some(other) = other else { continue };
        let paint = color(other);
        for (from, to, alpha) in [(0.0, 0.06, 0.70), (0.06, 0.12, 0.42), (0.12, 0.19, 0.20)] {
            band(r, side, from, to, Color { a: alpha, ..paint });
        }
        // Small tiles cannot show the finer grain, and there are many more of them.
        let (dabs, swell) = if r.w < 40.0 { (5, 1.3) } else { (12, 1.0) };
        for i in 0..dabs {
            let salt = 200 + (side * 12 + i) as u32;
            let along = (i as f32 + chance(tile, salt)) / dabs as f32;
            let reach = chance(tile, salt + 100).powi(2);
            let radius = (0.075 - reach * 0.045) * r.w * swell;
            let (x, y) = on_side(side, along.clamp(0.06, 0.94), 0.06 + reach * 0.26);
            let p = pt(r, x, y);
            draw_poly(p.x, p.y, 6, radius, along * 360.0, Color { a: 0.85 - reach * 0.4, ..paint });
        }
        if kind == Terrain::Water {
            let surf = Color::new(0.80, 0.90, 0.92, 0.5);
            line(r, on_side(side, 0.08, 0.30), on_side(side, 0.42, 0.34), 0.03, surf);
            line(r, on_side(side, 0.56, 0.33), on_side(side, 0.92, 0.29), 0.03, surf);
        }
    }
}

/// One explored tile of ground.
pub fn ground(map: &Map, tile: Tile, r: Rect, time: f32) {
    let Some(kind) = map.terrain(tile) else { return };
    let base = shaded(color(kind), (chance(tile, 0) - 0.5) * 0.028);
    // A pixel of overlap hides seams at fractional positions.
    draw_rectangle(r.x, r.y, r.w + 1.0, r.h + 1.0, base);
    speckles(tile, r, base);
    blend(map, tile, r, kind);
    decorate(tile, r, kind, base, time);
}

/// A road runs from the tile centre half way to each neighbouring road.
pub fn road(map: &Map, tile: Tile, r: Rect) {
    if !map.has_road(tile) {
        return;
    }
    let mut arms = Vec::new();
    for n in tile.neighbors() {
        let diagonal = n.x != tile.x && n.y != tile.y;
        // Skip a diagonal link when the road already turns the corner.
        let cornered = diagonal && (map.has_road(Tile::new(n.x, tile.y)) || map.has_road(Tile::new(tile.x, n.y)));
        if map.has_road(n) && !cornered {
            let (dx, dy) = ((n.x - tile.x) as f32, (n.y - tile.y) as f32);
            arms.push((0.5 + dx * 0.5, 0.5 + dy * 0.5));
        }
    }
    let edge = Color::new(0.42, 0.30, 0.17, 0.85);
    let earth = Color::new(0.71, 0.56, 0.35, 1.0);
    for (width, paint) in [(0.25, edge), (0.17, earth)] {
        for &end in &arms {
            line(r, (0.5, 0.5), end, width, paint);
        }
        let c = pt(r, 0.5, 0.5);
        draw_circle(c.x, c.y, width * 0.55 * r.w, paint);
    }
    for i in 0..3 {
        let h = noise(tile, 300 + i);
        let (x, y) = (0.43 + (h % 12) as f32 / 100.0, 0.43 + ((h >> 8) % 12) as f32 / 100.0);
        fill(r, x, y, 0.04, 0.03, edge);
    }
}

/// Shade along the edges of explored land that borders the unknown.
pub fn fog_vignette(map: &Map, tile: Tile, r: Rect, explored: impl Fn(Tile) -> bool) {
    const BANDS: usize = 9;
    const DEPTH: f32 = 0.63;
    let step = DEPTH / BANDS as f32;
    for (side, hidden) in fog_sides(map, tile, explored).into_iter().enumerate() {
        if !hidden {
            continue;
        }
        for i in 0..BANDS {
            // Fully dark at the border so that it joins the fog without a seam.
            let alpha = (1.0 - i as f32 / BANDS as f32).powf(1.7);
            band(r, side, i as f32 * step, (i + 1) as f32 * step, Color { a: alpha, ..UNKNOWN });
        }
    }
}

const UNKNOWN: Color = Color::new(0.075, 0.052, 0.040, 1.0);

/// Land the viewer has never seen: the bare dark of an unfinished chart.
pub fn fog(tile: Tile, r: Rect) {
    draw_rectangle(r.x, r.y, r.w + 1.0, r.h + 1.0, UNKNOWN);
    for i in 0..2 {
        let h = noise(tile, 400 + i);
        if h.is_multiple_of(3) {
            let (x, y) = (((h >> 8) % 90) as f32 / 100.0, ((h >> 16) % 90) as f32 / 100.0);
            fill(r, x, y, 0.045, 0.045, Color::new(0.20, 0.15, 0.10, 1.0));
        }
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

    #[test]
    fn fog_borders_only_unexplored_tiles_on_the_map() {
        let map = Map::filled(3, 3, Terrain::Grass);
        let explored = |t: Tile| t.x < 1 || t == Tile::new(0, 0);
        assert_eq!(fog_sides(&map, Tile::new(0, 0), explored), [false, true, false, false]);
        assert_eq!(fog_sides(&map, Tile::new(0, 1), |_| true), [false; 4]);
    }
}
