//! The picture of a town: the faction's painted landscape with each standing building on its
//! own plot around the keep.
//!
//! Plots are given as shares of the picture, so the town keeps its composition at any size.

use super::paint;
use super::widgets::{snap, Ui, SMALL};
use super::backdrop;
use crate::art::draw_fit;
use crate::style::{self, CREAM, GOLD};
use macroquad::prelude::*;
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{FactionId, UnitId};
use realm_town::Town;

/// Where one kind of building stands: the middle of its foot, and the largest box it fills.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub key: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

const fn plot(key: &'static str, x: f32, y: f32, w: f32, h: f32) -> Plot {
    Plot { key, x, y, w, h }
}

/// Every plot, back to front: nearer plots are lower and drawn over those behind.
pub const PLOTS: [Plot; 13] = [
    plot("dwelling_4", 0.108, 0.545, 0.205, 0.390),
    plot("dwelling_7", 0.884, 0.550, 0.225, 0.480),
    plot("mage", 0.280, 0.575, 0.190, 0.460),
    plot("hall", 0.730, 0.590, 0.235, 0.440),
    plot("keep", 0.500, 0.735, 0.430, 0.680),
    plot("dwelling_5", 0.130, 0.750, 0.245, 0.320),
    plot("dwelling_6", 0.868, 0.762, 0.255, 0.345),
    plot("market", 0.690, 0.836, 0.230, 0.255),
    plot("tavern", 0.362, 0.848, 0.160, 0.222),
    plot("dwelling_1", 0.115, 0.962, 0.215, 0.250),
    plot("dwelling_3", 0.878, 0.968, 0.225, 0.255),
    plot("dwelling_2", 0.292, 0.978, 0.215, 0.240),
    plot("fort", 0.570, 0.990, 0.265, 0.275),
];

/// The art key of the plot a building stands on; upgrades have none of their own.
pub fn plot_key(effect: &BuildingEffect) -> Option<String> {
    Some(match effect {
        BuildingEffect::Dwelling { tier } => format!("dwelling_{tier}"),
        BuildingEffect::Income(_) => "hall".into(),
        BuildingEffect::SpellGuild { .. } => "mage".into(),
        BuildingEffect::Fort { .. } | BuildingEffect::Fortification { .. } => "fort".into(),
        BuildingEffect::Market => "market".into(),
        BuildingEffect::Tavern => "tavern".into(),
        // The Forge Yard and the Rumor Hall have no painted plot of their own yet.
        BuildingEffect::DwellingUpgrade { .. } | BuildingEffect::ForgeYard | BuildingEffect::Ledger => return None,
    })
}

/// A building to draw.
struct Placed<'a> {
    plot: Plot,
    name: &'a str,
    /// The dwelling's tier, if this is one.
    tier: Option<u8>,
}

/// What stands in `town`, back to front. Where several buildings share a plot, the last one
/// the content lists (the grandest) names it. The keep is always there.
fn placed<'a>(content: &'a Content, town: &'a Town) -> Vec<Placed<'a>> {
    let built: Vec<&BuildingDef> = content.buildings.iter().filter(|b| town.has_building(&b.id)).collect();
    PLOTS
        .into_iter()
        .filter_map(|plot| {
            let here = built.iter().rev().find(|b| plot_key(&b.effect).as_deref() == Some(plot.key));
            let tier = match here.map(|b| b.effect) {
                Some(BuildingEffect::Dwelling { tier }) => Some(tier),
                _ => None,
            };
            let name = match here {
                Some(building) => building.name.as_str(),
                None if plot.key == "keep" => town.name.split(" (").next().unwrap_or(&town.name),
                None => return None,
            };
            Some(Placed { plot, name, tier })
        })
        .collect()
}

/// Whose creature a dwelling shelters.
fn dweller(content: &Content, faction: &FactionId, tier: u8) -> Option<UnitId> {
    content.units.iter().find(|u| &u.faction == faction && u.tier == tier).map(|u| u.id.clone())
}

fn foot(area: Rect, plot: Plot) -> Vec2 {
    vec2(area.x + plot.x * area.w, area.y + plot.y * area.h)
}

/// How dark the shadow under a building is: heavy on the volcano's ash, light on the
/// bright shore and glade, where a heavy one looks like a smudge.
fn shadow_strength(faction: &str) -> f32 {
    if faction == "emberkin" { 0.55 } else { 0.32 }
}

