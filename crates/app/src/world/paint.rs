//! Pictures: the painted art where there is some, a drawn stand-in where there is not.

use super::format::resource_name;
use super::widgets::Ui;
use crate::art::{draw_anchored, draw_cover, draw_fit, Sprite};
use crate::style;
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{FactionId, HeroDefId, ResourceKind, UnitId};

/// How tall a `size` picture may stand to fit in a box `max_w` by `max_h`.
pub fn fitted_height(size: Vec2, max_w: f32, max_h: f32) -> f32 {
    max_h.min(max_w * size.y / size.x.max(1.0))
}

/// The letter that stands for `name`: the first of its last dotted part.
fn initial(name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    last.chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "?".to_string(), |c| c.to_uppercase().collect())
}

/// What is drawn where a painting is missing: a dark brass-rimmed medallion bearing the
/// initial of `name`, standing in the square that fits `r`.
pub fn stand_in(ui: &Ui, name: &str, r: Rect) {
    let side = r.w.min(r.h) * 0.78;
    let disc = Rect::new(r.center().x - side / 2.0, r.bottom() - side - r.h * 0.04, side, side);
    style::round_rect(disc, side / 2.0, Color::new(0.30, 0.21, 0.14, 0.96), Color::new(0.10, 0.07, 0.05, 0.96));
    style::round_ring(disc, side / 2.0, (side * 0.06).max(1.0), style::GOLD, style::BRASS_DARK);
    ui.title_centered(&initial(name), disc, side * 0.55 / ui.scale, style::CREAM);
}

/// A picture standing with its anchor on `foot`, no larger than `max`.
pub fn standing(ui: &Ui, painted: Option<&Sprite>, name: &str, foot: Vec2, max: Vec2, flip: bool) {
    match painted {
        Some(sprite) => {
            let height = fitted_height(sprite.size(), max.x, max.y);
            draw_anchored(sprite, foot, height, flip);
        }
        None => {
            let side = max.x.min(max.y) * 0.82;
            stand_in(ui, name, Rect::new(foot.x - side / 2.0, foot.y - side, side, side));
        }
    }
}

/// A picture as large as fits inside `r`.
pub fn fit(ui: &Ui, painted: Option<&Sprite>, name: &str, r: Rect) {
    match painted {
        Some(sprite) => draw_fit(sprite, r),
        None => stand_in(ui, name, r),
    }
}

/// A creature standing on `foot`.
pub fn unit_standing(ui: &Ui, id: &UnitId, foot: Vec2, max: Vec2, flip: bool) {
    standing(ui, ui.art.unit(id), id.as_str(), foot, max, flip);
}

/// A creature fitted into `r`; an upgraded one wears a gold chevron in the top left corner.
pub fn unit(ui: &Ui, id: &UnitId, r: Rect) {
    fit(ui, ui.art.unit(id), id.as_str(), r);
    if crate::art::upgraded_from(id).is_some() {
        upgrade_badge(ui, vec2(r.x + r.w * 0.14, r.y + r.h * 0.16), (r.w.min(r.h) * 0.13).max(ui.s(6.0)));
    }
}

/// A gold double chevron centred on `at`, `size` wide on each side: the mark of an upgraded
/// creature.
pub fn upgrade_badge(ui: &Ui, at: Vec2, size: f32) {
    let disc = size * 1.25;
    draw_circle(at.x, at.y, disc + ui.line(1.5), style::OUTLINE);
    draw_circle(at.x, at.y, disc, Color::new(0.30, 0.10, 0.06, 0.95));
    for (dy, colour) in [(-size * 0.28, style::GOLD), (size * 0.32, style::faded(style::GOLD, 0.8))] {
        let y = at.y + dy;
        let w = size * 0.62;
        let pen = (size * 0.24).max(1.5);
        draw_line(at.x - w, y + w * 0.55, at.x, y - w * 0.15, pen, colour);
        draw_line(at.x, y - w * 0.15, at.x + w, y + w * 0.55, pen, colour);
    }
}

/// The key of a resource's painted pile, mine and icon.
pub fn resource_key(kind: ResourceKind) -> String {
    resource_name(kind).to_lowercase()
}

/// A resource's icon fitted into a square centred on `centre`.
pub fn resource(ui: &Ui, kind: ResourceKind, centre: Vec2, side: f32) {
    let r = Rect::new(centre.x - side / 2.0, centre.y - side / 2.0, side, side);
    let key = format!("pile.{}", resource_key(kind));
    fit(ui, ui.art.object(&key), &key, r);
}

/// A hero's face filling the square-ish `r`.
pub fn portrait(ui: &Ui, def: &HeroDefId, r: Rect) {
    match ui.art.portrait(def) {
        Some(sprite) => draw_cover(sprite, r),
        None => {
            style::gradient(r, Color::new(0.24, 0.17, 0.22, 1.0), Color::new(0.34, 0.20, 0.14, 1.0));
            stand_in(ui, def.as_str(), r);
        }
    }
}

/// A faction's town as a small picture.
pub fn town_icon(ui: &Ui, faction: &FactionId, r: Rect) {
    let painted = ui.art.object(&format!("town.{faction}"));
    fit(ui, painted, faction.as_str(), r);
}

/// The faction a hero hails from, if the content knows them.
pub fn hero_faction(content: &Content, def: &HeroDefId) -> Option<FactionId> {
    content.hero(def).map(|d| d.faction.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_bears_the_initial_of_the_last_part_of_a_name() {
        assert_eq!(initial("emberkin.anvilguard"), "A");
        assert_eq!(initial("pile.gold"), "G");
        assert_eq!(initial("Drover's Tavern"), "D");
        assert_eq!(initial(""), "?");
    }

    #[test]
    fn a_picture_is_limited_by_whichever_side_of_the_box_it_reaches_first() {
        assert_eq!(fitted_height(vec2(100.0, 200.0), 300.0, 100.0), 100.0);
        assert_eq!(fitted_height(vec2(200.0, 100.0), 100.0, 100.0), 50.0);
    }
}
