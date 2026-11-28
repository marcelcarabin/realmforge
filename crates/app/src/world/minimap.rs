//! The small overview map: click or drag on it to move the camera.

use super::theme::player_color;
use super::{fog, terrain};
use crate::style;
use macroquad::prelude::*;
use realm_adventure::{MapObject, Terrain, World};
use realm_core::{PlayerId, Tile};
use realm_game::GameSession;

/// Where a map of `width` x `height` tiles sits inside a box, keeping its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Minimap {
    pub rect: Rect,
    /// Pixels per tile.
    pub scale: f32,
}

impl Minimap {
    pub fn fit(area: Rect, width: u32, height: u32) -> Self {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let scale = (area.w / w).min(area.h / h);
        let rect = Rect::new(area.x + (area.w - w * scale) / 2.0, area.y + (area.h - h * scale) / 2.0, w * scale, h * scale);
        Self { rect, scale }
    }

    /// Screen point of a map position given in tiles.
    pub fn to_screen(self, tiles: Vec2) -> Vec2 {
        self.rect.point() + tiles * self.scale
    }

    /// Map position, in tiles, under a screen point.
    pub fn to_map(self, at: Vec2) -> Vec2 {
        (at - self.rect.point()) / self.scale
    }

    /// The outline of a camera centred on `centre` showing `shown` tiles, cut to the map.
    pub fn view_box(&self, centre: Vec2, shown: Vec2) -> Rect {
        let from = self.to_screen(centre - shown / 2.0).max(self.rect.point());
        let to = self.to_screen(centre + shown / 2.0).min(self.rect.point() + self.rect.size());
        Rect::new(from.x, from.y, (to.x - from.x).max(0.0), (to.y - from.y).max(0.0))
    }
}

/// Pixels of the chart's picture along one side of a tile: enough that kinds of land meet
/// crisply, with filtering to soften the steps.
const DETAIL: u32 = 8;

/// The diamond that marks a Deepway on the chart.
const DEEPWAY_MARK: Color = Color::new(0.45, 0.92, 0.88, 1.0);

/// The colour of a tile on the chart. Unexplored land is only sketched, faintly and
/// without its roads.
pub fn chart_colour(kind: Terrain, road: bool, explored: bool) -> Color {
    match (explored, road) {
        (true, true) => style::BRASS,
        (true, false) => terrain::color(kind),
        (false, _) => Color::new(0.13, 0.11, 0.10, 1.0),
    }
}

/// The chart as a picture: neighbouring kinds of land blend into each other, a faint grain
/// keeps large areas from looking flat, and roads run as thin lines from tile to tile.
fn paint_chart(world: &World, viewer: PlayerId, layer: u8) -> Option<Image> {
    let (width, height) = (world.map.width as i32, world.map.floor_height() as i32);
    let top = world.map.layer_rows(layer).start;
    let mut image = Image::gen_image_color(
        u16::try_from(width as u32 * DETAIL).ok()?,
        u16::try_from(height as u32 * DETAIL).ok()?,
        fog::MIST,
    );
    let ground = |x: i32, y: i32| {
        let t = Tile::new(x.clamp(0, width - 1), top + y.clamp(0, height - 1));
        world.map.terrain(t).map_or(fog::MIST, |kind| chart_colour(kind, false, world.visible(viewer, t)))
    };
    let road = |x: i32, y: i32| {
        let t = Tile::new(x, top + y);
        (0..height).contains(&y) && world.map.contains(t) && world.map.has_road(t) && world.visible(viewer, t)
    };
    let detail = DETAIL as f32;
    for py in 0..height * DETAIL as i32 {
        for px in 0..width * DETAIL as i32 {
            // Tile space, sampled between tile centres so colours meet halfway.
            // Wobbled by smooth noise, so borders between kinds of land meander like coasts.
            let (sx, sy) = (px as f32 / detail * 1.7, py as f32 / detail * 1.7);
            let (wx, wy) = (value_noise(sx, sy) - 0.5, value_noise(sx + 31.7, sy + 12.3) - 0.5);
            let (u, v) = ((px as f32 + 0.5) / detail - 0.5 + wx * 0.9, (py as f32 + 0.5) / detail - 0.5 + wy * 0.9);
            let (x0, y0) = (u.floor() as i32, v.floor() as i32);
            let (fx, fy) = (smooth(u - u.floor()), smooth(v - v.floor()));
            let mix = |a: Color, b: Color, k: f32| {
                Color::new(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k, 1.0)
            };
            let top = mix(ground(x0, y0), ground(x0 + 1, y0), fx);
            let bottom = mix(ground(x0, y0 + 1), ground(x0 + 1, y0 + 1), fx);
            let mut paint = mix(top, bottom, fy);
            let grain = 1.0 + (grain(px, py) - 0.5) * 0.10;
            paint = Color::new(paint.r * grain, paint.g * grain, paint.b * grain, 1.0);
            let (tx, ty) = (px / DETAIL as i32, py / DETAIL as i32);
            if road(tx, ty) && on_road(px % DETAIL as i32, py % DETAIL as i32, |dx, dy| road(tx + dx, ty + dy)) {
                paint = style::BRASS;
            }
            image.set_pixel(px as u32, py as u32, paint);
        }
    }
    Some(image)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth noise in 0..1, one random value per whole coordinate, eased in between.
fn value_noise(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - x0), smooth(y - y0));
    let at = |dx: i32, dy: i32| grain(x0 as i32 + dx, y0 as i32 + dy);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

