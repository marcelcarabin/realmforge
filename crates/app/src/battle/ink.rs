//! Text in the game's two pixel fonts, snapped to whole pixels.

use crate::sprites::Sprites;
use macroquad::prelude::*;

/// Which font to write with.
#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Title,
}

/// A pen: one font at one size.
#[derive(Clone, Copy)]
pub struct Pen<'a> {
    font: Option<&'a Font>,
    size: u16,
}

impl<'a> Pen<'a> {
    pub fn new(sprites: &'a Sprites, face: Face, size: f32) -> Self {
        let font = match face {
            Face::Body => sprites.body_font(),
            Face::Title => sprites.title_font(),
        };
        Self {
            font,
            size: size.round().max(9.0) as u16,
        }
    }

    pub fn width(&self, s: &str) -> f32 {
        measure_text(s, self.font, self.size, 1.0).width
    }

    /// Writes with the baseline at `y`, starting at `x`.
    pub fn left(&self, s: &str, x: f32, y: f32, color: Color) {
        draw_text_ex(
            s,
            x.round(),
            y.round(),
            TextParams {
                font: self.font,
                font_size: self.size,
                color,
                ..Default::default()
            },
        );
    }

    pub fn centered(&self, s: &str, x: f32, y: f32, color: Color) {
        self.left(s, x - self.width(s) * 0.5, y, color);
    }

    /// Like [`Pen::left`] with a dark drop shadow, for text over wood or grass.
    pub fn shadowed(&self, s: &str, x: f32, y: f32, color: Color) {
        let drop = (f32::from(self.size) / 14.0).round().max(1.0);
        let dark = Color::new(0.06, 0.03, 0.01, 0.85 * color.a);
        self.left(s, x + drop, y + drop, dark);
        self.left(s, x, y, color);
    }

    pub fn centered_shadowed(&self, s: &str, x: f32, y: f32, color: Color) {
        self.shadowed(s, x - self.width(s) * 0.5, y, color);
    }

    /// Cuts `s` short with dots so that it fits in `width`.
    pub fn fitted(&self, s: &str, width: f32) -> String {
        if self.width(s) <= width {
            return s.to_owned();
        }
        let mut short = s.to_owned();
        while !short.is_empty() && self.width(&format!("{short}...")) > width {
            short.pop();
        }
        format!("{short}...")
    }
}
