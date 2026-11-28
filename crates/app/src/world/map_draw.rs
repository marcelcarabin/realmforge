//! Everything that stands on the adventure map: scenery, towns, objects, guards, heroes and
//! the planned path. Sizes are shares of a tile; whatever stands lower on screen is drawn
//! over what stands behind it.

use super::ambience;
use super::paint;
use super::terrain::{noise, unit_noise, value_noise};
use super::theme::{banner_pole, player_color};
use super::widgets::Ui;
use crate::art::Sprite;
use crate::style::{self, CREAM, GOLD, OUTLINE};
use macroquad::prelude::*;
use realm_adventure::{Map, MapObject, Terrain};
use realm_core::{FactionId, HeroDefId, PlayerId, Tile};

// --- Scenery ---------------------------------------------------------------------------------

/// One tree, peak or boulder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    /// The painted object, e.g. `tree.oak`.
    pub key: &'static str,
    /// Its foot, in tiles from the tile's top-left corner.
    pub foot: Vec2,
    /// The largest width and height, in tiles.
    pub size: Vec2,
    pub flip: bool,
}

/// Leaves room in front of something standing on the tile above: scenery at the back of
/// this tile is left out, and what stays is kept low.
pub fn clear_view(props: Vec<Prop>) -> Vec<Prop> {
    props
        .into_iter()
        .filter(|p| p.foot.y > 0.62)
        .map(|p| Prop { size: p.size * 0.74, ..p })
        .collect()
}

/// A tree standing by itself on open ground, sometimes with a smaller one behind it. No
/// two are quite the same size.
fn lone_trees(props: &mut Vec<Prop>, tile: Tile, key: &'static str, size: Vec2) {
    let roll = |salt| unit_noise(tile, salt);
    let at = |x: f32, y: f32, grown: f32, salt| Prop {
        key,
        foot: vec2(x, y),
        size: size * grown,
        flip: noise(tile, salt).is_multiple_of(2),
    };
    let (x, y) = (0.30 + 0.40 * roll(171), 0.68 + 0.28 * roll(172));
    if roll(174) < 0.28 {
        let aside = if x < 0.5 { 0.30 } else { -0.30 };
        props.push(at(x + aside, y - 0.26, 0.55 + 0.20 * roll(175), 176));
    }
    props.push(at(x, y, 0.74 + 0.52 * roll(177), 173));
}

/// Draws rises of the land back from something standing beside them: only the main one of
/// each tile stays, smaller and centred, so that it never swallows its neighbour. Trees are
/// narrow enough to stay as they are.
pub fn give_room(mut props: Vec<Prop>) -> Vec<Prop> {
    if props.last().is_some_and(|p| !p.key.starts_with("tree")) {
        props.drain(..props.len() - 1);
        for p in &mut props {
            p.size = p.size.min(vec2(1.0, 0.92));
            p.foot.x = 0.5;
        }
    }
    props
}

/// Where a forest tile's trees stand before they are shaken about.
const WOOD: [(f32, f32); 5] = [(0.24, 0.34), (0.74, 0.46), (0.44, 0.66), (0.18, 0.90), (0.76, 0.96)];

