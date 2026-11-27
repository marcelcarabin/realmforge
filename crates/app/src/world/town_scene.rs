//! The picture of a town: its keep on the faction's own ground, ringed by a vignette for each
//! standing building.
//!
//! The picture is authored at 672 x 480 design units: fourteen by ten ground tiles.

use super::terrain::{self, noise};
use super::theme::player_color;
use super::widgets::{snap, Ui, SMALL};
use crate::sprites::{SpriteRef, ROAD_NORTH, ROAD_SOUTH};
use crate::style::{self, CREAM, GOLD};
use macroquad::prelude::*;
use realm_adventure::{Map, Terrain};
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{FactionId, ResourceKind, Tile, UnitStats};
use realm_town::Town;

pub const WIDTH: f32 = 672.0;
pub const HEIGHT: f32 = 480.0;
const COLUMNS: i32 = 14;
const ROWS: i32 = 10;
/// Design units per ground tile.
#[cfg(test)]
const TILE: f32 = 48.0;

/// Where each dwelling tier stands: the middle of its foot.
const DWELLING_PLOTS: [(f32, f32); 7] =
    [(82.0, 176.0), (82.0, 296.0), (82.0, 416.0), (590.0, 176.0), (590.0, 296.0), (590.0, 416.0), (336.0, 444.0)];
const GUILD_PLOT: (f32, f32) = (226.0, 120.0);
const HALL_PLOT: (f32, f32) = (446.0, 120.0);
const TAVERN_PLOT: (f32, f32) = (208.0, 376.0);
const MARKET_PLOT: (f32, f32) = (464.0, 376.0);
/// The foot of the keep.
const KEEP: (f32, f32) = (336.0, 300.0);

/// The lie of the land around a faction's town.
fn landscape(faction: &str) -> Map {
    let mut map = Map::filled(COLUMNS as u32, ROWS as u32, Terrain::Grass);
    for y in 0..ROWS {
        for x in 0..COLUMNS {
            let tile = Tile::new(x, y);
            let dice = noise(tile, 61) % 10;
            let kind = match faction {
                // Bare volcanic rock under a wall of peaks.
                "emberkin" => Terrain::Mountain,
                // A shore: open water behind a strand, and a pool to one side.
                "tidewardens" => match y {
                    0 | 1 => Terrain::Water,
                    2 if !(3..11).contains(&x) => Terrain::Water,
                    2 | 3 => Terrain::Sand,
                    _ if (x <= 0 || x >= 13) && y > 6 => Terrain::Water,
                    _ => Terrain::Grass,
                },
                // A clearing deep in the woods.
                "thornfolk" => {
                    let edge = y == 0 || x == 0 || x == COLUMNS - 1;
                    if edge || (y == 1 && dice < 6) || ((x == 1 || x == 12) && dice < 3) {
                        Terrain::Forest
                    } else {
                        Terrain::Grass
                    }
                }
                _ => Terrain::Grass,
            };
            map.set_terrain(tile, kind);
        }
    }
    map
}

#[derive(Clone, Copy)]
struct Canvas {
    area: Rect,
    /// Screen pixels per design unit.
    unit: f32,
}

impl Canvas {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        (self.area.point() + vec2(x, y) * self.unit).round()
    }
}

