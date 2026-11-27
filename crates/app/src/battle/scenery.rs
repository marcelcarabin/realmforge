//! The painted battleground behind the field: meadow, tree line, rocks and hero platforms.

use super::ink::{Face, Pen};
use super::layout::{HexLayout, ScreenLayout};
use super::token::{faded, shadow, stand};
use super::SideArt;
use crate::sprites::Sprites;
use crate::style;
use macroquad::prelude::*;
use realm_adventure::Terrain;
use realm_combat::Side;
use realm_core::{Hex, ResourceKind};

/// A fixed scatter number for a place, so scenery stays put from frame to frame.
fn noise(x: i32, y: i32) -> u32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^ (n >> 16)
}

/// `0..1` from some bits of a scatter number.
fn part(n: u32, shift: u32) -> f32 {
    ((n >> shift) & 0xff) as f32 / 255.0
}

/// Which overlay variants of each terrain give the pictures used here.
const OAK: u32 = 0;
const PINE: u32 = 1;
const GREY_PEAK: u32 = 0;
const BROWN_PEAK: u32 = 2;
const DEAD_TREE: u32 = 3;

fn meadow(sprites: &Sprites, area: Rect, scale: f32) {
    let tile = 16.0 * scale;
    let mut row = 0;
    while (row as f32) * tile < area.h {
        let mut col = 0;
        while (col as f32) * tile < area.w {
            let n = noise(col, row);
            // Mostly plain grass; tufts and flowers now and then.
            let variant = match n % 19 {
                0 => 2,
                1 => 3,
                2 => 5,
                k => [0, 1, 4][k as usize % 3],
            };
            sprites.draw_sprite(
                &sprites.terrain(Terrain::Grass, variant),
                area.x + col as f32 * tile,
                area.y + row as f32 * tile,
                scale,
                0.0,
                WHITE,
            );
            col += 1;
        }
        row += 1;
    }
    // The raw tile is busy; a wash calms it so that creatures stand out.
    draw_rectangle(
        area.x,
        area.y,
        area.w,
        area.h,
        Color::new(0.27, 0.40, 0.17, 0.62),
    );
    // Broad sunlit and shaded patches break up the repetition.
    for i in 0..26 {
        let n = noise(i, 911);
        let at = vec2(area.x + part(n, 0) * area.w, area.y + part(n, 8) * area.h);
        let wide = area.w * (0.04 + 0.07 * part(n, 16));
        let color = if i % 2 == 0 {
            Color::new(0.75, 0.78, 0.30, 0.055)
        } else {
            Color::new(0.04, 0.14, 0.04, 0.09)
        };
        let inside = wide
            .min(at.x - area.x)
            .min(area.right() - at.x)
            .min((at.y - area.y) * 2.4)
            .min((area.bottom() - at.y) * 2.4)
            .max(0.0);
        draw_ellipse(at.x, at.y, inside, inside * 0.42, 0.0, color);
    }
}

/// One piece of overlay art standing with its bottom centre at `feet`.
fn plant(sprites: &Sprites, terrain: Terrain, variant: u32, feet: Vec2, scale: f32, tint: Color) {
    if let Some(art) = sprites.terrain_overlay(terrain, variant) {
        stand(sprites, &art, feet, scale, false, 0.0, tint);
    }
}