/// The trees, hill or peaks of `tile`. Roads stay clear.
pub fn scenery(map: &Map, tile: Tile) -> Vec<Prop> {
    let mut props = Vec::new();
    let Some(kind) = map.terrain(tile) else { return props };
    if map.has_road(tile) {
        return props;
    }
    let roll = |salt| unit_noise(tile, salt);
    let snowy = (-1..=1).any(|dy| {
        (-1..=1).any(|dx| map.terrain(Tile::new(tile.x + dx, tile.y + dy)) == Some(Terrain::Snow))
    });
    let mut add = |key, x: f32, y: f32, w: f32, h: f32, salt: u32| {
        props.push(Prop { key, foot: vec2(x, y), size: vec2(w, h), flip: noise(tile, salt).is_multiple_of(2) });
    };
    // A single tree or rock somewhere on the tile.
    let spot = |salt| (0.28 + 0.44 * roll(salt), 0.55 + 0.38 * roll(salt + 1));
    match kind {
        Terrain::Forest => {
            // Each stretch of wood is mostly one kind of tree, with strays.
            let stand = value_noise(vec2(tile.x as f32, tile.y as f32) * 0.27, 61);
            // Every other row is shifted and half the tiles are mirrored, so that no two
            // neighbours line their trees up into rows or columns.
            let shift = if tile.y.rem_euclid(2) == 0 { -0.13 } else { 0.13 };
            let mirrored = noise(tile, 98).is_multiple_of(2);
            for (i, (x, y)) in WOOD.into_iter().enumerate() {
                let i = i as u32;
                // Now and then a gap, so that the wood does not look planted.
                if i == 2 && unit_noise(tile, 99) < 0.4 {
                    continue;
                }
                let stray = unit_noise(tile, 100 + i) < 0.18;
                let key = if snowy {
                    "tree.snowpine"
                } else if (stand > 0.52) != stray {
                    "tree.pine"
                } else {
                    "tree.oak"
                };
                let grown = 0.74 + 0.50 * unit_noise(tile, 110 + i);
                let x = if mirrored { 1.0 - x } else { x };
                let jitter = vec2((unit_noise(tile, 120 + i) - 0.5) * 0.40, (unit_noise(tile, 130 + i) - 0.5) * 0.26);
                let foot_x = (x + shift + jitter.x).clamp(0.02, 0.98);
                add(key, foot_x, (y + jitter.y).clamp(0.12, 1.06), 0.74 * grown, 0.90 * grown, 140 + i);
            }
        }
        Terrain::Mountain => {
            let first = roll(150) < 0.5;
            let peak = |tall: bool| if tall { "mountain.1" } else { "mountain.2" };
            // Often a lesser peak stands behind and to one side, which breaks up the range.
            if roll(155) < 0.55 {
                let x = if roll(156) < 0.5 { 0.16 } else { 0.84 };
                let grown = 0.62 + 0.22 * roll(157);
                add(peak(!first), x, 0.56 + 0.12 * roll(158), 1.30 * grown, 1.20 * grown, 159);
            }
            let grown = 0.84 + 0.34 * roll(151);
            add(peak(first), 0.5 + (roll(152) - 0.5) * 0.34, 0.98 + (roll(153) - 0.5) * 0.20, 1.46 * grown, 1.36 * grown, 154);
        }
        Terrain::Hills => {
            // A mound on every tile reads as wallpaper: broad ones that run together, pairs,
            // boulders and open ground take turns.
            let (x, y) = spot(160);
            let pick = roll(162);
            let nudge = (roll(165) - 0.5) * 0.36;
            if pick < 0.30 {
                let grown = 0.90 + 0.30 * roll(166);
                add("hill.1", 0.5 + nudge, 0.78 + 0.22 * roll(167), 1.34 * grown, 0.90 * grown, 163);
            } else if pick < 0.46 {
                add("hill.1", 0.30 + nudge * 0.5, 0.50 + 0.12 * roll(168), 0.66, 0.46, 163);
                add("hill.1", 0.68 + nudge * 0.5, 0.88 + 0.10 * roll(169), 0.88, 0.60, 164);
            } else if pick < 0.60 {
                add("rock.1", x, y, 0.46, 0.34, 163);
            }
        }
        Terrain::Rock if roll(180) < 0.20 => {
            let (x, y) = spot(181);
            let grown = 0.80 + 0.40 * roll(183);
            add("stalagmite", x, y, 0.80 * grown, 0.78 * grown, 184);
        }
        Terrain::Fungus if roll(170) < 0.30 => {
            let (x, y) = spot(185);
            let grown = 0.75 + 0.40 * roll(187);
            add("glowcap", x, y, 0.56 * grown, 0.52 * grown, 188);
        }
        Terrain::CaveFloor if roll(170) < 0.025 => {
            let (x, y) = spot(189);
            add("rock.1", x, y, 0.40, 0.30, 191);
        }
        Terrain::Snow if roll(170) < 0.34 => lone_trees(&mut props, tile, "tree.snowpine", vec2(0.62, 0.84)),
        Terrain::Swamp if roll(170) < 0.40 => lone_trees(&mut props, tile, "tree.dead", vec2(0.70, 0.82)),
        Terrain::Sand if roll(170) < 0.09 => lone_trees(&mut props, tile, "tree.palm", vec2(0.70, 0.88)),
        Terrain::Grass if roll(170) < 0.035 => {
            let key = if snowy { "tree.snowpine" } else { "tree.oak" };
            lone_trees(&mut props, tile, key, vec2(0.56, 0.70));
        }
        _ => {}
    }
    props
}

