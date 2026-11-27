//! Unexplored land: a dark painted mist with a soft, drifting edge.
//!
//! The whole map's mist is one smooth-filtered texture with a dozen texels per tile, rebuilt
//! only when more has been explored.

use super::terrain::value_noise;
use macroquad::prelude::*;
use realm_adventure::World;
use realm_core::{PlayerId, Tile};

const TEXELS: i32 = 12;
/// How far the mist reaches into explored land, in tiles.
const FEATHER: f32 = 0.72;
/// The middle tone of the mist.
pub const MIST: Color = Color::new(0.060, 0.062, 0.092, 1.0);

/// The colour of the mist at a map point: slow billows, lighter wisps.
fn tone(at: Vec2) -> [f32; 3] {
    let billow = value_noise(at * 0.55, 901) * 0.65 + value_noise(at * 1.45, 902) * 0.35 - 0.5;
    let wisp = (value_noise(vec2(at.x * 0.9, at.y * 2.6), 903) - 0.55).max(0.0);
    let lift = billow * 0.075 + wisp * 0.10;
    [MIST.r + lift * 0.86, MIST.g + lift * 0.90, MIST.b + lift * 1.15]
}

/// How much of the mist covers map point `at`: all of it over unknown tiles, fading to
/// nothing a little way into explored ones. `hidden` says whether a tile is unknown.
pub fn cover(hidden: impl Fn(i32, i32) -> bool, at: Vec2) -> f32 {
    let (tx, ty) = (at.x.floor() as i32, at.y.floor() as i32);
    if hidden(tx, ty) {
        return 1.0;
    }
    let mut nearest = f32::MAX;
    for ny in ty - 1..=ty + 1 {
        for nx in tx - 1..=tx + 1 {
            if hidden(nx, ny) {
                let dx = (nx as f32 - at.x).max(at.x - (nx + 1) as f32).max(0.0);
                let dy = (ny as f32 - at.y).max(at.y - (ny + 1) as f32).max(0.0);
                nearest = nearest.min((dx * dx + dy * dy).sqrt());
            }
        }
    }
    (1.0 - nearest / FEATHER).clamp(0.0, 1.0)
}

/// The cover with a billowing edge.
fn billowed(raw: f32, at: Vec2) -> f32 {
    if raw <= 0.0 || raw >= 1.0 {
        return raw;
    }
    let curl = (value_noise(at * 3.1, 905) - 0.5) * 0.55 + (value_noise(at * 7.3, 906) - 0.5) * 0.25;
    let shaken = (raw + curl * (raw * (1.0 - raw) * 4.0)).clamp(0.0, 1.0);
    shaken * shaken * (3.0 - 2.0 * shaken)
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
        // The rim of the map is not mist.
        let hidden = |x: i32, y: i32| {
            let tile = Tile::new(x, y);
            world.map.contains(tile) && !world.visible(viewer, tile)
        };
        let mut bytes = Vec::with_capacity(usize::from(wide) * usize::from(high) * 4);
        for y in 0..i32::from(high) {
            for x in 0..i32::from(wide) {
                let at = vec2(x as f32 + 0.5, y as f32 + 0.5) / TEXELS as f32;
                let alpha = billowed(cover(hidden, at), at);
                let rgb = if alpha > 0.0 { tone(at) } else { [MIST.r, MIST.g, MIST.b] };
                bytes.extend(rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
                bytes.push((alpha * 255.0) as u8);
            }
        }
        let texture = Texture2D::from_rgba8(wide, high, &bytes);
        texture.set_filter(FilterMode::Linear);
        Some(texture)
    }

    /// Lays the mist over a map whose first tile starts at `origin`, with `px` pixels a tile.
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
        assert_eq!(cover(hidden, vec2(3.1, 0.5)), 1.0);
        assert_eq!(cover(hidden, vec2(0.1, 0.5)), 0.0);
        assert_eq!(cover(|_, _| false, vec2(0.6, 0.6)), 0.0);
    }

    #[test]
    fn the_mist_thins_with_distance_from_the_unknown_and_spares_tile_centres_mostly() {
        let hidden = |x: i32, _: i32| x >= 3;
        let row: Vec<f32> = (0..10).map(|i| cover(hidden, vec2(2.0 + i as f32 * 0.1, 0.5))).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
        assert!(row[9] > 0.8);
        assert!(cover(hidden, vec2(2.5, 0.5)) < 0.35);
    }

    #[test]
    fn corners_round_off() {
        // Only the diagonal neighbour is unknown: the shared corner is covered, edges are not.
        let hidden = |x: i32, y: i32| x == 1 && y == 1;
        assert!(cover(hidden, vec2(0.95, 0.95)) > 0.7);
        assert_eq!(cover(hidden, vec2(0.95, 0.1)), 0.0);
    }

    #[test]
    fn the_billows_keep_the_extremes() {
        for x in 0..50 {
            let at = vec2(x as f32 * 0.13, 0.4);
            assert_eq!(billowed(0.0, at), 0.0);
            assert_eq!(billowed(1.0, at), 1.0);
            assert!((0.0..=1.0).contains(&billowed(0.5, at)));
        }
    }
}
