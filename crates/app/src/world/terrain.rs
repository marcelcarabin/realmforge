//! The ground of the adventure map: one continuous painted surface.
//!
//! Each tile is a fine grid of cells. At every grid point each kind of ground has a weight that
//! depends only on the map position, and the layers are painted so that they add up to that
//! blend: borders wander and feather into each other instead of following tile edges. Textures are sampled by map position, so neighbouring
//! tiles continue each other. Roads are one more such layer. All variation comes from the map
//! position, so the picture never flickers.

use crate::art::{terrain_key, Art};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use realm_adventure::{Map, Terrain};
use realm_core::Tile;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Grid cells along one side of a tile.
const CELLS: usize = 8;
const POINTS: usize = (CELLS + 1) * (CELLS + 1);
/// Tiles covered by one repeat of a texture, and by one repeat of the second, fainter copy
/// that hides the first one's pattern.
const REPEAT: i32 = 3;
const SECOND_REPEAT: i32 = 5;
/// How abruptly one kind of ground gives way to the next; 1 would blend over a whole tile.
const SHARPNESS: i32 = 4;
/// Road half-width, in tiles.
const ROAD_HALF: f32 = 0.15;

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

/// A fixed number in 0..1 for a tile.
pub fn unit_noise(tile: Tile, salt: u32) -> f32 {
    (noise(tile, salt) >> 8) as f32 / 16_777_216.0
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    ease((x - from) / (to - from))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth noise in 0..1 over the plane, with blobs about one unit across.
pub fn value_noise(at: Vec2, salt: u32) -> f32 {
    let cell = at.floor();
    let (tx, ty) = (ease(at.x - cell.x), ease(at.y - cell.y));
    let corner = |dx, dy| unit_noise(Tile::new(cell.x as i32 + dx, cell.y as i32 + dy), salt);
    lerp(
        lerp(corner(0, 0), corner(1, 0), tx),
        lerp(corner(0, 1), corner(1, 1), tx),
        ty,
    )
}

/// `at` pushed about by two octaves of noise, by at most `reach` tiles either way.
fn warped(at: Vec2, reach: f32) -> Vec2 {
    let push = |salt| {
        let coarse = value_noise(at * 1.9, salt) - 0.5;
        let fine = value_noise(at * 4.7, salt + 1) - 0.5;
        (coarse * 1.4 + fine * 0.6) * reach
    };
    at + vec2(push(31), push(41))
}

/// Higher ranks are painted over lower ones at a border.
pub fn rank(terrain: Terrain) -> u8 {
    match terrain {
        Terrain::Water => 0,
        Terrain::Swamp => 1,
        Terrain::Sand => 2,
        Terrain::Grass => 3,
        Terrain::Forest => 4,
        Terrain::Hills => 5,
        Terrain::Mountain => 6,
        Terrain::Snow => 7,
        // Underground kinds only ever meet each other.
        Terrain::CaveFloor => 8,
        Terrain::Fungus => 9,
        Terrain::Rock => 10,
    }
}

/// How many kinds of ground there are.
const KINDS: usize = BY_RANK.len();

const BY_RANK: [Terrain; 11] = [
    Terrain::Water,
    Terrain::Swamp,
    Terrain::Sand,
    Terrain::Grass,
    Terrain::Forest,
    Terrain::Hills,
    Terrain::Mountain,
    Terrain::Snow,
    Terrain::CaveFloor,
    Terrain::Fungus,
    Terrain::Rock,
];

/// The colour a terrain shows from far away: the minimap, and the ground where its texture
/// is missing.
pub fn color(terrain: Terrain) -> Color {
    let rgb = |r, g, b| Color::from_rgba(r, g, b, 255);
    match terrain {
        Terrain::Grass => rgb(98, 130, 52),
        Terrain::Forest => rgb(58, 84, 40),
        Terrain::Hills => rgb(130, 118, 66),
        Terrain::Sand => rgb(196, 166, 108),
        Terrain::Snow => rgb(212, 224, 232),
        Terrain::Swamp => rgb(70, 76, 56),
        Terrain::Water => rgb(40, 98, 128),
        Terrain::Mountain => rgb(108, 100, 92),
        Terrain::CaveFloor => rgb(104, 90, 78),
        Terrain::Fungus => rgb(54, 104, 104),
        Terrain::Rock => rgb(34, 28, 30),
    }
}

/// The kind at a tile, taking the nearest tile's for positions off the layer whose grid
/// rows are `rows`.
fn kind_near(map: &Map, rows: &Range<i32>, x: i32, y: i32) -> Terrain {
    let tile = Tile::new(
        x.clamp(0, map.width as i32 - 1),
        y.clamp(rows.start, rows.end - 1),
    );
    map.terrain(tile).unwrap_or(Terrain::Grass)
}

/// Each kind's share of the ground at map point `at`, indexed by rank and summing to one:
/// tile centres are pure, and kinds hand over to each other between them.
fn blend(map: &Map, rows: &Range<i32>, at: Vec2) -> [f32; KINDS] {
    let from = at - vec2(0.5, 0.5);
    let cell = from.floor();
    let (tx, ty) = (from.x - cell.x, from.y - cell.y);
    let mut shares = [0.0f32; KINDS];
    for (dx, dy, share) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let kind = kind_near(map, rows, cell.x as i32 + dx, cell.y as i32 + dy);
        shares[usize::from(rank(kind))] += share;
    }
    let sharp = shares.map(|share| share.powi(SHARPNESS));
    let total: f32 = sharp.iter().sum();
    sharp.map(|share| share / total.max(f32::EPSILON))
}