/// The painting of a piece of scenery on a tile at `r`, with its foot point and height.
fn placed<'a>(ui: &Ui<'a>, r: Rect, prop: &Prop) -> Option<(&'a Sprite, Vec2, f32)> {
    let sprite = ui.art.object(prop.key)?;
    let max = prop.size * r.w;
    Some((sprite, r.point() + prop.foot * r.w, paint::fitted_height(sprite.size(), max.x, max.y)))
}

/// The contact shadow of a piece of scenery.
pub fn prop_shadow(ui: &Ui, r: Rect, prop: &Prop) {
    if let Some((sprite, foot, height)) = placed(ui, r, prop) {
        let wide = height * sprite.width() / sprite.height();
        let at = foot - vec2(-0.04 * r.w, 0.04 * r.w);
        if prop.key.starts_with("tree") {
            style::ground_shadow(at, wide * 0.38);
        } else {
            // Rises of the land grow out of it: only a faint, close shade.
            style::soft_ellipse(at, wide * 0.50, wide * 0.15, Color::new(0.02, 0.03, 0.0, 0.30));
        }
    }
}

/// Draws one piece of scenery on a tile at `r`.
pub fn prop(ui: &Ui, r: Rect, prop: &Prop) {
    if let Some((sprite, foot, height)) = placed(ui, r, prop) {
        crate::art::draw_anchored_tinted(sprite, foot, height, prop.flip, prop_tint(prop.key));
    }
}

/// Green trees and grassy mounds are painted bright: they are deepened to sit with the grass, so that
/// treasure and buildings stand out from the woods.
fn prop_tint(key: &str) -> Color {
    match key {
        "tree.oak" | "tree.pine" => Color::new(0.60, 0.68, 0.72, 1.0),
        "tree.palm" => Color::new(0.75, 0.80, 0.80, 1.0),
        "hill.1" => Color::new(0.66, 0.70, 0.70, 1.0),
        // Dim shapes in the dark: nothing a hero could mistake for treasure.
        "stalagmite" => Color::new(0.52, 0.46, 0.46, 1.0),
        _ => WHITE,
    }
}

// --- Tokens ----------------------------------------------------------------------------------

/// A contact shadow and a picture standing on it. Sizes are in tiles of width `px`.
fn token(ui: &Ui, key: &str, foot: Vec2, size: Vec2, px: f32) {
    let painted = ui.art.object(key);
    let max = size * px;
    let wide = painted.map_or(max.x * 0.8, |s| {
        paint::fitted_height(s.size(), max.x, max.y) * s.width() / s.height()
    });
    style::ground_shadow(foot - vec2(-0.03 * px, 0.06 * px), wide * 0.48);
    paint::standing(ui, painted, key, foot, max, false);
}

