//! The battleground: the painted backdrop, what blocks hexes, and the commanders in their
//! frames at either side.

use super::figures::{creature_bust, hero_bust, Pictures};
use super::ink::{Face, Pen};
use super::layout::{HexLayout, ScreenLayout};
use super::paint::{disc, edge_shade, faded, gradient_h, gradient_v, mix, quad, rgb, soft_ellipse};
use super::skin;
use super::theme::{boxed_height, Theme};
use super::walls;
use super::SideArt;
use crate::art;
use macroquad::prelude::*;
use realm_combat::Side;
use realm_core::Hex;

/// Shape of the painted backdrops.
const BACKDROP_ASPECT: f32 = 1344.0 / 768.0;

/// Far sky-line, near ground and light patch colours for a backdrop that is not painted yet.
fn colours(theme: Theme) -> [Color; 3] {
    match theme {
        Theme::Grass => [rgb(78, 104, 48), rgb(104, 128, 54), rgb(168, 176, 82)],
        Theme::Forest => [rgb(42, 66, 38), rgb(76, 94, 46), rgb(128, 138, 64)],
        Theme::Volcanic => [rgb(54, 32, 30), rgb(88, 66, 58), rgb(190, 90, 40)],
        Theme::Shore => [rgb(70, 126, 134), rgb(196, 168, 112), rgb(232, 210, 154)],
        Theme::Snow => [rgb(124, 146, 170), rgb(200, 212, 224), rgb(248, 250, 255)],
    }
}

/// A smooth painted-looking field for when there is no backdrop picture.
fn plain_ground(theme: Theme, area: Rect) {
    let [far, near, light] = colours(theme);
    let horizon = area.h * 0.30;
    gradient_v(Rect::new(area.x, area.y, area.w, horizon), far, near);
    gradient_v(
        Rect::new(area.x, area.y + horizon, area.w, area.h - horizon),
        near,
        mix(near, skin::NIGHT, 0.25),
    );
    // Broad soft patches of light and shade.
    for i in 0..46u32 {
        let n = i.wrapping_mul(2_654_435_761);
        let m = n.rotate_left(13).wrapping_mul(1_597_334_677);
        let wide = area.w * (0.04 + 0.08 * ((n >> 4) & 0xff) as f32 / 255.0);
        let half = vec2(wide, wide * 0.34);
        let x = area.x + half.x + (n >> 16) as f32 / 65_535.0 * (area.w - 2.0 * half.x);
        let y = area.y + half.y + (m >> 16) as f32 / 65_535.0 * (area.h - 2.0 * half.y);
        let color = if i % 2 == 0 {
            faded(light, 0.15)
        } else {
            Color::new(0.03, 0.05, 0.02, 0.16)
        };
        soft_ellipse(vec2(x, y), half, 0.1, color);
    }
    // A soft ridge along the far edge.
    for i in 0..30 {
        let x = area.x + area.w * (i as f32 + 0.5) / 30.0;
        let rise = 18.0 + 14.0 * ((i * 7) % 5) as f32 / 4.0;
        let centre = vec2(x, area.y + rise * 1.1);
        let half = vec2(area.w / 34.0, rise).min(vec2(x - area.x, rise));
        soft_ellipse(centre, half, 0.55, faded(mix(far, skin::NIGHT, 0.45), 0.9));
    }
}

