//! Text in the game's two fonts, snapped to whole pixels.

use macroquad::prelude::*;
use std::cell::OnceCell;

/// The game's two fonts; one that fails to parse is `None`, and macroquad's own stands in.
#[derive(Clone)]
pub struct Fonts {
    title: Option<Font>,
    body: Option<Font>,
}

fn parse(bytes: &[u8]) -> Option<Font> {
    let mut font = load_ttf_font_from_bytes(bytes)
        .map_err(|e| eprintln!("battle: cannot load a font: {e}"))
        .ok()?;
    font.set_filter(FilterMode::Linear);
    Some(font)
}

impl Fonts {
    /// The fonts, parsed on first use: call only once the window exists.
    pub fn load() -> Fonts {
        thread_local! {
            static FONTS: OnceCell<Fonts> = const { OnceCell::new() };
        }
        FONTS.with(|cell| {
            cell.get_or_init(|| Fonts {
                title: parse(include_bytes!(
                    "../../assets/font-alegreya/AlegreyaSansSC-Bold.ttf"
                )),
                body: parse(include_bytes!(
                    "../../assets/font-alegreya/AlegreyaSans-Medium.ttf"
                )),
            })
            .clone()
        })
    }
}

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
    pub fn new(fonts: &'a Fonts, face: Face, size: f32) -> Self {
        let font = match face {
            Face::Body => fonts.body.as_ref(),
            Face::Title => fonts.title.as_ref(),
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

    /// Centred, with a dark edge all round, for text over the painted field.
    pub fn outlined(&self, s: &str, x: f32, y: f32, color: Color) {
        let left = x - self.width(s) * 0.5;
        let edge = (f32::from(self.size) / 14.0).max(1.0);
        let dark = Color::new(0.07, 0.03, 0.01, color.a);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
            self.left(s, left + dx * edge, y + dy * edge, dark);
        }
        self.left(s, left, y, color);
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