/// A small treasure on the ground: larger than plain scenery, ringed in dark ink and lit from
/// below, so that it stands out from grass and trees at any zoom.
fn treasure(ui: &Ui, key: &str, foot: Vec2, size: Vec2, px: f32) {
    let Some(painted) = ui.art.object(key) else {
        token(ui, key, foot, size, px);
        return;
    };
    let max = size * px;
    let height = paint::fitted_height(painted.size(), max.x, max.y);
    let wide = height * painted.width() / painted.height();
    // A pool of warm light under it, then its shadow.
    style::soft_ellipse(foot - vec2(0.0, 0.10 * px), wide * 0.70, wide * 0.30, Color::new(1.0, 0.86, 0.45, 0.30));
    style::ground_shadow(foot - vec2(-0.03 * px, 0.06 * px), wide * 0.48);
    let rim = (0.025 * px).clamp(1.0, 2.5);
    crate::art::draw_anchored_outlined(painted, foot, height, Color::new(0.08, 0.05, 0.03, 0.85), rim);
}

/// A town: much larger than its tile, so that it reads as a landmark.
pub fn town(ui: &Ui, r: Rect, faction: &FactionId, owner: Option<PlayerId>, time: f32) {
    let foot = vec2(r.center().x, r.bottom() + 0.10 * r.w);
    if let Some(owner) = owner {
        // A ring of the owner's colour on the ground.
        let colour = Color { a: 0.55, ..player_color(Some(owner)) };
        style::soft_ellipse(foot - vec2(0.0, 0.30 * r.w), 1.20 * r.w, 0.52 * r.w, colour);
    }
    token(ui, &format!("town.{faction}"), foot, vec2(2.70, 2.45), r.w);
    if let Some(owner) = owner {
        let at = foot + vec2(0.88, -0.12) * r.w;
        banner_pole(at, 1.05 * r.w, player_color(Some(owner)), time, 0.4);
    }
    // Only a town with an owner keeps its hearths smoking.
    if owner.is_some() {
        let phase = (foot.x + foot.y * 1.3) * 0.37;
        ambience::chimney_smoke(foot + vec2(-0.02, -1.50) * r.w, r.w, time, phase);
    }
}

/// A dark plate with a number or a size word, hung under a creature.
fn count_plaque(ui: &Ui, centre: Vec2, label: &str, px: f32) {
    // The text grows with the zoom, within what stays legible.
    let size = (px * 0.19 / ui.scale).clamp(15.0, 24.0);
    let h = ui.s(size + 3.0);
    let w = (ui.width_of(label, size) + ui.s(14.0)).max(h * 1.5);
    let plate = Rect::new((centre.x - w / 2.0).round(), (centre.y - h / 2.0).round(), w.round(), h.round());
    style::drop_shadow(plate, h * 0.35, ui.s(4.0), 0.45);
    style::round_rect(plate, h * 0.35, Color::new(0.17, 0.09, 0.07, 0.96), Color::new(0.06, 0.035, 0.03, 0.96));
    style::round_ring(plate, h * 0.35, ui.line(1.6), style::GOLD, style::BRASS_DARK);
    ui.text_centered(label, plate, size, CREAM);
}

/// How many stand guard on the tile at `r`, as `label` says. Drawn after everything that
/// stands, so that no tree hides it.
pub fn guard_count(ui: &Ui, r: Rect, label: &str) {
    count_plaque(ui, vec2(r.center().x + 0.26 * r.w, r.bottom() - 0.05 * r.w), label, r.w);
}

/// A passing four-pointed glint.
fn glint(at: Vec2, size: f32, strength: f32) {
    let colour = Color::new(1.0, 0.97, 0.82, strength);
    style::soft_ellipse(at, size * 0.7, size * 0.7, Color { a: strength * 0.5, ..colour });
    for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
        let along = vec2(dx, dy) * size;
        let across = vec2(dy, dx) * size * 0.10;
        draw_triangle(at - along, at + across, at - across, colour);
        draw_triangle(at + along, at + across, at - across, colour);
    }
}

/// How far a boat bobs on the swell, up or down.
fn swell(time: f32, phase: f32, px: f32) -> Vec2 {
    vec2(0.0, (time * 1.6 + phase).sin() * 0.025 * px)
}