/// The space the building on `plot` takes up on screen.
fn footprint(ui: &Ui, area: Rect, faction: &FactionId, plot: Plot) -> Rect {
    let foot = foot(area, plot);
    let max = vec2(plot.w * area.w, plot.h * area.h);
    let size = match ui.art.building(faction, plot.key) {
        Some(sprite) => {
            let h = paint::fitted_height(sprite.size(), max.x, max.y);
            vec2(h * sprite.width() / sprite.height(), h)
        }
        None => Vec2::splat(max.x.min(max.y) * 0.82),
    };
    Rect::new(foot.x - size.x / 2.0, foot.y - size.y, size.x, size.y)
}

/// The middle part of a footprint, where pointing at it counts.
fn hit_box(r: Rect) -> Rect {
    Rect::new(r.x + r.w * 0.12, r.y + r.h * 0.12, r.w * 0.76, r.h * 0.88)
}

fn building(ui: &Ui, content: &Content, area: Rect, faction: &FactionId, placed: &Placed, lit: bool) {
    let plot = placed.plot;
    let foot = foot(area, plot);
    let space = footprint(ui, area, faction, plot);
    if lit {
        let glow = Color::new(1.0, 0.82, 0.36, 0.62);
        style::soft_ellipse(space.center() + vec2(0.0, space.h * 0.06), space.w * 0.80, space.h * 0.74, glow);
    }
    // Settles the building onto the ground.
    style::soft_ellipse(
        foot - vec2(-space.w * 0.04, space.h * 0.07),
        space.w * 0.60,
        (space.w * 0.17).min(space.h * 0.2),
        Color::new(0.03, 0.02, 0.0, shadow_strength(faction.as_str())),
    );
    match ui.art.building(faction, plot.key) {
        // Into exactly the box that answers the pointer, wherever the picture's foot is.
        Some(sprite) => draw_fit(sprite, space),
        // Without its painting a dwelling shows who lives there; anything else, its initial.
        None => match placed.tier.and_then(|tier| dweller(content, faction, tier)) {
            Some(unit) => {
                style::ground_shadow(foot - vec2(0.0, space.h * 0.05), space.w * 0.34);
                paint::unit_standing(ui, &unit, foot - vec2(0.0, space.h * 0.04), space.size() * 0.86, false);
            }
            None => paint::stand_in(ui, placed.name, space),
        },
    }
}

/// A name on a dark plate floating over a building.
fn name_plate(ui: &Ui, area: Rect, over: Rect, name: &str) {
    let w = ui.title_width(name, SMALL + 3.0) + ui.s(34.0);
    let h = ui.s(34.0);
    let margin = ui.s(10.0);
    let x = (over.center().x - w / 2.0).min(area.right() - margin - w).max(area.x + margin);
    let y = (over.y + over.h * 0.06 - h).min(area.bottom() - margin - h).max(area.y + margin);
    let r = snap(Rect::new(x, y, w, h));
    style::drop_shadow(r, ui.s(8.0), ui.s(8.0), 0.5);
    style::round_rect(r, ui.s(8.0), Color::new(0.17, 0.10, 0.06, 0.95), Color::new(0.07, 0.04, 0.03, 0.95));
    style::round_ring(r, ui.s(8.0), ui.line(1.8), GOLD, style::BRASS_DARK);
    ui.title_centered(name, r, SMALL + 3.0, CREAM);
}

/// Plots whose foot is above this share of the picture's height form the back row.
const BACK_ROW: f32 = 0.66;

/// A bank of haze that lies over the back row and sets everything nearer apart from it.
fn haze(area: Rect, faction: &str) {
    let colour = match faction {
        "emberkin" => Color::new(0.46, 0.22, 0.17, 1.0),
        "tidewardens" => Color::new(0.72, 0.86, 0.90, 1.0),
        _ => Color::new(0.68, 0.78, 0.52, 1.0),
    };
    let (clear, thick) = (style::faded(colour, 0.0), style::faded(colour, 0.30));
    let band = |from: f32, to: f32| Rect::new(area.x, area.y + from * area.h, area.w, (to - from) * area.h);
    style::gradient(band(0.30, 0.57), clear, thick);
    style::gradient(band(0.57, 0.70), thick, clear);
}

