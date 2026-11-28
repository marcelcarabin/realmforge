//! A fort's wall: a run of dressed stone drawn over the hexes it blocks, in place of the
//! field's usual obstacles.

use super::layout::HexLayout;
use super::paint::{faded, mix, quad, rgb, soft_ellipse};
use super::skin;
use super::theme::Theme;
use macroquad::prelude::*;
use realm_core::Hex;

/// The wall hex just above `hex` that it adjoins, if any: the curtain between them is
/// drawn with the lower one. Hexes further apart leave a gate.
pub fn joined_to(walls: &[Hex], hex: Hex) -> Option<Hex> {
    walls.iter().copied().find(|w| w.r + 1 == hex.r && w.distance(hex) == 1)
}

/// What the defender's banner says about a fort.
pub fn fort_tag(bonus: i32) -> Option<String> {
    (bonus > 0).then(|| format!("Fort +{bonus} defense"))
}

/// What the defender's banner says in a siege: the fortification's name over what it
/// holds, e.g. "Bellows Keep" over "walls, 1 tower".
pub fn works_tag(name: Option<&str>, towers: usize, moat: bool) -> (String, String) {
    let mut parts = vec!["walls".to_owned()];
    match towers {
        0 => {}
        1 => parts.push("1 tower".to_owned()),
        n => parts.push(format!("{n} towers")),
    }
    if moat {
        parts.push("moat".to_owned());
    }
    (name.unwrap_or("Fortified town").to_owned(), parts.join(", "))
}

/// The stone of each battleground: lit face and shaded mortar.
pub(super) fn stone(theme: Theme) -> (Color, Color) {
    match theme {
        Theme::Volcanic => (rgb(112, 94, 90), rgb(38, 28, 28)),
        Theme::Snow => (rgb(172, 182, 196), rgb(74, 82, 98)),
        Theme::Shore => (rgb(196, 176, 140), rgb(100, 82, 58)),
        Theme::Grass | Theme::Forest => (rgb(158, 150, 132), rgb(62, 56, 46)),
    }
}

/// A fixed number in 0..1 that varies from stone to stone.
pub(super) fn grain(a: i32, b: i32) -> f32 {
    let h = (a as u32)
        .wrapping_mul(0x8da6_b343)
        .wrapping_add((b as u32).wrapping_mul(0xd816_3841));
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    (h >> 8) as f32 / 16_777_216.0
}

/// One dressed block: a face lit from above, with a bright top edge and a dark foot.
fn block(r: Rect, face: Color) {
    let top = mix(face, WHITE, 0.14);
    let foot = mix(face, BLACK, 0.26);
    quad(
        [r.point(), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())],
        [top, top, foot, foot],
    );
    draw_rectangle(r.x, r.y, r.w, (r.h * 0.12).max(1.0), faded(WHITE, 0.16));
}

/// Courses of blocks with staggered joints filling `r`.
pub(super) fn courses(r: Rect, count: i32, face: Color, mortar: Color, seed: i32) {
    draw_rectangle(r.x, r.y, r.w, r.h, mortar);
    let high = r.h / count as f32;
    let gap = (r.w * 0.025).max(1.0);
    for row in 0..count {
        let long = r.w * 0.42;
        let mut x = r.x - if row % 2 == 0 { 0.0 } else { long * 0.5 };
        let mut i = 0;
        while x < r.right() - gap {
            let from = x.max(r.x);
            let to = (x + long).min(r.right());
            if to - from > gap * 2.0 {
                let tone = grain(seed + i, row * 7 + 1);
                let shade = mix(face, if tone > 0.5 { WHITE } else { mortar }, (tone - 0.5).abs() * 0.34);
                block(
                    Rect::new(from + gap * 0.5, r.y + row as f32 * high + gap * 0.5, to - from - gap, high - gap),
                    shade,
                );
            }
            x += long;
            i += 1;
        }
    }
}

/// Where a wall hex's masonry stands, and how tall it is.
pub(super) fn footing(layout: &HexLayout, hex: Hex) -> (Vec2, f32) {
    (layout.center(hex) + vec2(0.0, layout.radius * 0.52), layout.radius * 0.98)
}