/// Everything behind the hexes: the backdrop, its edges darkened.
pub fn backdrop(pictures: Pictures, theme: Theme, screen: &ScreenLayout) {
    let area = screen.ground;
    match pictures.art.backdrop(theme.backdrop_key()) {
        Some(picture) => {
            // Keep the picture's far edge in view: what does not fit runs on below, under the
            // bars, rather than being cut from both ends.
            let tall = (area.w / BACKDROP_ASPECT)
                .min(screen.size.y - area.y)
                .max(area.h);
            art::draw_cover(picture, Rect::new(area.x, area.y, area.w, tall));
        }
        None => plain_ground(theme, area),
    }
    // Calm the ground so that the armies and the markings stand out.
    let dim = theme.dim();
    draw_rectangle(area.x, area.y, area.w, area.h, dim);
    let u = screen.unit;
    edge_shade(area, 130.0 * u, Color::new(0.03, 0.02, 0.0, 0.52));
    let shade = Color::new(0.0, 0.0, 0.0, 0.34);
    let side = 90.0 * u;
    gradient_h(Rect::new(area.x, area.y, side, area.h), shade, BLANK);
    gradient_h(
        Rect::new(area.right() - side, area.y, side, area.h),
        BLANK,
        shade,
    );
}

/// A plain drawn boulder, should an obstacle's picture be missing.
fn plain_boulder(feet: Vec2, hex_width: f32) {
    for (x, y, size) in [
        (-0.18, -0.20, 0.26),
        (0.17, -0.15, 0.22),
        (0.0, -0.32, 0.30),
    ] {
        disc(
            feet + vec2(x, y) * hex_width,
            size * hex_width,
            rgb(150, 142, 126),
            rgb(72, 66, 58),
        );
    }
}

/// Something that cannot be crossed, scaled to its hex.
pub fn obstacle(pictures: Pictures, theme: Theme, layout: &HexLayout, hex: Hex) {
    let centre = layout.center(hex);
    let r = layout.radius;
    let wide = layout.hex_width();
    let key = theme.obstacle_key(hex);
    // Scuffed earth under it marks the hex as blocked.
    soft_ellipse(
        centre + vec2(0.0, r * 0.2),
        vec2(wide * 0.60, r * 0.74),
        0.5,
        Color::new(0.10, 0.06, 0.02, 0.50),
    );
    soft_ellipse(
        centre + vec2(0.0, r * 0.42),
        vec2(wide * 0.52, r * 0.34),
        0.5,
        Color::new(0.0, 0.0, 0.0, 0.46),
    );
    let feet = centre + vec2(0.0, r * 0.62);
    let Some(picture) = pictures.art.object(key) else {
        plain_boulder(feet, wide * 0.9);
        return;
    };
    let tree = key.starts_with("tree.");
    let (tall, across) = if tree { (1.45, 1.1) } else { (1.15, 1.08) };
    let height = boxed_height(picture.size(), tall * wide, across * wide);
    art::draw_anchored(picture, feet, height, (hex.q + hex.r) % 2 != 0);
}

/// A swallow-tailed cloth in the side's colour hanging from a brass rod.
fn banner_cloth(top: Vec2, width: f32, length: f32, color: Color, u: f32) {
    let lit = mix(color, WHITE, 0.12);
    let dim = mix(color, skin::NIGHT, 0.55);
    let half = width * 0.5;
    let notch = length - width * 0.32;
    let drop = vec2(3.0 * u, 5.0 * u);
    for (offset, tones) in [
        (drop, [Color::new(0.0, 0.0, 0.0, 0.35); 2]),
        (Vec2::ZERO, [lit, dim]),
    ] {
        let at = |x: f32, y: f32| top + offset + vec2(x, y);
        for side in [-1.0, 1.0] {
            quad(
                [
                    at(side * half, 0.0),
                    at(0.0, 0.0),
                    at(0.0, notch),
                    at(side * half, length),
                ],
                [tones[0], tones[0], tones[1], tones[1]],
            );
        }
    }
    // Gold hem down each side.
    for side in [-1.0, 1.0] {
        let x = top.x + side * (half - 5.0 * u);
        draw_line(
            x,
            top.y,
            x,
            top.y + length - 7.0 * u,
            1.6 * u,
            faded(skin::GOLD, 0.85),
        );
    }
    let rod = Rect::new(
        top.x - half - 9.0 * u,
        top.y - 4.0 * u,
        width + 18.0 * u,
        7.0 * u,
    );
    gradient_v(rod, skin::GOLD_PALE, skin::BRASS_DEEP);
    for x in [rod.x, rod.right()] {
        disc(
            vec2(x, rod.y + rod.h * 0.5),
            6.0 * u,
            skin::GOLD_PALE,
            skin::BRASS_DEEP,
        );
    }
}

