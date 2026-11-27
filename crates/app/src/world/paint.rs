//! Pictures: the painted art where there is some, the old sprites where there is not.

use super::format::resource_name;
use super::widgets::Ui;
use crate::art::{draw_anchored, draw_cover, draw_fit, Sprite};
use crate::sprites::SpriteRef;
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{FactionId, HeroDefId, ResourceKind, UnitId};

/// How tall a `size` picture may stand to fit in a box `max_w` by `max_h`.
pub fn fitted_height(size: Vec2, max_w: f32, max_h: f32) -> f32 {
    max_h.min(max_w * size.y / size.x.max(1.0))
}

/// Draws an old sprite as large as fits `r` at a whole scale, standing on its bottom edge.
pub fn old_sprite(ui: &Ui, sprite: &SpriteRef<'_>, r: Rect, tint: Color) {
    let scale = (r.w / sprite.size.x).min(r.h / sprite.size.y).floor().max(1.0);
    let size = sprite.size * scale;
    let at = vec2(r.center().x - size.x / 2.0, r.bottom() - size.y);
    ui.old.draw_sprite(sprite, at.x.round(), at.y.round(), scale, 0.0, tint);
}

/// A picture standing with its anchor on `foot`, no larger than `max`; `old` stands in when
/// there is no painting.
pub fn standing(ui: &Ui, painted: Option<&Sprite>, old: impl FnOnce() -> OldArt, foot: Vec2, max: Vec2, flip: bool) {
    match painted {
        Some(sprite) => {
            let height = fitted_height(sprite.size(), max.x, max.y);
            draw_anchored(sprite, foot, height, flip);
        }
        None => {
            let side = max.x.min(max.y) * 0.82;
            old().draw(ui, Rect::new(foot.x - side / 2.0, foot.y - side, side, side));
        }
    }
}

/// A picture as large as fits inside `r`; `old` stands in when there is no painting.
pub fn fit(ui: &Ui, painted: Option<&Sprite>, old: impl FnOnce() -> OldArt, r: Rect) {
    match painted {
        Some(sprite) => draw_fit(sprite, r),
        None => old().draw(ui, r),
    }
}

/// Which old sprite stands in for a painting.
pub enum OldArt {
    Unit(UnitId),
    Hero(HeroDefId),
    Town(FactionId),
    Resource(ResourceKind),
    Mine(ResourceKind),
    Chest,
    Shrine,
    Portal,
}

impl OldArt {
    pub fn draw(&self, ui: &Ui, r: Rect) {
        let sprite = match self {
            OldArt::Unit(id) => ui.old.unit(id),
            OldArt::Hero(id) => ui.old.hero(id),
            OldArt::Town(faction) => ui.old.town(faction),
            OldArt::Resource(kind) => ui.old.resource_icon(*kind),
            OldArt::Mine(kind) => ui.old.mine(*kind),
            OldArt::Chest => ui.old.chest(),
            OldArt::Shrine => ui.old.shrine(),
            OldArt::Portal => ui.old.portal(),
        };
        old_sprite(ui, &sprite, r, WHITE);
    }
}

/// A creature standing on `foot`.
pub fn unit_standing(ui: &Ui, id: &UnitId, foot: Vec2, max: Vec2, flip: bool) {
    standing(ui, ui.art.unit(id), || OldArt::Unit(id.clone()), foot, max, flip);
}

/// A creature fitted into `r`.
pub fn unit(ui: &Ui, id: &UnitId, r: Rect) {
    fit(ui, ui.art.unit(id), || OldArt::Unit(id.clone()), r);
}

/// The key of a resource's painted pile, mine and icon.
pub fn resource_key(kind: ResourceKind) -> String {
    resource_name(kind).to_lowercase()
}

/// A resource's icon fitted into a square centred on `centre`.
pub fn resource(ui: &Ui, kind: ResourceKind, centre: Vec2, side: f32) {
    let r = Rect::new(centre.x - side / 2.0, centre.y - side / 2.0, side, side);
    let painted = ui.art.object(&format!("pile.{}", resource_key(kind)));
    fit(ui, painted, || OldArt::Resource(kind), r);
}

/// A hero's face filling the square-ish `r`.
pub fn portrait(ui: &Ui, def: &HeroDefId, r: Rect) {
    match ui.art.portrait(def) {
        Some(sprite) => draw_cover(sprite, r),
        None => {
            crate::style::gradient(r, Color::new(0.24, 0.17, 0.22, 1.0), Color::new(0.34, 0.20, 0.14, 1.0));
            let inner = Rect::new(r.x + r.w * 0.08, r.y + r.h * 0.06, r.w * 0.84, r.h * 0.88);
            OldArt::Hero(def.clone()).draw(ui, inner);
        }
    }
}

/// A faction's town as a small picture.
pub fn town_icon(ui: &Ui, faction: &FactionId, r: Rect) {
    let painted = ui.art.object(&format!("town.{faction}"));
    fit(ui, painted, || OldArt::Town(faction.clone()), r);
}

/// The faction a hero hails from, if the content knows them.
pub fn hero_faction(content: &Content, def: &HeroDefId) -> Option<FactionId> {
    content.hero(def).map(|d| d.faction.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_limited_by_whichever_side_of_the_box_it_reaches_first() {
        assert_eq!(fitted_height(vec2(100.0, 200.0), 300.0, 100.0), 100.0);
        assert_eq!(fitted_height(vec2(200.0, 100.0), 100.0, 100.0), 50.0);
    }
}
