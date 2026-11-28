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
const FEATHER: f32 = 1.05;
/// Cloud drawn beyond each edge of the map, in tiles, so the map never ends in a seam.
const MARGIN: i32 = 10;
/// The shadowed underside of the clouds.
pub const MIST: Color = Color::new(0.085, 0.080, 0.120, 1.0);
/// Their moonlit tops.
const CREST: [f32; 3] = [0.34, 0.33, 0.42];

/// Several octaves of round value noise, 0..1.
fn fbm(at: Vec2, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut weight = 0.5;
    let mut scale = 1.0;
    let mut total = 0.0;
    for octave in 0..4 {
        sum += value_noise(at * scale, seed + octave) * weight;
        total += weight;
        weight *= 0.5;
        scale *= 2.03;
    }
    sum / total
}

/// The colour of the mist at a map point: rolling cloud banks, lit from above.
fn tone(at: Vec2) -> [f32; 3] {
    let bank = fbm(at * 0.32, 901);
    let puff = fbm(at * 0.9 + vec2(bank * 2.0, 0.0), 911);
    // Cloud tops catch the light; the troughs between banks stay dark.
    let light = ((bank * 0.6 + puff * 0.4 - 0.42) * 2.1).clamp(0.0, 1.0);
    let light = light * light * (3.0 - 2.0 * light) * 0.55;
    let m = [MIST.r, MIST.g, MIST.b];
    std::array::from_fn(|i| m[i] + (CREST[i] - m[i]) * light)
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
    layer: u8,
}

#[derive(Default)]
pub struct FogLayer {
    cache: Option<(Key, Texture2D)>,
}

impl FogLayer {
    fn build(world: &World, viewer: PlayerId, layer: u8) -> Option<Texture2D> {
        let (width, height) = (world.map.width as i32, world.map.floor_height() as i32);
        let wide = u16::try_from((width + 2 * MARGIN) * TEXELS).ok()?;
        let high = u16::try_from((height + 2 * MARGIN) * TEXELS).ok()?;
        // Only unknown tiles of the map spread mist over their neighbours. Beyond the map is
        // cloud too, but it begins at the edge, so explored edge tiles stay clear and the
        // map plainly ends there.
        let hidden = |x: i32, y: i32| {
            let tile = world.map.on_layer(Tile::new(x, y), layer);
            (0..width).contains(&x) && (0..height).contains(&y) && !world.visible(viewer, tile)
        };
        let beyond = |at: Vec2| {
            let dx = (-at.x).max(at.x - width as f32).max(0.0);
            let dy = (-at.y).max(at.y - height as f32).max(0.0);
            let d = (dx * dx + dy * dy).sqrt();
            let k = (d / 0.9).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let mut bytes = Vec::with_capacity(usize::from(wide) * usize::from(high) * 4);
        for y in 0..i32::from(high) {
            for x in 0..i32::from(wide) {
                let at = vec2(x as f32 + 0.5, y as f32 + 0.5) / TEXELS as f32 - vec2(MARGIN as f32, MARGIN as f32);
                let alpha = billowed(cover(hidden, at), at).max(beyond(at));
                let rgb = if alpha > 0.0 { tone(at) } else { [MIST.r, MIST.g, MIST.b] };
                bytes.extend(rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
                bytes.push((alpha * 255.0) as u8);
            }
        }
        let texture = Texture2D::from_rgba8(wide, high, &bytes);
        texture.set_filter(FilterMode::Linear);
        Some(texture)
    }

    /// Lays the mist over one layer of a map, whose grid starts at `origin` on screen, with
    /// `px` pixels a tile.
    pub fn draw(&mut self, world: &World, layer: u8, origin: Vec2, px: f32) {
        let viewer = world.current_player;
        let rows = world.map.layer_rows(layer);
        let origin = origin + vec2(0.0, rows.start as f32 * px);
        let (width, height) = (world.map.width, world.map.floor_height());
        let explored = rows
            .flat_map(|y| (0..width as i32).map(move |x| Tile::new(x, y)))
            .filter(|&t| world.visible(viewer, t))
            .count();
        let key = Key { viewer, explored, width, height, layer };
        if self.cache.as_ref().is_none_or(|(old, _)| *old != key) {
            self.cache = Self::build(world, viewer, layer).map(|texture| (key, texture));
        }
        if let Some((_, texture)) = &self.cache {
            let margin = MARGIN as f32 * px;
            let size = vec2(width as f32 * px + 2.0 * margin, height as f32 * px + 2.0 * margin);
            let params = DrawTextureParams { dest_size: Some(size), ..Default::default() };
            draw_texture_ex(texture, origin.x - margin, origin.y - margin, WHITE, params);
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
        assert!(cover(hidden, vec2(2.5, 0.5)) < 0.6);
        assert_eq!(cover(hidden, vec2(1.5, 0.5)), 0.0);
    }

    #[test]
    fn corners_round_off() {
        // Only the diagonal neighbour is unknown: the shared corner is covered, edges are not.
        let hidden = |x: i32, y: i32| x == 1 && y == 1;
        assert!(cover(hidden, vec2(0.95, 0.95)) > 0.7);
        assert_eq!(cover(hidden, vec2(0.05, 0.05)), 0.0);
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