/// The opacity for painting the layer of rank `level` over those below it, so that all of
/// them together show the blend `shares`.
fn opacity(shares: &[f32; KINDS], level: usize) -> f32 {
    let so_far: f32 = shares[..=level].iter().sum();
    if so_far > 0.0 { shares[level] / so_far } else { 0.0 }
}

// --- Roads -----------------------------------------------------------------------------------

/// The road's centre lines touching `tile`'s neighbourhood, in map coordinates. Neighbouring
/// road tiles join; a diagonal join is left out where two straight ones already make it.
pub fn road_segments(map: &Map, tile: Tile) -> Vec<(Vec2, Vec2)> {
    let centre = |t: Tile| vec2(t.x as f32 + 0.5, t.y as f32 + 0.5);
    let road = |x, y| {
        let t = Tile::new(x, y);
        map.contains(t) && map.has_road(t)
    };
    let mut segments = Vec::new();
    for y in tile.y - 1..=tile.y + 1 {
        for x in tile.x - 1..=tile.x + 1 {
            if !road(x, y) {
                continue;
            }
            let from = centre(Tile::new(x, y));
            let mut joined = false;
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let diagonal = dx != 0 && dy != 0;
                if road(x + dx, y + dy) && !(diagonal && (road(x + dx, y) || road(x, y + dy))) {
                    segments.push((from, centre(Tile::new(x + dx, y + dy))));
                    joined = true;
                }
            }
            let alone = !joined
                && !(-1..=1).any(|dy| (-1..=1).any(|dx| (dx, dy) != (0, 0) && road(x + dx, y + dy)));
            if alone {
                segments.push((from, from));
            }
        }
    }
    segments
}

fn distance_to(at: Vec2, (a, b): (Vec2, Vec2)) -> f32 {
    let along = b - a;
    let length = along.length_squared();
    let t = if length > 0.0 { ((at - a).dot(along) / length).clamp(0.0, 1.0) } else { 0.0 };
    at.distance(a + along * t)
}

// --- Drawing ---------------------------------------------------------------------------------

/// What painting a tile takes that never changes while the map stays the same.
struct Ground {
    /// Map position of every grid point.
    at: [Vec2; POINTS],
    /// Each grid point's blend of kinds, sampled a little off its place for ragged borders.
    shares: [[f32; KINDS]; POINTS],
    /// The slow changes of light, see [`daylight`].
    light: [Color; POINTS],
    /// How strongly each grid point is verge and road, if a road comes near.
    road: Option<([f32; POINTS], [f32; POINTS])>,
}