/// The curtain from the wall hex above down to `hex`: sloping courses of blocks under a
/// row of small merlons.
fn curtain(theme: Theme, layout: &HexLayout, above: Hex, hex: Hex) {
    const ROWS: i32 = 3;
    const LENGTH: i32 = 4;
    let (face, mortar) = stone(theme);
    let ((a, tall), (b, _)) = (footing(layout, above), footing(layout, hex));
    let height = tall * 0.78;
    // A point `along` the way down the curtain and `up` from its foot, each 0..1.
    let at = |along: f32, up: f32| a.lerp(b, along) - vec2(0.0, height * up);
    quad([at(0.0, 1.0), at(1.0, 1.0), at(1.0, 0.0), at(0.0, 0.0)], [mortar; 4]);
    let seed = hex.q * 17 + hex.r;
    let joint = 0.022;
    for row in 0..ROWS {
        let (low, high) = (row as f32 / ROWS as f32, (row + 1) as f32 / ROWS as f32);
        let stagger = if row % 2 == 0 { 0.0 } else { 0.5 };
        for i in 0..=LENGTH {
            let from = ((i as f32 - stagger) / LENGTH as f32).max(0.0);
            let to = ((i as f32 + 1.0 - stagger) / LENGTH as f32).min(1.0);
            if to - from <= joint * 2.0 {
                continue;
            }
            let tone = grain(seed + i, row);
            let colour = mix(face, if tone > 0.5 { WHITE } else { mortar }, (tone - 0.5).abs() * 0.34);
            let lit = mix(colour, BLACK, 0.10);
            let foot = mix(colour, BLACK, 0.30);
            quad(
                [
                    at(from + joint, high - 0.04),
                    at(to - joint, high - 0.04),
                    at(to - joint, low + 0.04),
                    at(from + joint, low + 0.04),
                ],
                [lit, lit, foot, foot],
            );
        }
    }
    let tooth = vec2(layout.hex_width() * 0.12, tall * 0.17);
    for i in 1..4 {
        let top = at(i as f32 / 4.0, 1.0);
        let merlon = Rect::new(top.x - tooth.x / 2.0, top.y - tooth.y * 0.82, tooth.x, tooth.y);
        courses(merlon, 1, mix(face, WHITE, 0.04), mortar, seed + 60 + i);
        draw_rectangle_lines(merlon.x, merlon.y, merlon.w, merlon.h, (tall * 0.03).max(1.0), mortar);
    }
}

/// The tower of masonry on one wall hex, with its curtain to the hex above.
pub fn draw(theme: Theme, layout: &HexLayout, walls: &[Hex], hex: Hex) {
    let (face, mortar) = stone(theme);
    let (feet, tall) = footing(layout, hex);
    let wide = layout.hex_width() * 0.62;
    soft_ellipse(
        feet + vec2(wide * 0.10, -tall * 0.02),
        vec2(wide * 0.86, tall * 0.30),
        0.5,
        faded(skin::NIGHT, 0.55),
    );
    if let Some(above) = joined_to(walls, hex) {
        curtain(theme, layout, above, hex);
    }
    let seed = hex.q * 31 + hex.r;
    let body = Rect::new(feet.x - wide * 0.5, feet.y - tall, wide, tall);
    courses(body, 4, face, mortar, seed);
    // The lit side and the shaded one give the tower its roundness.
    draw_rectangle(body.x, body.y, wide * 0.16, tall, faded(WHITE, 0.07));
    draw_rectangle(body.right() - wide * 0.24, body.y, wide * 0.24, tall, faded(skin::NIGHT, 0.26));
    // A projecting cap with three merlons.
    let cap = Rect::new(body.x - wide * 0.07, body.y - tall * 0.13, wide * 1.14, tall * 0.17);
    courses(cap, 1, mix(face, WHITE, 0.10), mortar, seed + 40);
    let tooth = cap.w * 0.24;
    for i in 0..3 {
        let x = cap.x + i as f32 * (cap.w - tooth) / 2.0;
        let merlon = Rect::new(x, cap.y - tall * 0.20, tooth, tall * 0.21);
        courses(merlon, 1, mix(face, WHITE, 0.06), mortar, seed + 50 + i);
        draw_rectangle_lines(merlon.x, merlon.y, merlon.w, merlon.h, (tall * 0.03).max(1.0), mortar);
    }
    // An arrow slit.
    let slit = Rect::new(feet.x - wide * 0.045, body.y + tall * 0.32, wide * 0.09, tall * 0.30);
    draw_rectangle(slit.x, slit.y, slit.w, slit.h, skin::NIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::Hex;

    /// Three hexes in a zigzag column, as the engine lays a wall, and one further down.
    fn run() -> Vec<Hex> {
        vec![Hex::new(11, 1), Hex::new(10, 2), Hex::new(10, 3), Hex::new(8, 7)]
    }

    #[test]
    fn each_wall_hex_joins_the_one_before_it_in_the_run_and_gates_stay_open() {
        let walls = run();
        assert_eq!(joined_to(&walls, walls[0]), None);
        assert_eq!(joined_to(&walls, walls[1]), Some(walls[0]));
        assert_eq!(joined_to(&walls, walls[2]), Some(walls[1]));
        assert_eq!(joined_to(&walls, walls[3]), None, "the gate");
    }

    #[test]
    fn only_a_fortified_defender_is_told_of_a_fort() {
        assert_eq!(fort_tag(2).as_deref(), Some("Fort +2 defense"));
        assert_eq!(fort_tag(0), None);
    }

    #[test]
    fn a_besieged_town_names_its_fortifications() {
        let tag = |name, towers, moat| {
            let (name, works) = works_tag(name, towers, moat);
            format!("{name}: {works}")
        };
        assert_eq!(tag(Some("Bellows Keep"), 1, false), "Bellows Keep: walls, 1 tower");
        assert_eq!(tag(Some("Cinderstone Walls"), 0, false), "Cinderstone Walls: walls");
        assert_eq!(tag(None, 3, true), "Fortified town: walls, 3 towers, moat");
    }
}
