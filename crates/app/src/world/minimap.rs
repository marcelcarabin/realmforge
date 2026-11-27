//! The small overview map: click or drag on it to move the camera.

use super::theme::player_color;
use super::{fog, terrain};
use crate::style;
use macroquad::prelude::*;
use realm_adventure::{Terrain, World};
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
const DETAIL: u32 = 4;

/// The colour of a tile on the chart. Unexplored land is only sketched, faintly and
/// without its roads.
pub fn chart_colour(kind: Terrain, road: bool, explored: bool) -> Color {
    match (explored, road) {
        (true, true) => style::BRASS,
        (true, false) => terrain::color(kind),
        (false, _) => style::mix(Color::new(0.13, 0.11, 0.10, 1.0), terrain::color(kind), 0.30),
    }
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
}

impl Overview {
    fn texture(&mut self, world: &World, viewer: PlayerId) -> Option<&Texture2D> {
        let (width, height) = (world.map.width, world.map.height);
        let tiles = move || (0..height as i32).flat_map(move |y| (0..width as i32).map(move |x| Tile::new(x, y)));
        let explored = tiles().filter(|&t| world.visible(viewer, t)).count();
        let key = Key { viewer, explored, width, height };
        if self.cache.as_ref().is_none_or(|(old, _)| *old != key) {
            let mut image = Image::gen_image_color(
                u16::try_from(width * DETAIL).ok()?,
                u16::try_from(height * DETAIL).ok()?,
                fog::MIST,
            );
            for t in tiles() {
                let Some(kind) = world.map.terrain(t) else { continue };
                let paint = chart_colour(kind, world.map.has_road(t), world.visible(viewer, t));
                for dy in 0..DETAIL {
                    for dx in 0..DETAIL {
                        image.set_pixel(t.x as u32 * DETAIL + dx, t.y as u32 * DETAIL + dy, paint);
                    }
                }
            }
            let texture = Texture2D::from_image(&image);
            texture.set_filter(FilterMode::Linear);
            self.cache = Some((key, texture));
        }
        self.cache.as_ref().map(|(_, texture)| texture)
    }

    /// Ground, then the explored towns (squares) and heroes (dots) in their owners'
    /// colours.
    pub fn draw(&mut self, session: &GameSession, map: Minimap, dot: f32) {
        let world = &session.world;
        let viewer = world.current_player;
        draw_rectangle(map.rect.x, map.rect.y, map.rect.w, map.rect.h, fog::MIST);
        if let Some(texture) = self.texture(world, viewer) {
            let params = DrawTextureParams { dest_size: Some(map.rect.size()), ..Default::default() };
            draw_texture_ex(texture, map.rect.x, map.rect.y, WHITE, params);
        }
        let centre = |t: Tile| map.to_screen(vec2(t.x as f32 + 0.5, t.y as f32 + 0.5));
        for town in session.towns.iter().filter(|t| world.visible(viewer, t.position)) {
            let p = centre(town.position);
            draw_rectangle(p.x - dot * 1.3, p.y - dot * 1.3, dot * 2.6, dot * 2.6, style::OUTLINE);
            draw_rectangle(p.x - dot, p.y - dot, dot * 2.0, dot * 2.0, player_color(town.owner));
        }
        for hero in world.heroes.iter().filter(|h| world.visible(viewer, h.position)) {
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
    fn uncharted_land_shows_faintly_and_keeps_its_roads_to_itself() {
        let grass = chart_colour(Terrain::Grass, false, true);
        let unknown = chart_colour(Terrain::Grass, false, false);
        // Far darker than explored ground, yet not the same for all kinds of land.
        assert!(brightness(unknown) < brightness(grass) * 0.6);
        assert_ne!(unknown, chart_colour(Terrain::Water, false, false));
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