impl Ground {
    fn new(map: &Map, tile: Tile) -> Ground {
        let at: [Vec2; POINTS] = std::array::from_fn(|i| {
            let (x, y) = grid(i);
            vec2(tile.x as f32 + x as f32 / CELLS as f32, tile.y as f32 + y as f32 / CELLS as f32)
        });
        let rows = map.layer_rows(map.layer_of(tile));
        Ground {
            at,
            shares: std::array::from_fn(|i| blend(map, &rows, warped(at[i], 0.26))),
            light: std::array::from_fn(|i| daylight(at[i])),
            road: road_cover(map, tile, &at),
        }
    }
}

/// The ground of tiles already worked out. Start a new one for another map.
#[derive(Default)]
pub struct GroundCache(HashMap<Tile, Rc<Ground>>);

/// A tile ready to paint.
struct Patch {
    tile: Tile,
    rect: Rect,
    ground: Rc<Ground>,
}

fn grid(i: usize) -> (usize, usize) {
    (i % (CELLS + 1), i / (CELLS + 1))
}

impl Patch {
    /// Draws one layer over the tile. `colour` gives each grid point's colour; with a
    /// texture, `repeat` is how many tiles it spans.
    fn paint(&self, texture: Option<&Texture2D>, repeat: i32, colour: impl Fn(usize) -> Color) {
        let span = repeat as f32;
        let start = vec2(self.tile.x.rem_euclid(repeat) as f32, self.tile.y.rem_euclid(repeat) as f32);
        let vertices = (0..POINTS)
            .map(|i| {
                let (x, y) = grid(i);
                let step = vec2(x as f32, y as f32) / CELLS as f32;
                let p = self.rect.point() + step * self.rect.size();
                let uv = (start + step) / span;
                Vertex::new(p.x, p.y, 0.0, uv.x, uv.y, colour(i))
            })
            .collect();
        let row = (CELLS + 1) as u16;
        let indices = (0..CELLS as u16)
            .flat_map(|y| {
                (0..CELLS as u16).flat_map(move |x| {
                    let i = y * row + x;
                    [i, i + 1, i + row + 1, i, i + row + 1, i + row]
                })
            })
            .collect();
        draw_mesh(&Mesh { vertices, indices, texture: texture.cloned() });
    }
}

/// How a kind of ground is painted.
struct Paint {
    /// Its texture's key; without one it is flat mottled colour.
    texture: Option<&'static str>,
    /// Multiplied into the texture, to keep the ground quieter than what stands on it.
    tint: Color,
    /// How strongly the texture shows over the flat colour, 0..1.
    strength: f32,
}

fn paint_of(kind: Terrain) -> Paint {
    let rgb = |r, g, b| Color::new(r, g, b, 1.0);
    let tint = match kind {
        // Deep, quiet greens: treasure and buildings must read against the grass.
        Terrain::Grass => rgb(0.52, 0.60, 0.80),
        Terrain::Hills => rgb(0.62, 0.65, 0.60),
        Terrain::Sand => rgb(0.80, 0.78, 0.76),
        Terrain::Snow => rgb(0.92, 0.93, 0.95),
        // Solid rock sits well back, so that the open floor reads at a glance.
        Terrain::Rock => rgb(0.50, 0.48, 0.55),
        _ => WHITE,
    };
    // The mountain painting is squared paving, which reads as a road: bare rock is
    // mottled colour instead.
    let texture = (kind != Terrain::Mountain).then(|| terrain_key(kind));
    // The bog's painting has round pools that line up into a grid when repeated: it is
    // laid thinly, so that the mottling underneath breaks the pattern.
    // The bedrock's painting repeats just as plainly.
    let strength = match kind {
        Terrain::Swamp => 0.55,
        Terrain::Rock => 0.40,
        _ => 1.0,
    };
    Paint { texture, tint, strength }
}

fn times(a: Color, b: Color) -> Color {
    Color::new(a.r * b.r, a.g * b.g, a.b * b.b, a.a)
}

