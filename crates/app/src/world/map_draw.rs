//! The tokens on the adventure map: towns, objects, guards, heroes and the planned path.
//!
//! Everything is placed relative to a tile rectangle whose side is a whole multiple of the
//! sixteen art pixels in a tile.

use super::terrain::noise;
use super::theme::player_color;
use super::widgets::Ui;
use crate::sprites::SpriteRef;
use crate::style::{self, BRASS, CREAM, GOLD, OUTLINE};
use macroquad::prelude::*;
use realm_adventure::MapObject;
use realm_core::{FactionId, HeroDefId, PlayerId, Tile};
use std::collections::HashMap;

/// Where the foot of a creature standing on tile `r` goes.
fn foot(r: Rect, scale: f32) -> Vec2 {
    vec2(r.x + r.w / 2.0, r.bottom() - scale)
}

/// Draws `sprite` standing on a point, at a whole art scale in screen pixels.
fn stand(ui: &Ui, sprite: &SpriteRef<'_>, at: Vec2, scale: f32, time: f32, tint: Color) {
    ui.sprite(sprite, at - vec2(8.0, 16.0) * scale, scale, time, tint);
}

/// A flag on a pole planted at `base`, flying in the owner's colour.
fn flag_pole(ui: &Ui, base: Vec2, owner: PlayerId, pole: f32, scale: f32, time: f32) {
    let flag = ui.art.flag();
    // The flag art's pole is its fourth column and reaches the bottom of its cell.
    let at = base - vec2(3.5 * scale, 16.0 * scale + pole * scale);
    if pole > 0.0 {
        let top = base.y - pole * scale - scale;
        draw_rectangle(at.x + 2.0 * scale, top, 3.0 * scale, pole * scale + scale, OUTLINE);
        draw_rectangle(at.x + 3.0 * scale, top, scale, pole * scale, Color::from_rgba(117, 113, 97, 255));
    }
    ui.sprite(&flag, at, scale, time, player_color(Some(owner)));
}

/// A town: larger than its tile, so that it reads as a landmark.
pub fn town(ui: &Ui, r: Rect, faction: &FactionId, owner: Option<PlayerId>, time: f32) {
    let scale = r.w / 16.0;
    let big = scale + (scale / 2.0).ceil();
    let base = vec2(r.x + r.w / 2.0, r.bottom());
    ui.shadow(base - vec2(0.0, 2.0 * big), 8.0 * big);
    if let Some(owner) = owner {
        flag_pole(ui, base + vec2(6.5 * big, -9.0 * big), owner, 0.0, scale, time);
    }
    stand(ui, &ui.art.town(faction), base, big, 0.0, WHITE);
}

/// A small dark plate with a number, hung on the lower right of a tile.
fn count_plaque(ui: &Ui, r: Rect, count: u32) {
    let scale = r.w / 16.0;
    // The text grows with the zoom, within what stays legible.
    let size = (5.5 * scale).clamp(14.0, 28.0) / ui.scale;
    let label = count.to_string();
    let w = ui.width_of(&label, size) + 3.0 * scale;
    let h = ui.s(size) * 0.78 + scale;
    let plate = Rect::new((r.right() - w + scale).round(), (r.bottom() - h + scale).round(), w.round(), h.round());
    let px = (scale / 2.0).floor().max(1.0);
    draw_rectangle(plate.x - px, plate.y - px, plate.w + 2.0 * px, plate.h + 2.0 * px, OUTLINE);
    draw_rectangle(plate.x, plate.y, plate.w, plate.h, BRASS);
    draw_rectangle(plate.x + px, plate.y + px, plate.w - 2.0 * px, plate.h - 2.0 * px, Color::new(0.13, 0.07, 0.07, 1.0));
    ui.text_centered(&label, plate, size, CREAM);
}

