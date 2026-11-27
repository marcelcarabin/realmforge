//! The scenery behind the menus: a little country composed from the map's own tiles.

use super::map_draw;
use super::terrain::{self, noise};
use super::widgets::Ui;
use macroquad::prelude::*;
use realm_adventure::{Map, MapObject, Terrain};
use realm_core::{FactionId, HeroDefId, PlayerId, ResourceKind, Tile, UnitId};

/// The country, in tiles. The design frame shows 22.5 by 14 of them.
const WIDTH: i32 = 26;
const HEIGHT: i32 = 16;

/// The row the river's left bank is on, per column, from the top down.
fn river(y: i32) -> i32 {
    [19, 19, 19, 18, 18, 18, 19, 19, 20, 20, 20, 19, 19, 18, 18, 18]
        [y.clamp(0, HEIGHT - 1) as usize]
}

/// The row the road runs along, per column.
fn road_row(x: i32) -> i32 {
    match x {
        ..=5 => 11,
        6..=9 => 12,
        10..=15 => 13,
        16..=19 => 12,
        _ => 11,
    }
}

fn country() -> Map {
    let mut map = Map::filled(WIDTH as u32, HEIGHT as u32, Terrain::Grass);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let tile = Tile::new(x, y);
            let dice = noise(tile, 71) % 100;
            let bank = river(y);
            // Woods gather in the corners and along the top.
            let woods = (x < 5 && y > 1) || (x > 21 && y > 2) || (y > 13 && !(8..18).contains(&x));
            let kind = if x == bank || x == bank + 1 {
                Terrain::Water
            } else if y == 0 || (y == 1 && dice < 60) || (y == 2 && dice < 15) {
                Terrain::Mountain
            } else if y <= 3 && dice < 45 {
                Terrain::Hills
            } else if x == bank - 1 || x == bank + 2 {
                Terrain::Sand
            } else if (woods && dice < 80) || dice < 7 {
                Terrain::Forest
            } else if dice > 96 {
                Terrain::Hills
            } else {
                Terrain::Grass
            };
            map.set_terrain(tile, kind);
        }
    }
    for x in 0..WIDTH {
        let row = road_row(x);
        map.set_road(Tile::new(x, row), true);
        let before = road_row(x - 1);
        for y in before.min(row)..=before.max(row) {
            map.set_road(Tile::new(x, y), true);
        }
    }
    map
}

/// Towns, mines and wanderers: where each stands.
fn sights() -> Vec<(Tile, Sight)> {
    let object = |o| Sight::Object(o);
    let guard = |unit: &str, count| object(MapObject::Guard { unit: UnitId::new(unit), count });
    let mut sights = vec![
        (Tile::new(3, 4), Sight::Town("thornfolk", 0)),
        (Tile::new(22, 5), Sight::Town("tidewardens", 1)),
        (Tile::new(4, 9), Sight::Town("emberkin", 2)),
        (Tile::new(7, 12), Sight::Hero("kestra_vael", 0)),
        (Tile::new(21, 11), Sight::Hero("maren_tidewell", 1)),
        (Tile::new(2, 7), object(MapObject::Mine { kind: ResourceKind::Gold, owner: None })),
        (Tile::new(23, 9), object(MapObject::Mine { kind: ResourceKind::Aether, owner: None })),
        (Tile::new(6, 7), object(MapObject::Chest { gold: 0 })),
        (Tile::new(23, 7), object(MapObject::Portal { to: Tile::new(0, 0) })),
        (Tile::new(6, 3), object(MapObject::Pile { kind: ResourceKind::Gold, amount: 0 })),
        (Tile::new(2, 13), guard("thornfolk.elder_treant", 0)),
        (Tile::new(23, 13), guard("emberkin.magma_sovereign", 0)),
        (Tile::new(16, 4), guard("tidewardens.gull_skirmisher", 0)),
    ];
    sights.sort_by_key(|(t, _)| t.y);
    sights
}

enum Sight {
    Town(&'static str, u8),
    Hero(&'static str, u8),
    Object(MapObject),
}

/// Fills the window with the country; `dim` (0..1) darkens it behind busy screens.
pub fn draw(ui: &Ui, dim: f32) {
    let scale = ui.art_scale(4.0);
    let px = 16.0 * scale;
    let origin = ((vec2(screen_width(), screen_height()) - vec2(WIDTH as f32, HEIGHT as f32) * px) / 2.0).round();
    let rect = |t: Tile| Rect::new(origin.x + t.x as f32 * px, origin.y + t.y as f32 * px, px, px);
    let time = get_time() as f32;
    let map = country();
    let sights = sights();
    let tiles = || (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| Tile::new(x, y)));
    let country: Vec<_> = tiles().map(|t| (t, rect(t))).collect();
    terrain::ground(ui, &map, &country, time);
    for tile in tiles() {
        terrain::road(ui, &map, tile, rect(tile));
    }
    for tile in tiles().filter(|t| !sights.iter().any(|(s, _)| s == t)) {
        terrain::overlay(ui, &map, tile, rect(tile), true);
    }
    let mut outlines = map_draw::Outlines::default();
    for (tile, sight) in &sights {
        let r = rect(*tile);
        match sight {
            Sight::Town(faction, owner) => {
                map_draw::town(ui, r, &FactionId::new(*faction), Some(PlayerId(*owner)), time);
            }
            Sight::Hero(def, owner) => {
                let def = HeroDefId::new(*def);
                let token = map_draw::HeroToken { def: &def, owner: PlayerId(*owner), selected: false, phase: f32::from(*owner) * 2.0 };
                map_draw::hero(ui, r, token, &mut outlines, time);
            }
            // Wild creatures stand here without their counts.
            Sight::Object(MapObject::Guard { unit, .. }) => {
                let foot = vec2(r.center().x, r.bottom());
                ui.standing(&ui.art.unit(unit), foot, 4.0, time + tile.x as f32 * 0.3);
            }
            Sight::Object(object) => map_draw::object(ui, *tile, r, object, time),
        }
    }
    shade(dim);
}

/// An evening wash, deeper towards the edges of the window.
fn shade(dim: f32) {
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.07, 0.04, 0.12, dim));
    const STEPS: usize = 14;
    let step = (h * 0.018).round();
    for i in 0..STEPS {
        let inset = i as f32 * step;
        let colour = Color::new(0.05, 0.02, 0.07, 0.085 * (1.0 - i as f32 / STEPS as f32));
        for depth in [inset + step, inset * 0.5 + step] {
            draw_rectangle(0.0, 0.0, w, depth, colour);
            draw_rectangle(0.0, h - depth, w, depth, colour);
        }
        draw_rectangle(0.0, 0.0, inset + step, h, colour);
        draw_rectangle(w - inset - step, 0.0, inset + step, h, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stands_in_the_river_and_the_road_is_unbroken() {
        let map = country();
        for (tile, _) in sights() {
            assert_ne!(map.terrain(tile), Some(Terrain::Water), "{tile:?}");
        }
        for x in 1..WIDTH {
            let (a, b) = (road_row(x - 1), road_row(x));
            assert!((a - b).abs() <= 1);
            assert!(map.has_road(Tile::new(x, a)) && map.has_road(Tile::new(x, b)));
        }
    }
}
