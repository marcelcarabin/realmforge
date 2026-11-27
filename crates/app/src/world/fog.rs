//! Unexplored land: a dark wash of ink on parchment with a soft, grainy edge.
//!
//! The whole map's fog is one texture with eight texels per tile (two art pixels each),
//! rebuilt only when more has been explored.

use macroquad::prelude::*;
use realm_adventure::World;
use realm_core::{PlayerId, Tile};

const TEXELS: i32 = 8;
/// How far the wash reaches into explored land, in tiles.
const FEATHER: f32 = 0.75;
/// The middle tone of the unexplored parchment.
pub const PAPER: Color = Color::new(0.215, 0.155, 0.118, 1.0);

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    (super::terrain::noise(Tile::new(x, y), 900 + salt) >> 8) as f32 / 16_777_216.0
}

/// Smooth noise in 0..1 with blobs `cell` texels across.
fn blotch(x: i32, y: i32, cell: i32, salt: u32) -> f32 {
    let (gx, gy) = (x.div_euclid(cell), y.div_euclid(cell));
    let ease = |v: i32| {
        let t = v.rem_euclid(cell) as f32 / cell as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let (tx, ty) = (ease(x), ease(y));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(hash(gx, gy, salt), hash(gx + 1, gy, salt), tx),
        mix(hash(gx, gy + 1, salt), hash(gx + 1, gy + 1, salt), tx),
        ty,
    )
}

/// How the paper's tone at a texel differs from [`PAPER`].
fn grain(x: i32, y: i32) -> f32 {
    let wash = blotch(x, y, 37, 1) * 0.6 + blotch(x, y, 11, 2) * 0.4;
    // Stepped, so that the wash looks like pixel art rather than a gradient.
    let mut tone = ((wash - 0.5) * 9.0).round() * 0.011;
    // Short fibres lying across the sheet, and a few flecks.
    if hash(x.div_euclid(3), y, 3) > 0.975 {
        tone += 0.030;
    }
    let fleck = hash(x, y, 4);
    if fleck > 0.985 {
        tone -= 0.045;
    } else if fleck < 0.008 {
        tone += 0.055;
    }
    tone
}

/// How much of the wash covers texel `(x, y)`: all of it over unknown tiles, fading to
/// nothing a little way into explored ones. `hidden` says whether a tile is unknown.
pub fn cover(hidden: impl Fn(i32, i32) -> bool, x: i32, y: i32) -> f32 {
    let (tx, ty) = (x.div_euclid(TEXELS), y.div_euclid(TEXELS));
    if hidden(tx, ty) {
        return 1.0;
    }
    let (px, py) = ((x as f32 + 0.5) / TEXELS as f32, (y as f32 + 0.5) / TEXELS as f32);
    let mut nearest = f32::MAX;
    for ny in ty - 1..=ty + 1 {
        for nx in tx - 1..=tx + 1 {
            if hidden(nx, ny) {
                let dx = (nx as f32 - px).max(px - (nx + 1) as f32).max(0.0);
                let dy = (ny as f32 - py).max(py - (ny + 1) as f32).max(0.0);
                nearest = nearest.min((dx * dx + dy * dy).sqrt());
            }
        }
    }
    (1.0 - nearest / FEATHER).clamp(0.0, 1.0)
}

/// The cover with a ragged, stepped edge.
fn ragged(raw: f32, x: i32, y: i32) -> f32 {
    if raw <= 0.0 || raw >= 1.0 {
        return raw;
    }
    let shaken = raw + (blotch(x, y, 3, 5) - 0.5) * 0.55;
    ((shaken * 5.0).round() / 5.0).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    viewer: PlayerId,
    explored: usize,
    width: u32,
    height: u32,
}

#[derive(Default)]
pub struct FogLayer {
    cache: Option<(Key, Texture2D)>,
}

impl FogLayer {
    fn build(world: &World, viewer: PlayerId) -> Option<Texture2D> {
        let (width, height) = (world.map.width as i32, world.map.height as i32);
        let wide = u16::try_from(width * TEXELS).ok()?;
        let high = u16::try_from(height * TEXELS).ok()?;
        // The rim of the map is not fog.
        let hidden = |x: i32, y: i32| {
            let tile = Tile::new(x, y);
            world.map.contains(tile) && !world.visible(viewer, tile)
        };
        let mut bytes = Vec::with_capacity(usize::from(wide) * usize::from(high) * 4);
        for y in 0..i32::from(high) {
            for x in 0..i32::from(wide) {
                let alpha = ragged(cover(hidden, x, y), x, y);
                let tone = if alpha > 0.0 { grain(x, y) } else { 0.0 };
                let channel = |v: f32| ((v + tone).clamp(0.0, 1.0) * 255.0) as u8;
                bytes.extend([
                    channel(PAPER.r),
                    channel(PAPER.g),
                    channel(PAPER.b),
                    (alpha * 255.0) as u8,
                ]);
            }
        }
        let texture = Texture2D::from_rgba8(wide, high, &bytes);
        texture.set_filter(FilterMode::Nearest);
        Some(texture)
    }

    /// Lays the fog over a map whose first tile starts at `origin`, with `px` pixels a tile.
    pub fn draw(&mut self, world: &World, origin: Vec2, px: f32) {
        let viewer = world.current_player;
        let (width, height) = (world.map.width, world.map.height);
        let explored = (0..height as i32)
            .flat_map(|y| (0..width as i32).map(move |x| Tile::new(x, y)))
            .filter(|&t| world.visible(viewer, t))
            .count();
        let key = Key { viewer, explored, width, height };
        if self.cache.as_ref().is_none_or(|(old, _)| *old != key) {
            self.cache = Self::build(world, viewer).map(|texture| (key, texture));
        }
        if let Some((_, texture)) = &self.cache {
            let size = vec2(width as f32 * px, height as f32 * px);
            let params = DrawTextureParams { dest_size: Some(size), ..Default::default() };
            draw_texture_ex(texture, origin.x, origin.y, WHITE, params);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tiles_are_fully_covered_and_far_ground_is_clear() {
        let hidden = |x: i32, _: i32| x >= 3;
        assert_eq!(cover(hidden, 3 * TEXELS, 4), 1.0);
        assert_eq!(cover(hidden, 0, 4), 0.0);
        assert_eq!(cover(|_, _| false, 5, 5), 0.0);
    }

    #[test]
    fn the_wash_thins_with_distance_from_the_unknown() {
        let hidden = |x: i32, _: i32| x >= 3;
        let row: Vec<f32> = (2 * TEXELS..3 * TEXELS).map(|x| cover(hidden, x, 4)).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
        assert!(row[TEXELS as usize - 1] > 0.8);
        assert!(row[0] < 0.2);
    }

    #[test]
    fn corners_round_off() {
        // Only the diagonal neighbour is unknown: the shared corner is covered, edges are not.
        let hidden = |x: i32, y: i32| x == 1 && y == 1;
        assert!(cover(hidden, TEXELS - 1, TEXELS - 1) > 0.7);
        assert_eq!(cover(hidden, TEXELS - 1, 0), 0.0);
    }

    #[test]
    fn dither_keeps_the_extremes() {
        for x in 0..50 {
            assert_eq!(ragged(0.0, x, 3), 0.0);
            assert_eq!(ragged(1.0, x, 3), 1.0);
            assert!((0.0..=1.0).contains(&ragged(0.5, x, 3)));
        }
    }
}
