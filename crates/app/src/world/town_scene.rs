//! The picture of a town: the faction's painted landscape with each standing building on its
//! own plot around the keep. Pointing at a building lights its outline and names it; a click
//! does what the building is for, and the right button shows its card.
//!
//! Plots are given as shares of the picture, so the town keeps its composition at any size.

use super::shipyard;
use super::backdrop;
use super::cards;
use super::inspect::{self, Card};
use super::paint;
use super::town::effect_lines;
use super::widgets::{snap, Ui, SMALL, TINY};
use crate::art::{draw_fit, draw_fit_tinted, fitted, Sprite};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{FactionId, UnitId};
use realm_game::GameSession;
use realm_town::{can_build, Town};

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
pub const PLOTS: [Plot; 16] = [
    plot("dwelling_4", 0.108, 0.545, 0.205, 0.390),
    plot("dwelling_7", 0.884, 0.550, 0.225, 0.480),
    plot("mage", 0.280, 0.575, 0.190, 0.460),
    plot("hall", 0.730, 0.590, 0.235, 0.440),
    plot("keep", 0.500, 0.735, 0.430, 0.680),
    plot("dwelling_5", 0.130, 0.750, 0.245, 0.320),
    plot("dwelling_6", 0.868, 0.762, 0.255, 0.345),
    // In front of the great sanctum's left wing, between it and the keep.
    plot("rumor_hall", 0.745, 0.765, 0.105, 0.215),
    // Its mirror, left of the keep.
    plot("shipyard", 0.255, 0.770, 0.130, 0.200),
    plot("forge", 0.470, 0.800, 0.150, 0.190),
    plot("market", 0.690, 0.836, 0.230, 0.255),
    plot("tavern", 0.362, 0.848, 0.160, 0.222),
    plot("dwelling_1", 0.115, 0.962, 0.215, 0.250),
    plot("dwelling_3", 0.878, 0.968, 0.225, 0.255),
    plot("dwelling_2", 0.292, 0.978, 0.215, 0.240),
    plot("fort", 0.570, 0.990, 0.265, 0.275),
];

/// The art key of the plot a building stands on; dwelling upgrades have none of their own
/// and show as the dwelling they improve.
pub fn plot_key(effect: &BuildingEffect) -> Option<String> {
    Some(match effect {
        BuildingEffect::Dwelling { tier } => format!("dwelling_{tier}"),
        BuildingEffect::Income(_) => "hall".into(),
        BuildingEffect::SpellGuild { .. } => "mage".into(),
        BuildingEffect::Fort { .. } | BuildingEffect::Fortification { .. } => "fort".into(),
        BuildingEffect::Market => "market".into(),
        BuildingEffect::Tavern => "tavern".into(),
        BuildingEffect::ForgeYard => "forge".into(),
        BuildingEffect::DwellingUpgrade { .. } => return None,
        BuildingEffect::Ledger => "rumor_hall".into(),
        BuildingEffect::Shipyard => "shipyard".into(),
    })
}

/// What a click on the picture asks the town screen to do.
#[derive(Clone, Debug)]
pub enum Action {
    /// Recruit at the dwelling of this tier.
    Recruit(u8),
    /// Open the list of buildings.
    Build,
    Spells,
    Market,
    Hire,
    Forge,
    /// Open the Whisper Ledger.
    Ledger,
    /// Show this card until the next click.
    Card(Box<Card>),
}

/// A building to draw.
struct Placed<'a> {
    plot: Plot,
    /// The building that names the plot; `None` only for the keep.
    building: Option<&'a BuildingDef>,
    name: &'a str,
    /// The dwelling's tier, if this is one.
    tier: Option<u8>,
    /// Not built yet but could be today: drawn as a faint outline.
    ghost: bool,
}

/// Whether `building` belongs in towns of `faction`.
fn of_faction(building: &BuildingDef, faction: &FactionId) -> bool {
    building.faction.as_ref().is_none_or(|f| f == faction)
}