/// A boat on the water: a soft shade and rings of foam under the hull. `foot` is the
/// bottom of the hull and `length` its width in tiles of width `px`.
fn hull(ui: &Ui, foot: Vec2, length: f32, px: f32, time: f32, phase: f32) {
    let water = foot - vec2(0.0, 0.14 * px);
    let half = length * 0.5 * px;
    style::soft_ellipse(water, half * 1.05, half * 0.36, Color::new(0.01, 0.07, 0.12, 0.45));
    let ripple = 0.5 + 0.5 * (time * 2.0 + phase).sin();
    let foam = Color::new(0.86, 0.96, 1.0, 0.50 - 0.25 * ripple);
    ground_ring(water, vec2(half, half * 0.34) * (1.0 + 0.08 * ripple), ui.line(1.4), foam);
    let max = vec2(length, length) * px;
    paint::standing(ui, ui.art.object("boat"), "boat", foot + swell(time, phase, px), max, false);
}

/// Any object other than a town, on the tile at `r`.
pub fn object(ui: &Ui, tile: Tile, r: Rect, object: &MapObject, time: f32) {
    let px = r.w;
    let phase = unit_noise(tile, 7) * std::f32::consts::TAU;
    let foot = vec2(r.center().x, r.bottom() - 0.08 * px);
    match object {
        // Towns need their faction: see [`town`].
        MapObject::Town(_) => {}
        MapObject::Boat => hull(ui, foot + vec2(0.0, 0.04 * px), 1.22, px, time, phase),
        MapObject::Mine { kind, owner } => {
            let key = format!("mine.{}", paint::resource_key(*kind));
            let low = foot + vec2(0.0, 0.08 * px);
            token(ui, &key, low, vec2(1.42, 1.28), px);
            if let Some(owner) = owner {
                banner_pole(low + vec2(-0.55, -0.08) * px, 0.78 * px, player_color(Some(*owner)), time, phase);
            }
        }
        MapObject::Pile { kind, .. } => {
            let key = format!("pile.{}", paint::resource_key(*kind));
            treasure(ui, &key, foot, vec2(0.84, 0.70), px);
            let spark = (time * 1.3 + phase).sin();
            if spark > 0.9 {
                glint(foot + vec2(0.14, -0.40) * px, 0.14 * px, (spark - 0.9) * 10.0);
            }
        }
        MapObject::Chest { .. } => treasure(ui, "chest", foot, vec2(0.80, 0.72), px),
        MapObject::Shrine { .. } => {
            let pulse = 0.5 + 0.5 * (time * 1.8 + phase).sin();
            let glow = Color::new(0.45, 0.85, 1.0, 0.18 + 0.14 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.2 * px), 0.65 * px, 0.34 * px, glow);
            token(ui, "shrine", foot, vec2(0.96, 1.02), px);
        }
        MapObject::Deepway { .. } => {
            let pulse = 0.5 + 0.5 * (time * 1.7 + phase).sin();
            let glow = Color::new(1.0, 0.62, 0.22, 0.24 + 0.18 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.22 * px), 0.82 * px, 0.46 * px, glow);
            token(ui, "deepway", foot + vec2(0.0, 0.04 * px), vec2(1.34, 1.18), px);
        }
        MapObject::Portal { .. } => {
            let pulse = 0.5 + 0.5 * (time * 2.4 + phase).sin();
            let glow = Color::new(0.62, 0.40, 1.0, 0.28 + 0.22 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.22 * px), 0.80 * px, 0.46 * px, glow);
            token(ui, "portal", foot, vec2(1.18, 1.05), px);
        }
        MapObject::Lair { owner, .. } => {
            let low = foot + vec2(0.0, 0.06 * px);
            token(ui, "lair", low, vec2(1.50, 1.20), px);
            if let Some(owner) = owner {
                banner_pole(low + vec2(0.52, -0.10) * px, 0.78 * px, player_color(Some(*owner)), time, phase);
            }
        }
        MapObject::TradingPost => token(ui, "trading_post", foot + vec2(0.0, 0.04 * px), vec2(1.30, 1.10), px),
        MapObject::Observatory { .. } => token(ui, "observatory", foot, vec2(0.96, 1.46), px),
        MapObject::Wellspring { .. } => {
            let pulse = 0.5 + 0.5 * (time * 1.5 + phase).sin();
            let glow = Color::new(0.30, 0.95, 0.90, 0.16 + 0.12 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.22 * px), 0.70 * px, 0.36 * px, glow);
            token(ui, "wellspring", foot, vec2(1.10, 0.92), px);
        }
        MapObject::Relic { .. } => {
            let pulse = 0.5 + 0.5 * (time * 2.0 + phase).sin();
            let glow = Color::new(1.0, 0.80, 0.30, 0.20 + 0.18 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.28 * px), 0.56 * px, 0.40 * px, glow);
            token(ui, "relic", foot, vec2(0.70, 0.80), px);
            let spark = (time * 1.1 + phase).sin();
            if spark > 0.85 {
                glint(foot + vec2(0.12, -0.62) * px, 0.16 * px, (spark - 0.85) * 6.0);
            }
        }
        MapObject::Watermill { .. } => token(ui, "watermill", foot + vec2(0.0, 0.05 * px), vec2(1.40, 1.22), px),
        MapObject::Windmill { .. } => token(ui, "windmill", foot, vec2(1.20, 1.46), px),
        MapObject::Cave { owner, .. } => {
            let low = foot + vec2(0.0, 0.06 * px);
            token(ui, "creature_cave", low, vec2(1.50, 1.22), px);
            if let Some(owner) = owner {
                banner_pole(low + vec2(0.52, -0.10) * px, 0.78 * px, player_color(Some(*owner)), time, phase);
            }
        }
        MapObject::Hermit { .. } => token(ui, "hermit", foot, vec2(1.28, 1.20), px),
        MapObject::CharmFont { .. } => {
            let pulse = 0.5 + 0.5 * (time * 1.7 + phase).sin();
            let glow = Color::new(1.0, 0.86, 0.35, 0.16 + 0.12 * pulse);
            style::soft_ellipse(foot - vec2(0.0, 0.22 * px), 0.66 * px, 0.34 * px, glow);
            token(ui, "charm_font", foot, vec2(1.02, 1.06), px);
        }
        MapObject::Signpost { .. } => token(ui, "signpost", foot, vec2(0.74, 0.96), px),
        MapObject::Guard { unit, .. } => {
            let breathe = 1.0 + 0.012 * (time * 2.2 + phase).sin();
            style::soft_ellipse(foot - vec2(0.0, 0.05 * px), 0.52 * px, 0.20 * px, Color::new(0.75, 0.08, 0.02, 0.45));
            style::ground_shadow(foot - vec2(0.0, 0.05 * px), 0.36 * px);
            // Facing left, towards whoever comes down the road.
            paint::unit_standing(ui, unit, foot, vec2(1.18, 1.16 * breathe) * px, true);
        }
    }
}