/// A side's commander in a round frame under its banner. A side without a hero shows its
/// strongest creature instead.
pub fn commander(
    pictures: Pictures,
    screen: &ScreenLayout,
    side: Side,
    art: &SideArt,
    focus: Option<i32>,
    fort: i32,
) {
    let u = screen.unit;
    let area = screen.platforms[side.index()];
    let middle = (area.x + area.w * 0.5).round();
    let radius = area.w * 0.39;
    let centre = vec2(middle, area.y + area.h * 0.43);

    soft_ellipse(
        centre + vec2(0.0, area.h * 0.12),
        vec2(area.w * 0.78, area.h * 0.56),
        0.3,
        Color::new(0.0, 0.0, 0.0, 0.36),
    );
    banner_cloth(
        vec2(middle, area.y + 8.0 * u),
        area.w * 0.74,
        area.h * 0.88,
        art.color,
        u,
    );

    disc(centre, radius * 1.04, rgb(66, 48, 36), skin::NIGHT);
    match (&art.hero, &art.champion) {
        (Some(hero), _) => hero_bust(pictures, &hero.def, centre, radius),
        (None, Some(unit)) => creature_bust(pictures, unit, side, centre, radius),
        (None, None) => {}
    }
    skin::medallion(centre, radius, art.color, u);

    let plate = Rect::new(
        area.x - 6.0 * u,
        centre.y + radius * 1.38,
        area.w + 12.0 * u,
        50.0 * u,
    );
    skin::lacquer(plate, 8.0 * u, u, skin::GOLD);
    draw_rectangle(
        plate.x + 12.0 * u,
        plate.y - u,
        plate.w - 24.0 * u,
        3.0 * u,
        art.color,
    );
    let (name, detail) = match &art.hero {
        Some(hero) => (
            hero.name.as_str(),
            focus.map_or_else(|| "Commander".to_owned(), |f| format!("Focus {f}")),
        ),
        None => (art.title, "No commander".to_owned()),
    };
    let pen = Pen::new(pictures.fonts, Face::Title, 20.0 * u);
    pen.centered_shadowed(
        &pen.fitted(name, plate.w - 12.0 * u),
        middle,
        plate.y + 23.0 * u,
        skin::IVORY,
    );
    let pen = Pen::new(pictures.fonts, Face::Body, 16.0 * u);
    pen.centered(&detail, middle, plate.y + 41.0 * u, skin::GOLD);
    if let Some((name, works)) = &art.works {
        // A siege: the fortification's name over what it holds.
        let tag = Rect::new(plate.x, plate.bottom() + 5.0 * u, plate.w, 44.0 * u);
        skin::lacquer(tag, 7.0 * u, u, art.color);
        let pen = Pen::new(pictures.fonts, Face::Title, 16.0 * u);
        pen.centered_shadowed(&pen.fitted(name, tag.w - 10.0 * u), middle, tag.y + 18.0 * u, skin::GOLD_PALE);
        let pen = Pen::new(pictures.fonts, Face::Body, 15.0 * u);
        pen.centered(&pen.fitted(works, tag.w - 10.0 * u), middle, tag.y + 36.0 * u, skin::IVORY);
    } else if let Some(text) = walls::fort_tag(fort) {
        let tag = Rect::new(plate.x, plate.bottom() + 5.0 * u, plate.w, 26.0 * u);
        skin::lacquer(tag, 7.0 * u, u, art.color);
        let pen = Pen::new(pictures.fonts, Face::Title, 16.0 * u);
        pen.centered_shadowed(
            &pen.fitted(&text, tag.w - 10.0 * u),
            middle,
            tag.y + 18.0 * u,
            skin::GOLD_PALE,
        );
    }
}