/// Crags behind, then two staggered rows of trees along the top edge.
fn tree_line(sprites: &Sprites, ground: Rect, unit: f32, scale: f32) {
    let step = 16.0 * scale;
    let count = (ground.w / (step * 0.62)) as i32 + 2;
    draw_rectangle(
        ground.x,
        ground.y,
        ground.w,
        26.0 * unit,
        Color::new(0.05, 0.12, 0.05, 0.55),
    );
    for i in 0..count / 2 {
        let n = noise(i, 3);
        let x = ground.x + (i as f32 + part(n, 0)) * step * 1.24;
        let peak = if n.is_multiple_of(3) {
            GREY_PEAK
        } else {
            BROWN_PEAK
        };
        let tint = Color::new(0.55, 0.62, 0.66, 1.0);
        if n % 5 < 2 {
            let feet = vec2(x, ground.y + 14.0 * scale);
            plant(sprites, Terrain::Mountain, peak, feet, scale, tint);
        }
    }
    for (row, (depth, light)) in [(22.0, 0.55), (36.0, 0.8)].into_iter().enumerate() {
        for i in 0..count {
            let n = noise(i, 17 + row as i32);
            // The front row has gaps, so that the back row shows through.
            if row == 1 && n.is_multiple_of(4) {
                continue;
            }
            let x = ground.x + (i as f32 + 0.5 * row as f32 + 0.5 * part(n, 0)) * step * 0.62;
            let feet = vec2(
                x.clamp(ground.x + step * 0.5, ground.right() - step * 0.5),
                ground.y + (depth + 5.0 * part(n, 8)) * unit + 6.0 * scale,
            );
            let kind = if n.is_multiple_of(3) { PINE } else { OAK };
            shadow(feet - vec2(0.0, 2.0 * unit), step * 0.32, 0.8);
            let tint = Color::new(light, light, light * 0.95, 1.0);
            plant(sprites, Terrain::Forest, kind, feet, scale, tint);
        }
    }
}

/// A few trees down both far edges, framing the heroes.
fn side_woods(sprites: &Sprites, screen: &ScreenLayout, scale: f32) {
    let ground = screen.ground;
    let step = 16.0 * scale;
    for side in 0..2 {
        let mut y = ground.y + 90.0 * screen.unit;
        let mut i = 0;
        while y < ground.bottom() {
            let n = noise(i, 41 + side);
            let inset = step * (0.45 + 0.7 * part(n, 0));
            let x = if side == 0 {
                ground.x + inset
            } else {
                ground.right() - inset
            };
            let feet = vec2(x, y + step * 0.4 * part(n, 8));
            let platform = screen.platforms[side as usize];
            let tree = Rect::new(x - step * 0.5, feet.y - step, step, step);
            if !platform.overlaps(&tree) && feet.y <= ground.bottom() {
                shadow(feet - vec2(0.0, 2.0), step * 0.32, 0.8);
                let kind = if n.is_multiple_of(2) { PINE } else { OAK };
                let tint = Color::new(0.82, 0.86, 0.78, 1.0);
                plant(sprites, Terrain::Forest, kind, feet, scale, tint);
            }
            y += step * 0.85;
            i += 1;
        }
    }
}

/// Darkens the edges of `area`, fading to nothing `depth` pixels in.
fn vignette(area: Rect, depth: f32) {
    let dark = Color::new(0.02, 0.04, 0.0, 0.55);
    let clear = faded(dark, 0.0);
    let outer = [
        vec2(area.x, area.y),
        vec2(area.right(), area.y),
        vec2(area.right(), area.bottom()),
        vec2(area.x, area.bottom()),
    ];
    let inner = [
        outer[0] + vec2(depth, depth),
        outer[1] + vec2(-depth, depth),
        outer[2] + vec2(-depth, -depth),
        outer[3] + vec2(depth, -depth),
    ];
    let vertex = |p: Vec2, color: Color| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, color);
    let mut vertices: Vec<Vertex> = outer.iter().map(|&p| vertex(p, dark)).collect();
    vertices.extend(inner.iter().map(|&p| vertex(p, clear)));
    let indices = (0..4u16)
        .flat_map(|i| {
            let j = (i + 1) % 4;
            [i, j, i + 4, j, j + 4, i + 4]
        })
        .collect();
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Whole screen pixels per source pixel for ground and scenery.
fn scenery_scale(unit: f32) -> f32 {
    (3.0 * unit).round().max(2.0)
}