fn ground(ui: &Ui, c: Canvas, faction: &str, time: f32) {
    let map = landscape(faction);
    let px = ui.art_scale(3.0) * 16.0;
    let (columns, rows) = ((c.area.w / px).ceil() as i32, (c.area.h / px).ceil() as i32);
    let rect = |t: Tile| Rect::new(c.area.x + t.x as f32 * px, c.area.y + t.y as f32 * px, px, px);
    let tiles = || (0..rows.min(ROWS)).flat_map(move |y| (0..columns.min(COLUMNS)).map(move |x| Tile::new(x, y)));
    let floor: Vec<_> = tiles().map(|t| (t, rect(t))).collect();
    terrain::ground(ui, &map, &floor, time);
    // The road to the gate.
    for y in 6..rows.min(ROWS) {
        let r = rect(Tile::new(7, y));
        let road = ui.art.road(ROAD_NORTH | ROAD_SOUTH);
        ui.sprite(&road, r.point() - vec2(px / 2.0, 0.0), px / 16.0, 0.0, WHITE);
    }
    for tile in tiles() {
        // Scenery stays at the rim so that it never hides a building.
        if faction == "emberkin" {
            // Only the far ridge and the two flanks rise into peaks.
            let flank = (tile.x == 0 || tile.x == COLUMNS - 1) && tile.y < 3;
            if tile.y == 0 || flank || (tile.y == 1 && !(3..11).contains(&tile.x)) {
                terrain::overlay(ui, &map, tile, rect(tile), false);
            }
        } else if tile.y <= 1 || tile.x == 0 || tile.x == COLUMNS - 1 || (faction == "thornfolk" && (tile.x == 1 || tile.x == 12)) {
            terrain::overlay(ui, &map, tile, rect(tile), false);
        }
    }
}

/// What litters the open ground: loose rocks, and for the Emberkin, brimsalt and rising sparks.
fn litter(ui: &Ui, c: Canvas, faction: &str, time: f32) {
    const SPOTS: [(f32, f32); 10] = [
        (150.0, 134.0), (522.0, 126.0), (160.0, 236.0), (514.0, 246.0), (148.0, 340.0),
        (528.0, 352.0), (76.0, 462.0), (602.0, 464.0), (268.0, 462.0), (412.0, 466.0),
    ];
    let emberkin = faction == "emberkin";
    for (i, (x, y)) in SPOTS.into_iter().enumerate() {
        if emberkin {
            let kind = if i % 3 == 0 { ResourceKind::Brimsalt } else { ResourceKind::Stone };
            stand(ui, c, &ui.art.pile(kind), x, y, 2.0, 0.0);
        }
    }
    if !emberkin {
        return;
    }
    for i in 0..26u32 {
        let dice = noise(Tile::new(i as i32, 3), 67);
        let rise = (time * (9.0 + (dice % 7) as f32) + (dice >> 8) as f32 % 300.0) % 300.0;
        let x = (dice % 640) as f32 + 16.0 + style::bob(time, i as f32) * 4.0;
        let at = c.at(x, 460.0 - rise);
        let dot = ui.art_scale(3.0);
        let alpha = (1.0 - rise / 300.0) * 0.9;
        draw_rectangle(at.x, at.y, dot, dot, Color::new(1.0, 0.55 + (dice % 3) as f32 * 0.13, 0.12, alpha));
    }
}

/// A name on a dark plate centred under `(x, y)`; returns where it was drawn.
fn plate(ui: &Ui, c: Canvas, x: f32, y: f32, name: &str) -> Rect {
    let widest = 164.0 * c.unit;
    let w = (ui.width_of(name, SMALL) + ui.s(14.0)).min(widest);
    let top = c.at(x, y);
    // Kept inside the frame.
    let margin = ui.s(10.0);
    let left = (top.x - w / 2.0).min(c.area.right() - margin - w).max(c.area.x + margin);
    let r = snap(Rect::new(left, top.y + ui.s(2.0), w, ui.s(21.0)));
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.11, 0.06, 0.07, 0.88));
    draw_rectangle(r.x, r.bottom() - ui.art_scale(2.0), r.w, ui.art_scale(2.0), style::BRASS_DARK);
    ui.text_centered(name, Rect::new(r.x + ui.s(3.0), r.y - ui.s(1.0), r.w - ui.s(6.0), r.h), SMALL, CREAM);
    r
}

/// A patch of trodden earth for a building to stand on.
fn plot_ground(c: Canvas, x: f32, y: f32, half: f32) {
    let at = c.at(x, y - 6.0);
    for (grow, alpha) in [(1.12, 0.16), (1.0, 0.24)] {
        draw_ellipse(at.x, at.y, half * grow * c.unit, half * grow * 0.34 * c.unit, 0.0, Color::new(0.20, 0.11, 0.08, alpha));
    }
}