/// Slow changes of light across the land, which also hide the textures' repeats.
fn daylight(at: Vec2) -> Color {
    let broad = value_noise(at * 0.31, 51);
    let fine = value_noise(at * 1.1, 52);
    let light = 0.86 + broad * 0.13 + fine * 0.05;
    let warm = value_noise(at * 0.23, 53) - 0.5;
    Color::new(
        (light + warm * 0.07).min(1.0),
        light.min(1.0),
        (light - warm * 0.07).min(1.0),
        1.0,
    )
}

/// Without a texture the ground is its flat colour, mottled finely enough to read as paint.
fn mottled(base: Color, at: Vec2, light: Color) -> Color {
    let tone = (value_noise(at * 2.3, 54) - 0.5) * 0.12 + (value_noise(at * 6.5, 55) - 0.5) * 0.10;
    Color::new(
        (base.r * light.r + tone * base.r).clamp(0.0, 1.0),
        (base.g * light.g + tone * base.g).clamp(0.0, 1.0),
        (base.b * light.b + tone * base.b).clamp(0.0, 1.0),
        1.0,
    )
}

fn faded(colour: Color, alpha: f32) -> Color {
    Color { a: alpha, ..colour }
}

/// Paints every patch's share of one kind of ground. `alpha` gives the layer's opacity at
/// each of a patch's grid points; patches where it is nowhere visible are skipped.
fn layer(
    art: &Art,
    paint: Paint,
    fallback: Color,
    patches: &[&Patch],
    alphas: &[[f32; POINTS]],
) {
    let texture: Option<&Texture2D> = paint.texture.and_then(|key| art.texture(key)).map(|s| &**s);
    if texture.is_some() && paint.strength < 1.0 {
        for (patch, alpha) in patches.iter().zip(alphas) {
            patch.paint(None, 1, |i| faded(mottled(fallback, patch.ground.at[i], patch.ground.light[i]), alpha[i]));
        }
    }
    for (patch, alpha) in patches.iter().zip(alphas) {
        patch.paint(texture, REPEAT, |i| {
            let light = patch.ground.light[i];
            let colour = match texture {
                Some(_) => times(light, paint.tint),
                None => mottled(fallback, patch.ground.at[i], light),
            };
            let strength = if texture.is_some() { paint.strength } else { 1.0 };
            faded(colour, alpha[i] * strength)
        });
    }
    // A second copy at another size, fading in and out, so the repeat cannot be picked out.
    if texture.is_some() {
        for (patch, alpha) in patches.iter().zip(alphas) {
            patch.paint(texture, SECOND_REPEAT, |i| {
                let share = smoothstep(0.35, 0.70, value_noise(patch.ground.at[i] * 0.62, 56)) * 0.62;
                faded(times(patch.ground.light[i], paint.tint), alpha[i] * share * paint.strength)
            });
        }
    }
}

/// A little gravel and tuft borrowed from the hills painting, greyed, over bare rock.
fn grain(art: &Art, patches: &[&Patch], alphas: &[[f32; POINTS]]) {
    let Some(texture) = art.texture("hills") else { return };
    for (patch, alpha) in patches.iter().zip(alphas) {
        patch.paint(Some(texture), REPEAT, |i| {
            faded(times(patch.ground.light[i], Color::new(0.42, 0.50, 0.62, 1.0)), alpha[i] * 0.34)
        });
    }
}

/// The foot of a cavern wall: shade on the floor just short of the rock and a thin lit
/// edge where the rock begins, so that what can be walked is plain at any zoom.
fn ledges(patches: &[Patch]) {
    let rock = usize::from(rank(Terrain::Rock));
    let walled: Vec<&Patch> = patches
        .iter()
        .filter(|p| p.ground.shares.iter().any(|s| s[rock] > 0.02 && s[rock] < 0.98))
        .collect();
    for patch in &walled {
        patch.paint(None, 1, |i| {
            let share = patch.ground.shares[i][rock];
            let shade = if share < 0.5 { smoothstep(0.02, 0.45, share) } else { 0.0 };
            Color::new(0.0, 0.0, 0.0, shade * 0.62)
        });
    }
    for patch in &walled {
        patch.paint(None, 1, |i| {
            let share = patch.ground.shares[i][rock];
            let lit = (1.0 - (share - 0.62).abs() / 0.2).max(0.0);
            Color::new(0.86, 0.66, 0.46, lit * 0.38)
        });
    }
}