/// What stands in `town`, back to front. Where several buildings share a plot, the last one
/// the content lists (the grandest) names it. The keep is always there. An empty plot shows
/// the outline of a building that could go up on it today.
fn placed<'a>(session: &'a GameSession, town: &'a Town) -> Vec<Placed<'a>> {
    let content = &session.content;
    let stock = session.world.player(session.world.current_player).map(|p| p.resources).unwrap_or_default();
    let rules = session.rules();
    let on = |b: &BuildingDef, key: &str| of_faction(b, &town.faction) && plot_key(&b.effect).as_deref() == Some(key);
    PLOTS
        .into_iter()
        .filter_map(|plot| {
            let built = content.buildings.iter().rev().find(|b| on(b, plot.key) && town.has_building(&b.id));
            let ghost = built.is_none()
                && plot.key != "keep"
                && !town.built_today;
            let here = built.or_else(|| {
                ghost
                    .then(|| {
                        content.buildings.iter().find(|b| {
                            // A shipyard is only ever offered to a town by the water.
                            on(b, plot.key) && shipyard::offered(session, town, b) && can_build(town, &b.id, &stock, &rules).is_ok()
                        })
                    })
                    .flatten()
            });
            let tier = match here.map(|b| b.effect) {
                Some(BuildingEffect::Dwelling { tier }) => Some(tier),
                _ => None,
            };
            let name = match here {
                Some(building) => building.name.as_str(),
                None if plot.key == "keep" => town.name.split(" (").next().unwrap_or(&town.name),
                None => return None,
            };
            Some(Placed { plot, building: here, name, tier, ghost: built.is_none() && here.is_some() })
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

/// The middle part of a footprint: what pointing at a building without a painting hits.
fn hit_box(r: Rect) -> Rect {
    Rect::new(r.x + r.w * 0.12, r.y + r.h * 0.12, r.w * 0.76, r.h * 0.88)
}

/// Whether `at` lies on the painted shape of the building on `plot` (its box if unpainted).
fn hits(ui: &Ui, area: Rect, faction: &FactionId, plot: Plot, at: Vec2) -> bool {
    let space = footprint(ui, area, faction, plot);
    match ui.art.building(faction, plot.key) {
        Some(sprite) => {
            let r = fitted(sprite, space);
            sprite.solid_at((at - r.point()) / r.size())
        }
        None => hit_box(space).contains(at),
    }
}

/// The index of the nearest building whose shape is under `at`: plots run back to front, so
/// the last hit is the one in front.
fn hit<'a>(ui: &Ui, area: Rect, faction: &FactionId, buildings: &[Placed<'a>], at: Vec2) -> Option<usize> {
    if !area.contains(at) {
        return None;
    }
    buildings.iter().rposition(|b| hits(ui, area, faction, b.plot, at))
}

/// The shape of `sprite` in `colour`, drawn at each of `steps` offsets `radius` away: behind
/// the picture this rims its silhouette.
fn rim(sprite: &Sprite, r: Rect, radius: f32, steps: usize, colour: Color) {
    let shape = sprite.silhouette();
    for i in 0..steps {
        let turn = i as f32 / steps as f32 * std::f32::consts::TAU;
        let at = r.point() + vec2(turn.cos(), turn.sin()) * radius;
        draw_texture_ex(shape, at.x, at.y, colour, DrawTextureParams { dest_size: Some(r.size()), ..Default::default() });
    }
}

fn building(ui: &Ui, content: &Content, area: Rect, faction: &FactionId, placed: &Placed, lit: bool) {
    let plot = placed.plot;
    let foot = foot(area, plot);
    let space = footprint(ui, area, faction, plot);
    let sprite = ui.art.building(faction, plot.key);
    if lit {
        // A soft warm halo, then a glowing rim hugging the painted shape.
        let halo = Color::new(1.0, 0.78, 0.34, 0.30);
        style::soft_ellipse(space.center() + vec2(0.0, space.h * 0.06), space.w * 0.74, space.h * 0.68, halo);
        if let Some(sprite) = sprite {
            let r = fitted(sprite, space);
            rim(sprite, r, ui.s(7.0), 16, Color::new(1.0, 0.70, 0.25, 0.16));
            rim(sprite, r, ui.s(3.5), 16, Color::new(1.0, 0.86, 0.48, 0.34));
            rim(sprite, r, ui.s(1.6), 12, Color::new(1.0, 0.95, 0.72, 0.55));
        }
    }
    if placed.ghost {
        // A plan of what could stand here: a pale shape with the painting faint inside it.
        match sprite {
            Some(sprite) => {
                let r = fitted(sprite, space);
                let pale = if lit { 0.30 } else { 0.16 };
                rim(sprite, r, ui.s(1.4), 12, Color::new(0.98, 0.92, 0.76, pale + 0.12));
                draw_texture_ex(
                    sprite.silhouette(),
                    r.x,
                    r.y,
                    Color::new(0.30, 0.24, 0.18, pale + 0.14),
                    DrawTextureParams { dest_size: Some(r.size()), ..Default::default() },
                );
                draw_fit_tinted(sprite, space, Color::new(0.95, 0.90, 0.80, if lit { 0.50 } else { 0.30 }));
            }
            None => paint::stand_in(ui, placed.name, space),
        }
        return;
    }
    // Settles the building onto the ground.
    style::soft_ellipse(
        foot - vec2(-space.w * 0.04, space.h * 0.07),
        space.w * 0.60,
        (space.w * 0.17).min(space.h * 0.2),
        Color::new(0.03, 0.02, 0.0, shadow_strength(faction.as_str())),
    );
    match sprite {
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

/// What a click on `placed` would do, in a few words.
fn hint(content: &Content, faction: &FactionId, placed: &Placed) -> String {
    if placed.ghost {
        return "Can be built today: click to plan".to_string();
    }
    let Some(building) = placed.building else { return "Click for the town's card".to_string() };
    match building.effect {
        BuildingEffect::Dwelling { tier } => match dweller(content, faction, tier).and_then(|u| content.unit(&u)) {
            Some(unit) => format!("Click to recruit {}", unit.name),
            None => "Click to recruit".to_string(),
        },
        BuildingEffect::Income(_) => "Click to plan construction".to_string(),
        BuildingEffect::SpellGuild { .. } => "Click for the guild's spells".to_string(),
        BuildingEffect::Market => "Click to trade".to_string(),
        BuildingEffect::Tavern => "Click to hire a hero (2500 gold)".to_string(),
        BuildingEffect::ForgeYard => "Click to buy war machines".to_string(),
        BuildingEffect::Fort { .. } | BuildingEffect::Fortification { .. } => "Click for the defences".to_string(),
        BuildingEffect::Ledger => "Click for the Whisper Ledger".to_string(),
        BuildingEffect::Shipyard => "Click to build a boat".to_string(),
        BuildingEffect::DwellingUpgrade { .. } => String::new(),
    }
}

/// A name, and a line on what a click does, on a dark plate floating over a building.
fn name_plate(ui: &Ui, area: Rect, over: Rect, name: &str, hint: &str) {
    let w = ui.title_width(name, SMALL + 3.0).max(ui.width_of(hint, TINY)) + ui.s(34.0);
    let h = ui.s(if hint.is_empty() { 34.0 } else { 54.0 });
    let margin = ui.s(10.0);
    let x = (over.center().x - w / 2.0).min(area.right() - margin - w).max(area.x + margin);
    let y = (over.y + over.h * 0.06 - h).min(area.bottom() - margin - h).max(area.y + margin);
    let r = snap(Rect::new(x, y, w, h));
    style::drop_shadow(r, ui.s(8.0), ui.s(8.0), 0.5);
    style::round_rect(r, ui.s(8.0), Color::new(0.17, 0.10, 0.06, 0.95), Color::new(0.07, 0.04, 0.03, 0.95));
    style::round_ring(r, ui.s(8.0), ui.line(1.8), GOLD, style::BRASS_DARK);
    ui.title_centered(name, Rect::new(r.x, r.y, r.w, ui.s(34.0)), SMALL + 3.0, CREAM);
    if !hint.is_empty() {
        ui.text_centered(hint, Rect::new(r.x, r.y + ui.s(28.0), r.w, ui.s(22.0)), TINY, TAN);
    }
}

/// The card a click on the defences shows: the grandest of them, and how far the walls go.
fn defences_card(session: &GameSession, town: &Town, building: &BuildingDef) -> Card {
    let mut card = cards::building(session, town, building, effect_lines(session, town.id, building));
    let level = session
        .content
        .buildings
        .iter()
        .filter(|b| town.has_building(&b.id))
        .filter_map(|b| match b.effect {
            BuildingEffect::Fortification { level } => Some(level),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    card.kind = match level {
        0 => "Defences: no stone walls yet".to_string(),
        n => format!("Defences: fortification level {n} of 3"),
    };
    card.note = match level {
        0 => "An attack on the town is fought in the open field.".to_string(),
        _ => "An attack on the town becomes a siege of its walls.".to_string(),
    };
    card
}

/// What a click on `placed` does.
fn action(session: &GameSession, town: &Town, placed: &Placed) -> Option<Action> {
    if placed.ghost {
        return Some(Action::Build);
    }
    let me = session.world.current_player;
    let Some(building) = placed.building else { return Some(Action::Card(Box::new(cards::town(session, town, me)))) };
    Some(match building.effect {
        BuildingEffect::Dwelling { tier } => Action::Recruit(tier),
        BuildingEffect::Income(_) => Action::Build,
        BuildingEffect::SpellGuild { .. } => Action::Spells,
        BuildingEffect::Market => Action::Market,
        BuildingEffect::Tavern => Action::Hire,
        BuildingEffect::ForgeYard => Action::Forge,
        BuildingEffect::Fort { .. } | BuildingEffect::Fortification { .. } => {
            Action::Card(Box::new(defences_card(session, town, building)))
        }
        BuildingEffect::Ledger => Action::Ledger,
        // The build list holds the "Build boat" button.
        BuildingEffect::Shipyard => Action::Build,
        BuildingEffect::DwellingUpgrade { .. } => return None,
    })
}

/// The right-click card of `placed`.
fn inspection(session: &GameSession, town: &Town, placed: &Placed) -> Card {
    match placed.building {
        Some(b) if matches!(b.effect, BuildingEffect::Fort { .. } | BuildingEffect::Fortification { .. }) && !placed.ghost => {
            defences_card(session, town, b)
        }
        Some(b) => cards::building(session, town, b, effect_lines(session, town.id, b)),
        None => cards::town(session, town, session.world.current_player),
    }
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

/// Keeps what is drawn next inside `r` (window points), or anywhere with `None`.
fn clip(r: Option<Rect>) {
    let dpi = screen_dpi_scale();
    // SAFETY: only the drawing state of the current frame is changed, on the main thread.
    let gl = unsafe { get_internal_gl() };
    gl.quad_gl.scissor(r.map(|r| {
        let (x, y) = ((r.x * dpi).round() as i32, (r.y * dpi).round() as i32);
        (x, y, (r.right() * dpi).round() as i32 - x, (r.bottom() * dpi).round() as i32 - y)
    }));
}

/// Draws `town` into `area`; returns what a click on a building asks for this frame.
pub fn draw(ui: &mut Ui, session: &GameSession, town: &Town, area: Rect) -> Option<Action> {
    let content = &session.content;
    let faction = &town.faction;
    let time = get_time() as f32;
    // The painted scene is cut to the frame by its own helper; everything on it stays inside.
    backdrop::scene(ui, &format!("town.{faction}"), area);
    // A little shade under the horizon seats the buildings.
    let shade = Color::new(0.04, 0.02, 0.02, 0.34);
    style::gradient(Rect::new(area.x, area.y + area.h * 0.62, area.w, area.h * 0.38), style::faded(shade, 0.0), shade);

    let buildings = placed(session, town);
    let hovered = hit(ui, area, faction, &buildings, ui.mouse);
    // Glows and shadows spread past the plots; the frame keeps them in the picture.
    clip(Some(area));
    let mut hazed = false;
    for (i, placed) in buildings.iter().enumerate() {
        if !hazed && placed.plot.y >= BACK_ROW {
            haze(area, faction.as_str());
            hazed = true;
        }
        building(ui, content, area, faction, placed, hovered == Some(i));
    }
    motes(ui, area, faction.as_str(), time);
    clip(None);
    style::vignette(area, 0.34);
    style::brass_frame(snap(area), ui.line(2.0));

    let placed = hovered.and_then(|i| buildings.get(i))?;
    let space = footprint(ui, area, faction, placed.plot);
    name_plate(ui, area, space, placed.name, &hint(content, faction, placed));
    if inspect::held() {
        inspect::offer_card(inspection(session, town, placed));
    }
    if ui.take_click(area) {
        return action(session, town, placed);
    }
    None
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
    fn only_a_town_by_the_water_shows_a_shipyard_to_build() {
        use realm_adventure::Terrain;
        use realm_core::{Controller, Tile};
        let mut s = crate::world::flow::tests::session(&[Controller::Human, Controller::Human]);
        let (id, at) = s.towns.iter().find(|t| t.owner == Some(s.world.current_player)).map(|t| (t.id, t.position)).unwrap();
        for dy in -2..=2 {
            for dx in -2..=2 {
                s.world.map.set_terrain(Tile::new(at.x + dx, at.y + dy), Terrain::Grass);
            }
        }
        s.world.players[0].resources.timber = 100;
        let shows = |s: &GameSession| placed(s, s.town(id).unwrap()).iter().any(|p| p.plot.key == "shipyard");
        assert!(!shows(&s), "inland");
        s.world.map.set_terrain(Tile::new(at.x + 2, at.y), Terrain::Water);
        assert!(shows(&s), "by the water");
    }

    #[test]
    fn every_building_of_the_content_has_a_plot_unless_it_is_an_upgrade() {
        let content = Content::load_embedded().unwrap();
        for b in &content.buildings {
            match plot_key(&b.effect) {
                Some(key) => assert!(PLOTS.iter().any(|p| p.key == key), "{}", b.id),
                None => assert!(matches!(b.effect, BuildingEffect::DwellingUpgrade { .. }), "{}", b.id),
            }
        }
    }

    #[test]
    fn every_plot_has_a_painting_for_every_faction() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/art/manifest.txt");
        let manifest = std::fs::read_to_string(root).unwrap();
        let content = Content::load_embedded().unwrap();
        for faction in &content.factions {
            for p in PLOTS {
                let id = format!("building/{}.{} ", faction.id, p.key);
                assert!(manifest.lines().any(|l| l.starts_with(&id)), "{id}");
            }
        }
    }
}
