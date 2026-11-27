//! Puts pictures of creatures and heroes on screen: painted art where there is some, the old
//! sprites where there is not.

use super::fx::{self, Effect};
use super::paint::faded;
use super::theme::{creature_height, head_crop};
use crate::art::{self, Art, Sprite};
use crate::sprites::{SpriteRef, Sprites};
use macroquad::prelude::*;
use realm_combat::Side;
use realm_core::{HeroDefId, UnitId};

/// The two places pictures come from.
#[derive(Clone, Copy)]
pub struct Pictures<'a> {
    pub art: &'a Art,
    pub sprites: &'a Sprites,
}

/// Painted creatures face right, so the defender, on the right, is mirrored.
pub fn painted_flip(side: Side) -> bool {
    side == Side::Defender
}

/// The old atlas faces left, so it mirrors the other side.
fn atlas_flip(side: Side) -> bool {
    side == Side::Attacker
}

/// Draws an old sprite `height` tall with its bottom centre at `feet`.
fn old_stand(art: &SpriteRef<'_>, feet: Vec2, height: f32, flip: bool, effect: Effect) {
    let size = art.size * (height / art.size.y.max(1.0));
    fx::with(effect, || {
        draw_texture_ex(
            art.texture,
            feet.x - size.x * 0.5,
            feet.y - size.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                source: Some(art.frames[0]),
                flip_x: flip,
                ..Default::default()
            },
        );
    });
}

/// One creature as it is to be drawn on the field.
#[derive(Clone, Copy)]
pub struct Figure<'a> {
    pub id: &'a UnitId,
    pub side: Side,
    pub large: bool,
    /// Width of a hex, which sets the creature's size.
    pub hex_width: f32,
}

impl Figure<'_> {
    /// Draws the creature with its foot point on `foot`.
    pub fn draw(&self, pictures: Pictures, foot: Vec2, effect: Effect) {
        match pictures.art.unit(self.id) {
            Some(sprite) => {
                let height = creature_height(sprite.size(), self.hex_width, self.large);
                fx::with(effect, || {
                    art::draw_anchored(sprite, foot, height, painted_flip(self.side));
                });
            }
            None => {
                let height = self.hex_width * if self.large { 1.8 } else { 1.25 };
                old_stand(
                    &pictures.sprites.unit(self.id),
                    foot,
                    height,
                    atlas_flip(self.side),
                    effect,
                );
            }
        }
    }
}

/// A creature's head and shoulders inside the circle at `centre` of `radius`.
pub fn creature_bust(pictures: Pictures, id: &UnitId, side: Side, centre: Vec2, radius: f32) {
    let clip = Effect::clipped(centre, radius);
    match pictures.art.unit(id) {
        Some(sprite) => {
            let flip = painted_flip(side);
            let size = sprite.size();
            let (foot, height) = head_crop(size, sprite.anchor(), centre, radius * 2.0);
            // The picture is mirrored about its foot point; move the foot so that the same
            // part of the creature stays in the window.
            let scale = height / size.y.max(1.0);
            let left = foot.x - sprite.anchor().x * scale;
            let foot = if flip {
                let mirrored_left = 2.0 * centre.x - (left + size.x * scale);
                vec2(mirrored_left + (size.x - sprite.anchor().x) * scale, foot.y)
            } else {
                foot
            };
            fx::with(clip, || art::draw_anchored(sprite, foot, height, flip));
        }
        None => old_stand(
            &pictures.sprites.unit(id),
            centre + vec2(0.0, radius * 0.72),
            radius * 1.5,
            atlas_flip(side),
            clip,
        ),
    }
}

/// A square portrait filling the circle at `centre` of `radius`.
fn painted_bust(sprite: &Sprite, centre: Vec2, radius: f32) {
    let r = Rect::new(
        centre.x - radius,
        centre.y - radius,
        radius * 2.0,
        radius * 2.0,
    );
    fx::with(Effect::clipped(centre, radius), || {
        art::draw_cover(sprite, r);
    });
}

/// A hero's portrait inside a circle.
pub fn hero_bust(pictures: Pictures, id: &HeroDefId, side: Side, centre: Vec2, radius: f32) {
    match pictures.art.portrait(id) {
        Some(sprite) => painted_bust(sprite, centre, radius),
        None => old_stand(
            &pictures.sprites.hero(id),
            centre + vec2(0.0, radius * 0.68),
            radius * 1.4,
            atlas_flip(side),
            Effect {
                wash: faded(WHITE, 0.0),
                ..Effect::clipped(centre, radius)
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_face_their_enemy_in_both_kinds_of_art() {
        assert!(!painted_flip(Side::Attacker) && painted_flip(Side::Defender));
        assert!(atlas_flip(Side::Attacker) && !atlas_flip(Side::Defender));
    }
}
