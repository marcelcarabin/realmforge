//! Puts pictures of creatures and heroes on screen. A picture that is missing is replaced by
//! a plain drawn figure, so a battle can always be fought.

use super::fx::{self, Effect};
use super::ink::Fonts;
use super::paint::{disc, fan, rgb};
use super::theme::{bust_raise, creature_height, head_crop};
use crate::art::{self, Art, Sprite};
use macroquad::prelude::*;
use realm_combat::Side;
use realm_core::{HeroDefId, MachineKind, UnitId};

/// What the battle is drawn with.
#[derive(Clone, Copy)]
pub struct Pictures<'a> {
    pub art: &'a Art,
    pub fonts: &'a Fonts,
}

/// Painted creatures face right, so the defender, on the right, is mirrored.
pub fn painted_flip(side: Side) -> bool {
    side == Side::Defender
}

/// A hooded shape `height` tall standing on `feet`, for a picture that is missing.
fn stand_in(feet: Vec2, height: f32, effect: Effect) {
    let (light, dark) = (rgb(126, 116, 104), rgb(52, 46, 42));
    fx::with(effect, || {
        let shoulders = feet - vec2(0.0, height * 0.52);
        let cloak: Vec<_> = [
            vec2(-0.30, 0.0),
            vec2(-0.20, -0.46),
            vec2(0.0, -0.62),
            vec2(0.20, -0.46),
            vec2(0.30, 0.0),
        ]
        .into_iter()
        .map(|p| (feet + p * height, dark))
        .collect();
        fan(feet - vec2(0.0, height * 0.28), light, &cloak);
        disc(
            shoulders - vec2(0.0, height * 0.28),
            height * 0.20,
            light,
            dark,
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
    /// Set for a war machine, drawn from shapes when it has no picture.
    pub machine: Option<MachineKind>,
}

impl Figure<'_> {
    /// Draws the creature with its foot point on `foot`.
    pub fn draw(&self, pictures: Pictures, foot: Vec2, effect: Effect) {
        if let Some(kind) = self.machine {
            let height = self.hex_width * 0.95;
            let mirrored = painted_flip(self.side);
            fx::with(effect, || crate::machine_art::draw_with(pictures.art, kind, foot, height, mirrored));
            return;
        }
        match pictures.art.unit(self.id) {
            Some(sprite) => {
                let height = creature_height(sprite.size(), self.hex_width, self.large);
                fx::with(effect, || {
                    art::draw_anchored(sprite, foot, height, painted_flip(self.side));
                });
            }
            None => {
                let share = if self.large { 1.4 } else { 1.0 };
                stand_in(foot, self.hex_width * share, effect);
            }
        }
    }
}

/// A creature's head and shoulders inside the circle at `centre` of `radius`.
pub fn creature_bust(pictures: Pictures, id: &UnitId, side: Side, centre: Vec2, radius: f32) {
    let clip = Effect::clipped(centre, radius);
    if let Some(kind) = machine_of(id) {
        let foot = centre + vec2(0.0, radius * 0.62);
        fx::with(clip, || {
            crate::machine_art::draw_with(pictures.art, kind, foot, radius * 1.5, painted_flip(side));
        });
        return;
    }
    match pictures.art.unit(id) {
        Some(sprite) => {
            let flip = painted_flip(side);
            let size = sprite.size();
            let (foot, height) = head_crop(size, sprite.anchor(), centre, radius * 2.0);
            let foot = foot - vec2(0.0, bust_raise(&id.0) * radius * 2.0);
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
        None => stand_in(centre + vec2(0.0, radius * 0.72), radius * 1.6, clip),
    }
}

/// The machine a battle unit id names, for pictures that only have the id.
fn machine_of(id: &UnitId) -> Option<MachineKind> {
    MachineKind::ALL
        .into_iter()
        .find(|&k| &realm_combat::machine_stats(k).id == id)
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
pub fn hero_bust(pictures: Pictures, id: &HeroDefId, centre: Vec2, radius: f32) {
    match pictures.art.portrait(id) {
        Some(sprite) => painted_bust(sprite, centre, radius),
        None => stand_in(
            centre + vec2(0.0, radius * 0.72),
            radius * 1.6,
            Effect::clipped(centre, radius),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_face_their_enemy() {
        assert!(!painted_flip(Side::Attacker) && painted_flip(Side::Defender));
    }
}