/// Moving glints on open water, and a broken line of surf along its shores.
fn shimmer(patches: &[&Patch], time: f32) {
    for patch in patches {
        patch.paint(None, 1, |i| {
            let p = patch.ground.at[i];
            let drift = value_noise(p * 1.3 + vec2(time * 0.12, time * 0.05), 57) * 5.0;
            let wave = (p.x * 4.3 + p.y * 1.7 + time * 1.1 + drift).sin()
                * (p.y * 6.1 - time * 0.8 + drift * 1.6).sin();
            let glint = wave.max(0.0).powi(3) * 0.17;
            let land = 1.0 - patch.ground.shares[i][usize::from(rank(Terrain::Water))];
            let swell = 0.07 * (time * 1.7 + drift).sin();
            let broken = value_noise(p * 5.0 + vec2(time * 0.4, 0.0), 58);
            let surf = (1.0 - ((land - 0.22 - swell).abs() / 0.16)).max(0.0) * (0.05 + 0.42 * broken * broken);
            Color::new(0.86, 0.96, 1.0, (glint + surf).min(0.55))
        });
    }
}

/// Paints the ground, with its roads, of every tile in `tiles`, each given with where it goes
/// on screen.
///
/// Drawn one kind at a time over all tiles, so that each texture is bound only once.
pub fn ground(art: &Art, cache: &mut GroundCache, map: &Map, tiles: &[(Tile, Rect)], time: f32) {
    let patches: Vec<Patch> = tiles
        .iter()
        .filter(|(t, _)| map.contains(*t))
        .map(|&(tile, rect)| {
            let ground = cache.0.entry(tile).or_insert_with(|| Rc::new(Ground::new(map, tile))).clone();
            Patch { tile, rect, ground }
        })
        .collect();
    // The lowest kind showing anywhere on a tile is its floor, painted solid so that
    // nothing ever shows through between the layers.
    let floors: Vec<usize> = patches
        .iter()
        .map(|p| (0..KINDS).find(|&k| p.ground.shares.iter().any(|s| s[k] > 0.004)).unwrap_or(0))
        .collect();
    for (level, kind) in BY_RANK.into_iter().enumerate() {
        let mut shown = Vec::new();
        let mut alphas = Vec::new();
        for (patch, &floor) in patches.iter().zip(&floors) {
            let alpha: [f32; POINTS] = if level == floor {
                [1.0; POINTS]
            } else {
                std::array::from_fn(|i| opacity(&patch.ground.shares[i], level))
            };
            if level >= floor && alpha.iter().any(|a| *a > 0.004) {
                shown.push(patch);
                alphas.push(alpha);
            }
        }
        layer(art, paint_of(kind), color(kind), &shown, &alphas);
        if kind == Terrain::Mountain {
            grain(art, &shown, &alphas);
        }
        if kind == Terrain::Water {
            shimmer(&shown, time);
        }
        if kind == Terrain::Rock {
            ledges(&patches);
        }
    }
    roads(art, &patches);
}

/// The opacity of verge and road at each grid point of `tile`, if a road comes near.
fn road_cover(map: &Map, tile: Tile, at: &[Vec2; POINTS]) -> Option<([f32; POINTS], [f32; POINTS])> {
    let segments = road_segments(map, tile);
    if segments.is_empty() {
        return None;
    }
    let distance: [f32; POINTS] = std::array::from_fn(|i| {
        let p = warped(at[i], 0.10);
        segments.iter().map(|&s| distance_to(p, s)).fold(f32::MAX, f32::min)
    });
    if distance.iter().all(|d| *d > ROAD_HALF + 0.14) {
        return None;
    }
    Some((
        distance.map(|d| (1.0 - smoothstep(ROAD_HALF - 0.02, ROAD_HALF + 0.12, d)) * 0.55),
        distance.map(|d| 1.0 - smoothstep(ROAD_HALF - 0.05, ROAD_HALF + 0.045, d)),
    ))
}