/// A hero on the map.
pub struct HeroToken<'a> {
    pub def: &'a HeroDefId,
    pub faction: Option<FactionId>,
    pub owner: PlayerId,
    pub selected: bool,
    /// Aboard a boat.
    pub afloat: bool,
    /// Keeps neighbouring heroes out of step.
    pub phase: f32,
}

/// A hero in `r` under their owner's banner, mounted or aboard; the chosen one glows gold.
pub fn hero(ui: &Ui, r: Rect, token: HeroToken<'_>, time: f32) {
    let px = r.w;
    let foot = vec2(r.center().x, r.bottom() - 0.08 * px);
    let colour = player_color(Some(token.owner));
    let ground = foot - vec2(0.0, 0.06 * px);
    style::soft_ellipse(ground, 0.62 * px, 0.27 * px, Color { a: 0.75, ..colour });
    if token.selected {
        let breath = 1.0 + 0.06 * (time * 3.2).sin();
        style::soft_ellipse(ground, 0.86 * px * breath, 0.40 * px * breath, Color { a: 0.70, ..GOLD });
        ground_ring(ground, vec2(0.58, 0.25) * px * breath, ui.line(2.6), GOLD);
    }
    if token.afloat {
        sailing(ui, foot, token, colour, px, time);
        return;
    }
    style::ground_shadow(ground, 0.40 * px);
    // A standard carried behind the rider, flying clear above the horse.
    banner_pole(foot + vec2(-0.58, -0.14) * px, 1.26 * px, colour, time, token.phase);
    let painted = token.faction.as_ref().and_then(|f| ui.art.object(&format!("hero.{f}")));
    paint::standing(ui, painted, token.def.as_str(), foot, vec2(1.34, 1.40) * px, false);
}