/// Everything behind the field.
pub fn battleground(sprites: &Sprites, screen: &ScreenLayout) {
    let scale = scenery_scale(screen.unit);
    meadow(sprites, screen.ground, scale);
    tree_line(sprites, screen.ground, screen.unit, scale);
    side_woods(sprites, screen, scale);
    vignette(screen.ground, 70.0 * screen.unit);
}

/// Something that cannot be crossed: boulders, a crag, a dead tree or a fallen log, picked by
/// where it lies.
pub fn obstacle(sprites: &Sprites, layout: &HexLayout, hex: Hex) {
    let c = layout.center(hex);
    let r = layout.radius;
    let n = noise(hex.q, hex.r);
    let scale = (r * 1.732 * 0.98 / 16.0).round().max(1.0);
    let feet = c + vec2(0.0, r * 0.62);
    // Trodden earth under it marks the hex as blocked.
    draw_ellipse(
        c.x,
        c.y + r * 0.22,
        r * 0.78,
        r * 0.5,
        0.0,
        Color::new(0.25, 0.17, 0.07, 0.5),
    );
    shadow(c + vec2(0.0, r * 0.44), r * 0.66, 1.0);
    match n % 4 {
        0 => {
            let rock = sprites.pile(ResourceKind::Stone);
            let small = (scale - 1.0).max(1.0);
            stand(
                sprites,
                &rock,
                feet - vec2(r * 0.34, r * 0.3),
                small,
                true,
                0.0,
                GRAY,
            );
            stand(
                sprites,
                &rock,
                feet + vec2(r * 0.14, 0.0),
                scale,
                false,
                0.0,
                WHITE,
            );
        }
        1 => plant(sprites, Terrain::Mountain, BROWN_PEAK, feet, scale, WHITE),
        2 => plant(sprites, Terrain::Swamp, DEAD_TREE, feet, scale, WHITE),
        _ => plant(sprites, Terrain::Mountain, GREY_PEAK, feet, scale, WHITE),
    }
}

/// Where a side without a hero has its lair: crags and dead wood under a grey flag.
pub fn lair(sprites: &Sprites, screen: &ScreenLayout, side: Side, color: Color, time: f32) {
    let u = screen.unit;
    let area = screen.platforms[side.index()];
    let middle = vec2(area.x + area.w * 0.5, area.y + area.h * 0.66);
    let scale = (4.0 * u).round().max(2.0);
    let spot = |x: f32, y: f32| middle + vec2(x, y) * u;
    draw_ellipse(
        middle.x,
        middle.y,
        area.w * 0.62,
        area.w * 0.3,
        0.0,
        Color::new(0.28, 0.20, 0.09, 0.55),
    );
    plant(
        sprites,
        Terrain::Swamp,
        DEAD_TREE,
        spot(-46.0, -4.0),
        scale,
        WHITE,
    );
    flag_on_pole(sprites, spot(4.0, 6.0), scale, 30.0, true, color, time);
    shadow(spot(48.0, 13.0), 7.0 * scale, 1.0);
    plant(
        sprites,
        Terrain::Mountain,
        BROWN_PEAK,
        spot(48.0, 16.0),
        scale,
        WHITE,
    );
    let rock = sprites.pile(ResourceKind::Stone);
    let small = (scale - 1.0).max(1.0);
    shadow(spot(-20.0, 43.0), 6.0 * small, 1.0);
    stand(sprites, &rock, spot(-20.0, 46.0), small, false, 0.0, WHITE);
}