fn stand(ui: &Ui, c: Canvas, sprite: &SpriteRef<'_>, x: f32, y: f32, scale: f32, time: f32) {
    ui.standing(sprite, c.at(x, y), scale, time);
}

fn houses() -> FactionId {
    // An id no faction has: the atlas answers with its plain houses.
    FactionId::new("")
}

/// Whose creature a dwelling shelters.
fn dweller<'a>(content: &'a Content, town: &Town, tier: u8) -> Option<&'a UnitStats> {
    content.units.iter().find(|u| u.faction == town.faction && u.tier == tier)
}

/// Draws `town` into `area`, which should keep the picture's shape.
pub fn draw(ui: &Ui, content: &Content, town: &Town, area: Rect) {
    let c = Canvas { area, unit: area.w / WIDTH };
    let time = get_time() as f32;
    let owner = town.owner;
    ground(ui, c, town.faction.as_str(), time);
    litter(ui, c, town.faction.as_str(), time);

    let built: Vec<&BuildingDef> = town.built.iter().filter_map(|b| content.building(b)).collect();
    // Name plates are drawn last so that no sprite covers them.
    let mut plates: Vec<(f32, f32, &str)> = Vec::new();

    let guild = built
        .iter()
        .filter_map(|b| match b.effect {
            BuildingEffect::SpellGuild { level } => Some((level, b.name.as_str())),
            _ => None,
        })
        .max_by_key(|(level, _)| *level);
    if let Some((level, name)) = guild {
        let (x, y) = GUILD_PLOT;
        plot_ground(c, x, y, 54.0);
        stand(ui, c, &ui.art.shrine(), x, y, 4.0, time);
        // A mote of aether for each circle of study.
        for i in 0..level {
            let sway = style::bob(time, f32::from(i) * 1.6) * 3.0;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let at = c.at(x + side * (38.0 + f32::from(i / 2) * 16.0), y - 40.0 + sway);
            ui.icon(&ui.art.resource_icon(ResourceKind::Aether), at, 1.0, time);
        }
        plates.push((x, y, name));
    }

    let halls: Vec<_> = built
        .iter()
        .filter(|b| b.faction.is_none() && matches!(b.effect, BuildingEffect::Income(_)))
        .collect();
    if let Some(best) = halls.last() {
        let (x, y) = HALL_PLOT;
        plot_ground(c, x, y, 54.0);
        stand(ui, c, &ui.art.chest(), x - 16.0, y, 4.0, 0.0);
        for i in 0..halls.len() {
            stand(ui, c, &ui.art.pile(ResourceKind::Gold), x + 24.0 + i as f32 * 12.0, y - (i % 2) as f32 * 10.0, 3.0, 0.0);
        }
        plates.push((x, y, best.name.as_str()));
    }

    // The keep, with the owner's colours flying from it.
    let (x, y) = KEEP;
    plot_ground(c, x, y + 8.0, 112.0);
    let flag = ui.art.flag();
    let pole = ui.art_scale(5.0);
    let colour = player_color(owner);
    let fort = built.iter().find(|b| matches!(b.effect, BuildingEffect::Fort { .. }));
    ui.sprite(&flag, c.at(x + 52.0, y - 150.0), pole, time, colour);
    if fort.is_some() {
        ui.sprite(&flag, c.at(x - 96.0, y - 120.0), pole, time + 0.5, colour);
    }
    // Homes cluster beside the keep.
    for side in [-1.0, 1.0] {
        stand(ui, c, &ui.art.town(&houses()), x + side * 92.0, y - 6.0, 4.0, 0.0);
    }
    stand(ui, c, &ui.art.town(&town.faction), x, y, 8.0, 0.0);
    if let Some(fort) = fort {
        // Sentries hold the gate of a fortified town.
        if let Some(guard) = dweller(content, town, 1) {
            for side in [-1.0, 1.0] {
                stand(ui, c, &ui.art.unit(&guard.id), x + side * 90.0, y + 24.0, 3.0, time + side);
            }
        }
        plates.push((x, y + 6.0, fort.name.as_str()));
    }

    let mut dwellings: Vec<(u8, &BuildingDef)> = built
        .iter()
        .filter_map(|b| match b.effect {
            BuildingEffect::Dwelling { tier } => Some((tier, *b)),
            _ => None,
        })
        .collect();
    let spot = |tier: u8| DWELLING_PLOTS[usize::from(tier.saturating_sub(1)).min(DWELLING_PLOTS.len() - 1)];
    dwellings.sort_by(|a, b| spot(a.0).1.total_cmp(&spot(b.0).1));
    for (tier, def) in dwellings {
        let (x, y) = spot(tier);
        plot_ground(c, x, y, 66.0);
        stand(ui, c, &ui.art.town(&houses()), x - 26.0, y - 14.0, 4.5, 0.0);
        if let Some(unit) = dweller(content, town, tier) {
            stand(ui, c, &ui.art.unit(&unit.id), x + 28.0, y, 4.0, time + f32::from(tier) * 0.23);
        }
        plates.push((x, y, def.name.as_str()));
    }

    for b in &built {
        match b.effect {
            BuildingEffect::Tavern => {
                let (x, y) = TAVERN_PLOT;
                plot_ground(c, x, y, 52.0);
                stand(ui, c, &ui.art.town(&houses()), x, y, 4.0, 0.0);
                // The lamp that says the door is open.
                let flicker = 0.20 + 0.06 * style::bob(time * 3.0, 0.0);
                let lamp = c.at(x + 38.0, y - 22.0);
                draw_circle(lamp.x, lamp.y, 11.0 * c.unit, Color { a: flicker, ..GOLD });
                draw_circle(lamp.x, lamp.y, 4.0 * c.unit, GOLD);
                plates.push((x, y, b.name.as_str()));
            }
            BuildingEffect::Market => {
                let (x, y) = MARKET_PLOT;
                plot_ground(c, x, y, 56.0);
                let wares = [ResourceKind::Timber, ResourceKind::Stone, ResourceKind::Brimsalt, ResourceKind::Glimmer];
                for (i, kind) in wares.into_iter().enumerate() {
                    let dx = -33.0 + i as f32 * 22.0;
                    stand(ui, c, &ui.art.pile(kind), x + dx, y - ((i + 1) % 2) as f32 * 14.0, 2.0, 0.0);
                }
                plates.push((x, y, b.name.as_str()));
            }
            BuildingEffect::DwellingUpgrade { tier, .. } => {
                let (x, y) = spot(tier);
                ui.icon(&ui.art.resource_icon(ResourceKind::Glimmer), c.at(x + 56.0, y - 52.0), 2.0, time);
            }
            _ => {}
        }
    }

    let mut hovered = None;
    for (x, y, name) in plates {
        if ui.hovered(plate(ui, c, x, y, name)) {
            hovered = Some(name);
        }
    }
    style::brass_frame(area, ui.art_scale(2.0));
    if let Some(name) = hovered {
        ui.tooltip(&[name.to_string()], area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_faction_has_its_own_ground() {
        let looks: Vec<_> = ["emberkin", "tidewardens", "thornfolk"].map(|f| landscape(f).tiles).to_vec();
        assert!(looks[0] != looks[1] && looks[1] != looks[2] && looks[0] != looks[2]);
    }

    #[test]
    fn the_picture_is_a_whole_number_of_tiles_and_plots_lie_inside_it() {
        assert_eq!((WIDTH, HEIGHT), (COLUMNS as f32 * TILE, ROWS as f32 * TILE));
        let plots = DWELLING_PLOTS.into_iter().chain([GUILD_PLOT, HALL_PLOT, TAVERN_PLOT, MARKET_PLOT, KEEP]);
        for (x, y) in plots {
            assert!(x - 82.0 >= 0.0 && x + 82.0 <= WIDTH && y + 24.0 <= HEIGHT, "{x},{y}");
        }
    }
}
