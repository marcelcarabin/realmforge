//! Full-screen scenery: the painted backdrops, and a code-painted country of ridges under an
//! evening sky wherever a backdrop is missing.

use super::terrain::value_noise;
use super::widgets::Ui;
use crate::art::draw_cover;
use crate::style::{self, mix};
use macroquad::prelude::*;

/// The colours of a code-painted country.
#[derive(Clone, Copy)]
pub struct Palette {
    sky_top: Color,
    sky_low: Color,
    sun: Color,
    far: Color,
    near: Color,
    ground: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

/// The colours that suit a backdrop key: `menu` or `town.<faction>`.
pub fn palette(key: &str) -> Palette {
    match key {
        "town.emberkin" => Palette {
            sky_top: rgb(38, 20, 34),
            sky_low: rgb(196, 88, 42),
            sun: rgb(255, 168, 72),
            far: rgb(112, 52, 50),
            near: rgb(40, 24, 26),
            ground: rgb(74, 52, 46),
        },
        "town.tidewardens" => Palette {
            sky_top: rgb(60, 118, 178),
            sky_low: rgb(190, 222, 226),
            sun: rgb(255, 244, 208),
            far: rgb(112, 156, 176),
            near: rgb(40, 96, 112),
            ground: rgb(176, 158, 112),
        },
        "town.thornfolk" => Palette {
            sky_top: rgb(46, 84, 78),
            sky_low: rgb(208, 214, 146),
            sun: rgb(255, 238, 168),
            far: rgb(82, 118, 80),
            near: rgb(28, 58, 38),
            ground: rgb(78, 104, 50),
        },
        _ => Palette {
            sky_top: rgb(28, 34, 66),
            sky_low: rgb(226, 138, 88),
            sun: rgb(255, 214, 138),
            far: rgb(112, 86, 112),
            near: rgb(34, 34, 46),
            ground: rgb(48, 58, 44),
        },
    }
}

/// A ridge line across `r`: its crest wanders around `base` (a share of the height).
fn ridge(r: Rect, base: f32, swing: f32, roughness: f32, salt: u32, top: Color, bottom: Color) {
    const STEPS: usize = 96;
    let crest = |i: usize| {
        let x = i as f32 / STEPS as f32;
        let broad = value_noise(vec2(x * roughness, 0.5), salt) - 0.5;
        let fine = value_noise(vec2(x * roughness * 4.0, 1.5), salt + 1) - 0.5;
        vec2(r.x + x * r.w, r.y + (base + (broad + fine * 0.28) * swing) * r.h)
    };
    for i in 0..STEPS {
        let (a, b) = (crest(i), crest(i + 1));
        style::quad([a, b, vec2(b.x, r.bottom()), vec2(a.x, r.bottom())], [top, top, bottom, bottom]);
    }
}

/// Sky, sun and three ridges over open ground, filling `r`.
pub fn landscape(r: Rect, p: Palette) {
    let horizon = r.y + r.h * 0.56;
    style::gradient(Rect::new(r.x, r.y, r.w, horizon - r.y), p.sky_top, p.sky_low);
    style::gradient(Rect::new(r.x, horizon, r.w, r.bottom() - horizon), p.sky_low, p.ground);
    let sun = vec2(r.x + r.w * 0.68, r.y + r.h * 0.38);
    for (radius, alpha) in [(0.42, 0.28), (0.20, 0.42), (0.075, 0.90)] {
        style::soft_ellipse(sun, r.h * radius, r.h * radius, style::faded(p.sun, alpha));
    }
    ridge(r, 0.46, 0.20, 5.0, 11, mix(p.far, p.sky_low, 0.35), mix(p.far, p.sky_low, 0.15));
    ridge(r, 0.55, 0.16, 4.0, 23, p.far, mix(p.far, p.near, 0.45));
    ridge(r, 0.64, 0.11, 3.0, 37, mix(p.near, p.ground, 0.25), p.ground);
    style::gradient(
        Rect::new(r.x, r.y + r.h * 0.70, r.w, r.h * 0.30),
        style::faded(p.ground, 0.0),
        mix(p.ground, style::OUTLINE, 0.45),
    );
}

/// The painting `key` filling `r`, or the code-painted country in its colours.
pub fn scene(ui: &Ui, key: &str, r: Rect) {
    match ui.art.backdrop(key) {
        Some(sprite) => draw_cover(sprite, r),
        None => landscape(r, palette(key)),
    }
}

/// Fills the window with the title painting; `dim` (0..1) darkens it behind busy screens.
pub fn draw(ui: &Ui, dim: f32) {
    let window = Rect::new(0.0, 0.0, screen_width(), screen_height());
    scene(ui, "menu", window);
    draw_rectangle(0.0, 0.0, window.w, window.h, Color::new(0.05, 0.03, 0.07, dim));
    style::vignette(window, 0.72);
}