/// A hero's boat: larger than an empty one, flying the owner's banner, with the hero's
/// likeness at the stern to tell whose it is.
fn sailing(ui: &Ui, foot: Vec2, token: HeroToken<'_>, colour: Color, px: f32, time: f32) {
    let bob = swell(time, token.phase, px);
    banner_pole(foot + bob + vec2(-0.52, -0.30) * px, 1.05 * px, colour, time, token.phase);
    hull(ui, foot, 1.48, px, time, token.phase);
    let side = 0.46 * px;
    let face = Rect::new(foot.x + 0.22 * px, foot.y + bob.y - 0.52 * px, side, side);
    let rim = ui.line(2.0);
    draw_rectangle(face.x - rim, face.y - rim, face.w + 2.0 * rim, face.h + 2.0 * rim, colour);
    paint::portrait(ui, token.def, face);
}

/// An oval outline lying on the ground.
fn ground_ring(centre: Vec2, radius: Vec2, width: f32, colour: Color) {
    const PIECES: usize = 40;
    let at = |i: usize| {
        let angle = i as f32 / PIECES as f32 * std::f32::consts::TAU;
        centre + vec2(angle.cos(), angle.sin()) * radius
    };
    for i in 0..PIECES {
        let (a, b) = (at(i), at(i + 1));
        draw_line(a.x, a.y, b.x, b.y, width, colour);
    }
}

const REACHABLE: Color = Color::new(0.80, 1.0, 0.36, 1.0);
const LATER: Color = Color::new(0.90, 0.86, 0.78, 0.70);

/// Marks on a step of the planned path, walking in direction `heading`.
pub fn footsteps(r: Rect, heading: Vec2, today: bool) {
    let px = r.w;
    let colour = if today { REACHABLE } else { LATER };
    let along = heading.normalize_or_zero();
    let across = vec2(-along.y, along.x);
    let centre = r.center() + vec2(0.0, 0.12 * px);
    style::soft_ellipse(centre, 0.20 * px, 0.20 * px, Color::new(0.0, 0.0, 0.0, 0.45 * colour.a));
    // A chevron pointing the way.
    for (grow, ink) in [(1.45, Color { a: colour.a * 0.9, ..OUTLINE }), (1.0, colour)] {
        let tip = centre + along * 0.12 * px * grow;
        for side in [-1.0, 1.0] {
            let wing = centre + (across * side * 0.11 - along * 0.07) * px * grow;
            let notch = centre - along * 0.005 * px * grow;
            draw_triangle(tip, wing, notch, ink);
        }
    }
}