/// A waving flag on a pole whose foot is at `foot`, `length` source pixels tall. The pole
/// carries on the one in the flag sprite: three source pixels wide, with its centre 4.5
/// pixels from the middle. With `flip` the cloth flies to the left.
fn flag_on_pole(
    sprites: &Sprites,
    foot: Vec2,
    scale: f32,
    length: f32,
    flip: bool,
    color: Color,
    time: f32,
) {
    let left = (foot.x - 1.5 * scale).round();
    let height = length * scale;
    let top = (foot.y - height).round();
    draw_rectangle(
        left,
        top + scale,
        3.0 * scale,
        height - scale,
        style::OUTLINE,
    );
    draw_rectangle(
        left + scale,
        top + scale,
        scale,
        height - 2.0 * scale,
        Color::from_rgba(117, 113, 97, 255),
    );
    let to_middle = if flip { -4.5 } else { 4.5 } * scale;
    stand(
        sprites,
        &sprites.flag(),
        vec2(left + 1.5 * scale + to_middle, top + 15.0 * scale),
        scale,
        flip,
        time,
        color,
    );
}

/// A side's hero on a wooden dais beside the field, under the owner's flag.
pub fn hero_platform(
    sprites: &Sprites,
    screen: &ScreenLayout,
    side: Side,
    art: &SideArt,
    focus: Option<i32>,
    time: f32,
) {
    let Some(hero) = &art.hero else {
        lair(sprites, screen, side, art.color, time);
        return;
    };
    let u = screen.unit;
    let area = screen.platforms[side.index()];
    let middle = (area.x + area.w * 0.5).round();
    let deck = area.y + area.h * 0.60;
    let toward = match side {
        Side::Attacker => 1.0,
        Side::Defender => -1.0,
    };

    // The dais: a plank top on a darker footing.
    shadow(vec2(middle, deck + 34.0 * u), area.w * 0.58, 1.0);
    let top = Rect::new(area.x + 8.0 * u, deck, area.w - 16.0 * u, 18.0 * u);
    let foot = Rect::new(area.x + 2.0 * u, top.bottom(), area.w - 4.0 * u, 16.0 * u);
    style::wood(foot, u);
    draw_rectangle(
        foot.x,
        foot.y,
        foot.w,
        foot.h,
        Color::new(0.0, 0.0, 0.0, 0.3),
    );
    draw_rectangle_lines(foot.x, foot.y, foot.w, foot.h, 2.0, style::BRASS_DARK);
    style::wood(top, u);
    draw_rectangle(top.x, top.y, top.w, 4.0 * u, faded(style::CREAM, 0.25));
    draw_rectangle_lines(top.x, top.y, top.w, top.h, 2.0, style::BRASS);

    // The flag stands behind the hero, on the side away from the enemy, and tops them.
    let flag_scale = (4.0 * u).round().max(2.0);
    let flag_foot = vec2(middle - toward * 50.0 * u, deck + 8.0 * u);
    let flip = side == Side::Defender;
    flag_on_pole(sprites, flag_foot, flag_scale, 31.0, flip, art.color, time);

    let scale = (6.0 * u).round().max(3.0);
    let feet = vec2(middle + toward * 14.0 * u, deck + 9.0 * u);
    shadow(feet - vec2(0.0, 4.0 * u), 6.0 * scale, 1.0);
    stand(
        sprites,
        &sprites.hero(&hero.def),
        feet,
        scale,
        super::token::mirrored(side),
        time + 0.25 * side.index() as f32,
        WHITE,
    );

    // Name and focus on a parchment tag below.
    let tag = Rect::new(
        area.x - 14.0 * u,
        foot.bottom() + 10.0 * u,
        area.w + 28.0 * u,
        46.0 * u,
    );
    style::parchment(tag, u);
    draw_rectangle_lines(tag.x, tag.y, tag.w, tag.h, 2.0, style::BRASS_DARK);
    draw_rectangle(tag.x, tag.y, tag.w, 4.0 * u, art.color);
    let name = Pen::new(sprites, Face::Body, 16.0 * u);
    name.centered(
        &name.fitted(&hero.name, tag.w - 8.0 * u),
        middle,
        tag.y + 22.0 * u,
        style::INK,
    );
    if let Some(focus) = focus {
        Pen::new(sprites, Face::Body, 15.0 * u).centered(
            &format!("Focus {focus}"),
            middle,
            tag.y + 39.0 * u,
            style::INK_FAINT,
        );
    }
}