/// Motes drifting up through the picture: sparks, spray or seeds, by faction.
fn motes(ui: &Ui, area: Rect, faction: &str, time: f32) {
    let colour = match faction {
        "emberkin" => Color::new(1.0, 0.62, 0.20, 1.0),
        "tidewardens" => Color::new(0.86, 0.97, 1.0, 1.0),
        _ => Color::new(0.86, 1.0, 0.56, 1.0),
    };
    for i in 0..34u32 {
        let seed = |salt| super::terrain::unit_noise(realm_core::Tile::new(i as i32, 3), salt);
        let rise = (time * (0.018 + 0.03 * seed(81)) + seed(82)).fract();
        let sway = (time * 0.8 + seed(83) * 6.0).sin() * 0.008;
        let at = vec2(area.x + (seed(84) * 0.96 + 0.02 + sway) * area.w, area.bottom() - rise * area.h * 0.75);
        let alpha = (rise * 6.0).min(1.0) * (1.0 - rise) * 0.8;
        let size = ui.s(2.0 + 3.0 * seed(85));
        style::soft_ellipse(at, size * 2.4, size * 2.4, style::faded(colour, alpha * 0.45));
        draw_circle(at.x, at.y, size * 0.5, style::faded(colour, alpha));
    }
}

/// Draws `town` into `area`; returns the tier of a dwelling clicked this frame.
pub fn draw(ui: &mut Ui, content: &Content, town: &Town, area: Rect) -> Option<u8> {
    let faction = &town.faction;
    let time = get_time() as f32;
    // The painted scene is cut to the frame by its own helper; everything on it stays inside.
    backdrop::scene(ui, &format!("town.{faction}"), area);
    // A little shade under the horizon seats the buildings.
    let shade = Color::new(0.04, 0.02, 0.02, 0.34);
    style::gradient(Rect::new(area.x, area.y + area.h * 0.62, area.w, area.h * 0.38), style::faded(shade, 0.0), shade);

    let buildings = placed(content, town);
    // The nearest building under the pointer wins.
    let hovered = buildings.iter().rposition(|b| ui.hovered(hit_box(footprint(ui, area, faction, b.plot))));
    let mut hazed = false;
    for (i, placed) in buildings.iter().enumerate() {
        if !hazed && placed.plot.y >= BACK_ROW {
            haze(area, faction.as_str());
            hazed = true;
        }
        building(ui, content, area, faction, placed, hovered == Some(i));
    }
    motes(ui, area, faction.as_str(), time);
    style::vignette(area, 0.34);
    style::brass_frame(snap(area), ui.line(2.0));

    let mut clicked = None;
    if let Some(placed) = hovered.and_then(|i| buildings.get(i)) {
        let space = footprint(ui, area, faction, placed.plot);
        name_plate(ui, area, space, placed.name);
        if let Some(tier) = placed.tier {
            if ui.take_click(hit_box(space)) {
                clicked = Some(tier);
            }
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plots_lie_inside_the_picture_and_run_back_to_front() {
        for p in PLOTS {
            assert!(p.x - p.w / 2.0 >= 0.0 && p.x + p.w / 2.0 <= 1.0, "{p:?}");
            assert!(p.y - p.h >= 0.0 && p.y <= 1.0, "{p:?}");
        }
        assert!(PLOTS.windows(2).all(|w| w[0].y <= w[1].y));
    }

    #[test]
    fn the_keep_stands_in_front_of_the_haze_and_something_behind_it() {
        let keep = PLOTS.iter().find(|p| p.key == "keep").unwrap();
        assert!(keep.y >= BACK_ROW);
        assert!(PLOTS.iter().filter(|p| p.y < BACK_ROW).count() >= 3);
    }

    #[test]
    fn the_keep_is_the_largest() {
        let keep = PLOTS.iter().find(|p| p.key == "keep").unwrap();
        assert!(PLOTS.iter().all(|p| p.w * p.h <= keep.w * keep.h));
    }

    #[test]
    fn every_building_of_the_content_has_a_plot_unless_it_is_an_upgrade() {
        let content = Content::load_embedded().unwrap();
        for b in &content.buildings {
            if let Some(key) = plot_key(&b.effect) {
                assert!(PLOTS.iter().any(|p| p.key == key), "{}", b.id);
            }
        }
    }
}