/// A steady pseudo-random value in 0..1 for a pixel.
fn grain(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Whether pixel (`x`, `y`) of a road tile lies on the road: a small knot in the middle and
/// arms towards each neighbouring road tile, diagonals included.
fn on_road(x: i32, y: i32, road_at: impl Fn(i32, i32) -> bool) -> bool {
    let c = DETAIL as f32 / 2.0 - 0.5;
    let (dx, dy) = (x as f32 - c, y as f32 - c);
    if dx.abs() <= 1.0 && dy.abs() <= 1.0 {
        return true;
    }
    [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().any(|(nx, ny)| {
        if !road_at(nx, ny) {
            return false;
        }
        let dir = vec2(nx as f32, ny as f32).normalize();
        let along = dx * dir.x + dy * dir.y;
        let across = (dx * dir.y - dy * dir.x).abs();
        along >= 0.0 && across <= 0.8
    })
}

/// The painted ground of the whole map, rebuilt only when more has been explored.
#[derive(Default)]
pub struct Overview {
    cache: Option<(Key, Texture2D)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    viewer: PlayerId,
    explored: usize,
    width: u32,
    height: u32,
    layer: u8,
}

impl Overview {
    fn texture(&mut self, world: &World, viewer: PlayerId, layer: u8) -> Option<&Texture2D> {
        let (width, height) = (world.map.width, world.map.floor_height());
        let rows = world.map.layer_rows(layer);
        let tiles = move || rows.clone().flat_map(move |y| (0..width as i32).map(move |x| Tile::new(x, y)));
        let explored = tiles().filter(|&t| world.visible(viewer, t)).count();
        let key = Key { viewer, explored, width, height, layer };
        if self.cache.as_ref().is_none_or(|(old, _)| *old != key) {
            let image = paint_chart(world, viewer, layer)?;
            let texture = Texture2D::from_image(&image);
            texture.set_filter(FilterMode::Linear);
            self.cache = Some((key, texture));
        }
        self.cache.as_ref().map(|(_, texture)| texture)
    }

    /// Ground, then the explored towns (squares) and heroes (dots) in their owners'
    /// colours, and the Deepways found, all on the one `layer` shown.
    pub fn draw(&mut self, session: &GameSession, layer: u8, map: Minimap, dot: f32) {
        let world = &session.world;
        let viewer = world.current_player;
        draw_rectangle(map.rect.x, map.rect.y, map.rect.w, map.rect.h, fog::MIST);
        if let Some(texture) = self.texture(world, viewer, layer) {
            let params = DrawTextureParams { dest_size: Some(map.rect.size()), ..Default::default() };
            draw_texture_ex(texture, map.rect.x, map.rect.y, WHITE, params);
        }
        let shown = |t: Tile| world.map.layer_of(t) == layer && world.visible(viewer, t);
        let centre = |t: Tile| {
            let t = world.map.local(t);
            map.to_screen(vec2(t.x as f32 + 0.5, t.y as f32 + 0.5))
        };
        for (&at, _) in world.objects.iter().filter(|(&t, o)| matches!(o, MapObject::Deepway { .. }) && shown(t)) {
            let p = centre(at);
            draw_poly(p.x, p.y, 4, dot * 2.0, 0.0, style::OUTLINE);
            draw_poly(p.x, p.y, 4, dot * 1.4, 0.0, DEEPWAY_MARK);
        }
        for town in session.towns.iter().filter(|t| shown(t.position)) {
            let p = centre(town.position);
            draw_rectangle(p.x - dot * 1.3, p.y - dot * 1.3, dot * 2.6, dot * 2.6, style::OUTLINE);
            draw_rectangle(p.x - dot, p.y - dot, dot * 2.0, dot * 2.0, player_color(town.owner));
        }
        for hero in world.heroes.iter().filter(|h| shown(h.position)) {
            let p = centre(hero.position);
            draw_circle(p.x, p.y, dot * 1.2, style::CREAM);
            draw_circle(p.x, p.y, dot * 0.85, player_color(Some(hero.owner)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_map_is_letterboxed_and_centred() {
        let m = Minimap::fit(Rect::new(10.0, 20.0, 100.0, 100.0), 50, 25);
        assert_eq!((m.scale, m.rect), (2.0, Rect::new(10.0, 45.0, 100.0, 50.0)));
    }

    #[test]
    fn screen_and_map_positions_round_trip() {
        let m = Minimap::fit(Rect::new(10.0, 20.0, 216.0, 216.0), 108, 108);
        assert_eq!(m.to_screen(vec2(54.0, 27.0)), vec2(118.0, 74.0));
        assert_eq!(m.to_map(vec2(118.0, 74.0)), vec2(54.0, 27.0));
    }

    #[test]
    fn uncharted_land_gives_nothing_away() {
        let grass = chart_colour(Terrain::Grass, false, true);
        let unknown = chart_colour(Terrain::Grass, false, false);
        // Far darker than explored ground, and the same for every kind of land.
        assert!(brightness(unknown) < brightness(grass) * 0.6);
        assert_eq!(unknown, chart_colour(Terrain::Water, false, false));
        assert_eq!(unknown, chart_colour(Terrain::Grass, true, false));
        assert_ne!(grass, chart_colour(Terrain::Grass, true, true));
    }

    fn brightness(c: Color) -> f32 {
        c.r + c.g + c.b
    }

    #[test]
    fn view_box_is_cut_to_the_map() {
        let m = Minimap::fit(Rect::new(0.0, 0.0, 72.0, 72.0), 36, 36);
        assert_eq!(m.view_box(vec2(18.0, 18.0), vec2(10.0, 6.0)), Rect::new(26.0, 30.0, 20.0, 12.0));
        assert_eq!(m.view_box(vec2(1.0, 18.0), vec2(10.0, 100.0)), Rect::new(0.0, 0.0, 12.0, 72.0));
    }
}