/// The flag planted where the planned walk ends.
pub fn destination(r: Rect, today: bool, time: f32) {
    let px = r.w;
    let foot = vec2(r.center().x, r.bottom() - 0.18 * px);
    let colour = if today { REACHABLE } else { LATER };
    let breath = 1.0 + 0.10 * (time * 4.0).sin();
    style::soft_ellipse(foot, 0.46 * px * breath, 0.22 * px * breath, Color { a: 0.55, ..colour });
    ground_ring(foot, vec2(0.34, 0.15) * px * breath, (0.035 * px).max(2.0), colour);
    banner_pole(foot, 0.72 * px, Color { a: 1.0, ..colour }, time, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wood_has_several_trees_and_a_road_none() {
        let mut map = Map::filled(3, 3, Terrain::Forest);
        let here = Tile::new(1, 1);
        assert!(scenery(&map, here).len() >= 3);
        assert_eq!(scenery(&map, here), scenery(&map, here));
        map.set_road(here, true);
        assert!(scenery(&map, here).is_empty());
    }

    #[test]
    fn neighbouring_woods_do_not_line_their_trees_up() {
        let map = Map::filled(8, 8, Terrain::Forest);
        let first = |x, y| scenery(&map, Tile::new(x, y))[0].foot.x;
        let column: Vec<f32> = (0..8).map(|y| first(3, y)).collect();
        let spread = column.iter().copied().fold(f32::MIN, f32::max) - column.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread > 0.4, "{column:?}");
    }

    #[test]
    fn hills_vary_and_leave_some_ground_open() {
        let map = Map::filled(12, 12, Terrain::Hills);
        let counts: std::collections::HashSet<usize> = (0..144)
            .map(|i| scenery(&map, Tile::new(i % 12, i / 12)).len())
            .collect();
        assert_eq!(counts, [0, 1, 2].into());
    }

    #[test]
    fn mountains_beside_something_shrink_to_one_and_woods_stay() {
        let peaks = Map::filled(12, 3, Terrain::Mountain);
        for x in 0..12 {
            let room = give_room(scenery(&peaks, Tile::new(x, 1)));
            assert_eq!(room.len(), 1);
            assert!(room[0].size.x <= 1.0 && room[0].foot.x == 0.5);
        }
        let wood = scenery(&Map::filled(3, 3, Terrain::Forest), Tile::new(1, 1));
        assert_eq!(give_room(wood.clone()), wood);
        assert!(give_room(Vec::new()).is_empty());
    }

    #[test]
    fn lone_trees_differ_in_size_and_some_come_in_pairs() {
        let bog = Map::filled(12, 12, Terrain::Swamp);
        let stands: Vec<Vec<Prop>> = (0..144)
            .map(|i| scenery(&bog, Tile::new(i % 12, i / 12)))
            .filter(|s| !s.is_empty())
            .collect();
        assert!(stands.iter().any(|s| s.len() == 2));
        let widths: Vec<f32> = stands.iter().filter_map(|s| s.last()).map(|p| p.size.x).collect();
        let spread = widths.iter().copied().fold(f32::MIN, f32::max) - widths.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread > 0.25, "{spread}");
        // The nearer tree is listed last and stands lower.
        assert!(stands.iter().all(|s| s.windows(2).all(|w| w[0].foot.y < w[1].foot.y)));
    }

    #[test]
    fn a_clear_view_keeps_only_low_scenery_at_the_front() {
        let map = Map::filled(3, 3, Terrain::Forest);
        let all = scenery(&map, Tile::new(1, 1));
        let low = clear_view(all.clone());
        assert!(!low.is_empty() && low.len() < all.len());
        assert!(low.iter().all(|p| p.foot.y > 0.62 && p.size.y < 0.8));
    }

    #[test]
    fn trees_suit_their_ground_and_stand_on_their_own_tile() {
        let snow = Map::filled(8, 8, Terrain::Snow);
        let wood = Map::filled(8, 8, Terrain::Forest);
        for y in 0..8 {
            for x in 0..8 {
                let tile = Tile::new(x, y);
                assert!(scenery(&snow, tile).iter().all(|p| p.key == "tree.snowpine"));
                for p in scenery(&wood, tile) {
                    assert!(p.key == "tree.oak" || p.key == "tree.pine");
                    assert!((0.0..=1.1).contains(&p.foot.x) && (0.0..=1.1).contains(&p.foot.y), "{p:?}");
                }
            }
        }
    }
}