/// Any object other than a town.
pub fn object(ui: &Ui, tile: Tile, r: Rect, object: &MapObject, time: f32) {
    let scale = r.w / 16.0;
    let small = (scale - 1.0).max(1.0);
    let phase = (noise(tile, 7) % 1000) as f32 / 1000.0;
    let ground = foot(r, scale);
    let lay = |sprite: SpriteRef<'_>, radius: f32, time: f32| {
        ui.shadow(ground - vec2(0.0, 2.0 * scale), radius * scale);
        stand(ui, &sprite, ground, scale, time, WHITE);
    };
    match object {
        // Towns need their faction: see [`town`].
        MapObject::Town(_) => {}
        MapObject::Mine { kind, owner } => {
            lay(ui.art.mine(*kind), 8.0, 0.0);
            if let Some(owner) = owner {
                flag_pole(ui, vec2(r.right() - 4.0 * scale, r.y + 12.0 * scale), *owner, 0.0, small, time);
            }
        }
        MapObject::Pile { kind, .. } => {
            lay(ui.art.pile(*kind), 6.0, 0.0);
            // A passing glint, so that loose treasure catches the eye.
            let spark = (time * 1.3 + phase * std::f32::consts::TAU).sin();
            if spark > 0.93 {
                let at = (r.point() + vec2(11.0, 4.0) * scale).round();
                draw_rectangle(at.x - scale, at.y, 3.0 * scale, scale, WHITE);
                draw_rectangle(at.x, at.y - scale, scale, 3.0 * scale, WHITE);
            }
        }
        MapObject::Chest { .. } => lay(ui.art.chest(), 6.0, 0.0),
        MapObject::Shrine { .. } => {
            lay(ui.art.shrine(), 6.0, time + phase);
            if noise(tile, 8).is_multiple_of(3) {
                let at = vec2(r.right() - 2.0 * scale, r.bottom());
                stand(ui, &ui.art.shrine_guardian(), at, small, time + phase, WHITE);
            }
        }
        MapObject::Guard { unit, count } => {
            ui.shadow(ground - vec2(0.0, scale), 6.0 * scale);
            stand(ui, &ui.art.unit(unit), ground - vec2(scale, 0.0), scale, time + phase, WHITE);
            count_plaque(ui, r, *count);
        }
        MapObject::Portal { .. } => {
            let pulse = 0.5 + 0.5 * (time * 2.4 + phase * 6.0).sin();
            let centre = r.center();
            draw_circle(centre.x, centre.y, (6.0 + 2.0 * pulse) * scale, Color::new(0.55, 0.35, 1.0, 0.22));
            lay(ui.art.portal(), 6.0, time + phase);
        }
    }
}

/// Gold one-pixel outlines of hero sprites, made on first use from the sprite's own pixels.
#[derive(Default)]
pub struct Outlines(HashMap<String, [Texture2D; 2]>);

/// An 18x18 picture holding only the pixels just outside the shape in `frame` of `sheet`.
fn outline_of(sheet: &Image, frame: Rect) -> Image {
    let solid = |x: i32, y: i32| {
        (0..16).contains(&x)
            && (0..16).contains(&y)
            && sheet.get_pixel(frame.x as u32 + x as u32, frame.y as u32 + y as u32).a > 0.5
    };
    let mut out = Image::gen_image_color(18, 18, BLANK);
    for y in -1..17 {
        for x in -1..17 {
            let beside = [(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|(dx, dy)| solid(x + dx, y + dy));
            if !solid(x, y) && beside {
                out.set_pixel((x + 1) as u32, (y + 1) as u32, WHITE);
            }
        }
    }
    out
}

impl Outlines {
    fn get(&mut self, def: &HeroDefId, sprite: &SpriteRef<'_>) -> &[Texture2D; 2] {
        self.0.entry(def.to_string()).or_insert_with(|| {
            let sheet = sprite.texture.get_texture_data();
            sprite.frames.map(|frame| {
                let texture = Texture2D::from_image(&outline_of(&sheet, frame));
                texture.set_filter(FilterMode::Nearest);
                texture
            })
        })
    }
}

/// A hero on the map.
pub struct HeroToken<'a> {
    pub def: &'a HeroDefId,
    pub owner: PlayerId,
    pub selected: bool,
    /// Keeps neighbouring heroes out of step.
    pub phase: f32,
}