fn roads(art: &Art, patches: &[Patch]) {
    let mut shown = Vec::new();
    let mut tracks = Vec::new();
    for patch in patches {
        if let Some((verge, track)) = &patch.ground.road {
            // Trodden, darker earth along both edges.
            patch.paint(None, 1, |i| Color::new(0.20, 0.13, 0.06, verge[i]));
            shown.push(patch);
            tracks.push(*track);
        }
    }
    let paint = Paint { texture: Some("road"), tint: Color::new(0.90, 0.88, 0.86, 1.0), strength: 1.0 };
    layer(art, paint, Color::new(0.60, 0.47, 0.28, 1.0), &shown, &tracks);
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
    fn every_ground_but_bare_rock_has_its_painting() {
        for kind in BY_RANK {
            let expected = (kind != Terrain::Mountain).then(|| terrain_key(kind));
            assert_eq!(paint_of(kind).texture, expected);
        }
    }

    #[test]
    fn smooth_noise_has_no_jumps() {
        let mut last = value_noise(vec2(0.0, 0.3), 1);
        for step in 1..400 {
            let next = value_noise(vec2(step as f32 * 0.01, 0.3), 1);
            assert!((next - last).abs() < 0.05 && (0.0..=1.0).contains(&next));
            last = next;
        }
    }

    #[test]
    fn every_kind_has_its_own_rank_in_painting_order() {
        for (i, kind) in BY_RANK.into_iter().enumerate() {
            assert_eq!(usize::from(rank(kind)), i);
        }
    }

    #[test]
    fn ground_is_pure_at_tile_centres_and_shared_half_way_between() {
        let mut map = Map::filled(2, 1, Terrain::Water);
        map.set_terrain(Tile::new(1, 0), Terrain::Grass);
        let (water, grass) = (usize::from(rank(Terrain::Water)), usize::from(rank(Terrain::Grass)));
        assert_eq!(blend(&map, &(0..1), vec2(0.5, 0.5))[water], 1.0);
        assert_eq!(blend(&map, &(0..1), vec2(1.5, 0.5))[grass], 1.0);
        let between = blend(&map, &(0..1), vec2(1.0, 0.5));
        assert_eq!((between[water], between[grass]), (0.5, 0.5));
    }

    #[test]
    fn painting_the_layers_in_order_gives_back_the_blend() {
        let mut shares = [0.0f32; KINDS];
        (shares[0], shares[2], shares[4]) = (0.2, 0.5, 0.3);
        let mut seen = [0.0f32; KINDS];
        for level in 0..KINDS {
            let a = opacity(&shares, level);
            seen.iter_mut().for_each(|s| *s *= 1.0 - a);
            seen[level] += a;
        }
        for (got, want) in seen.iter().zip(shares) {
            assert!((got - want).abs() < 1e-5, "{seen:?}");
        }
    }

    fn roads_at(tiles: &[(i32, i32)]) -> Map {
        let mut map = Map::filled(5, 5, Terrain::Grass);
        for &(x, y) in tiles {
            map.set_road(Tile::new(x, y), true);
        }
        map
    }

    #[test]
    fn neighbouring_road_tiles_join_straight_or_diagonally() {
        let straight = road_segments(&roads_at(&[(1, 2), (2, 2)]), Tile::new(2, 2));
        assert_eq!(straight, [(vec2(1.5, 2.5), vec2(2.5, 2.5))]);
        let diagonal = road_segments(&roads_at(&[(1, 1), (2, 2)]), Tile::new(1, 1));
        assert_eq!(diagonal, [(vec2(1.5, 1.5), vec2(2.5, 2.5))]);
    }

    #[test]
    fn a_turned_corner_has_no_diagonal_shortcut_and_a_lone_tile_is_a_dot() {
        let corner = road_segments(&roads_at(&[(1, 1), (1, 2), (2, 2)]), Tile::new(1, 1));
        assert_eq!(corner.len(), 2);
        let lone = road_segments(&roads_at(&[(3, 3)]), Tile::new(3, 3));
        assert_eq!(lone, [(vec2(3.5, 3.5), vec2(3.5, 3.5))]);
        assert_eq!(distance_to(vec2(3.5, 4.0), lone[0]), 0.5);
    }
}