/// A hero standing in `r`, their owner's flag behind them; the chosen one glows gold.
pub fn hero(ui: &Ui, r: Rect, token: HeroToken<'_>, outlines: &mut Outlines, time: f32) {
    let scale = (r.w / 16.0).round().max(1.0);
    let ground = foot(r, scale);
    let colour = player_color(Some(token.owner));
    if token.selected {
        let breath = 1.0 + 0.07 * (time * 3.2).sin();
        for (radius, alpha) in [(12.5, 0.14), (10.5, 0.20), (8.5, 0.30)] {
            let radius = radius * scale * breath;
            draw_ellipse(ground.x, ground.y - 2.0 * scale, radius, radius * 0.5, 0.0, Color { a: alpha, ..GOLD });
        }
    }
    ui.shadow(ground - vec2(0.0, scale), 7.0 * scale);
    draw_ellipse(ground.x, ground.y - scale, 6.0 * scale, 2.4 * scale, 0.0, Color { a: 0.75, ..colour });
    flag_pole(ui, ground + vec2(-8.0 * scale, -scale), token.owner, 9.0, scale, time + token.phase);

    // The idle bob lifts by exactly one art pixel.
    let lift = if style::bob(time, token.phase) > 0.35 { scale } else { 0.0 };
    let sprite = ui.art.hero(token.def);
    let at = (ground - vec2(8.0 * scale - scale, 16.0 * scale + lift)).round();
    ui.sprite(&sprite, at, scale, time + token.phase, WHITE);
    if token.selected {
        let frame = ((time + token.phase).max(0.0) / 0.5) as usize % 2;
        let outline = &outlines.get(token.def, &sprite)[frame];
        let params = DrawTextureParams { dest_size: Some(Vec2::splat(18.0 * scale)), ..Default::default() };
        draw_texture_ex(outline, at.x - scale, at.y - scale, GOLD, params);
    }
}

const REACHABLE: Color = Color::new(0.72, 1.0, 0.34, 1.0);
const LATER: Color = Color::new(0.86, 0.82, 0.74, 0.62);

/// A pair of footprints on a step of the planned path, walking in direction `heading`.
pub fn footsteps(r: Rect, heading: Vec2, today: bool) {
    let scale = r.w / 16.0;
    let colour = if today { REACHABLE } else { LATER };
    let along = heading.normalize_or_zero();
    let across = vec2(-along.y, along.x);
    for (forward, side) in [(-2.2, -1.7), (2.2, 1.7)] {
        let at = r.center() + (along * forward + across * side) * scale;
        // Snapped to the art grid of the tile.
        let snapped = r.point() + ((at - r.point()) / scale).round() * scale;
        let (x, y) = (snapped.x - scale, snapped.y - scale);
        let ink = Color { a: colour.a * 0.9, ..OUTLINE };
        draw_rectangle(x - scale, y, 4.0 * scale, 2.0 * scale, ink);
        draw_rectangle(x, y - scale, 2.0 * scale, 4.0 * scale, ink);
        draw_rectangle(x, y, 2.0 * scale, 2.0 * scale, colour);
    }
}

/// The flag planted where the planned walk ends.
pub fn destination(ui: &Ui, r: Rect, today: bool, time: f32) {
    let scale = r.w / 16.0;
    let ground = foot(r, scale);
    ui.shadow(ground - vec2(0.0, scale), 5.0 * scale);
    let colour = if today { REACHABLE } else { LATER };
    let lift = if style::bob(time * 1.6, 0.0) > 0.0 { scale } else { 0.0 };
    let flag = ui.art.flag();
    ui.sprite(&flag, ground - vec2(5.0 * scale, 16.0 * scale + lift), scale, time, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_rings_the_shape_without_covering_it() {
        let mut sheet = Image::gen_image_color(32, 16, BLANK);
        sheet.set_pixel(0, 0, RED);
        let out = outline_of(&sheet, Rect::new(0.0, 0.0, 16.0, 16.0));
        // The lone pixel sits at (1, 1) of the padded picture.
        assert_eq!(out.get_pixel(1, 1).a, 0.0);
        for (x, y) in [(0, 1), (2, 1), (1, 0), (1, 2)] {
            assert_eq!(out.get_pixel(x, y).a, 1.0, "{x},{y}");
        }
        assert_eq!(out.get_pixel(0, 0).a, 0.0);
    }
}
