//! A siege's works: the moat and its causeway, the stone wall with its gate, arrow towers,
//! rubble where the wall has fallen, and the attacker's catapult (its painted picture when
//! there is one), drawn from simple shapes in the dressed stone of the fort's wall. Also the flight of stones and tower arrows.

use super::layout::HexLayout;
use super::paint::{disc, faded, fan, mix, polyline, quad, rgb, soft_ellipse};
use super::skin;
use super::theme::Theme;
use super::walls::{courses, footing, grain, stone};
use super::View;
use macroquad::prelude::*;
use realm_combat::{BattleEvent, SegmentKind, Siege, GATE_ROW, WALL_COLUMN};
use realm_core::Hex;
use std::f32::consts::PI;

const WATER_DEEP: Color = rgb(22, 52, 62);
const WATER_LIT: Color = rgb(64, 112, 118);
const BANK: Color = rgb(70, 54, 34);
const TIMBER: Color = rgb(128, 86, 46);
const TIMBER_DARK: Color = rgb(62, 38, 18);
const IRON: Color = rgb(48, 46, 50);
const OUTLINE: Color = rgb(20, 11, 6);

/// The corners of `hex` pulled towards (below 1) or pushed away from (above 1) its centre.
fn outline(layout: &HexLayout, hex: Hex, scale: f32) -> [Vec2; 6] {
    let centre = layout.center(hex);
    layout.corners(hex).map(|p| centre + (p - centre) * scale)
}

/// Hexes of the wall line that hold masonry right now: standing segments and wall towers.
/// Curtains join neighbours in this list; a fallen segment leaves a gap.
pub fn masonry(siege: &Siege, shown_hp: impl Fn(usize) -> u32) -> Vec<Hex> {
    let mut hexes: Vec<Hex> = siege
        .segments()
        .iter()
        .enumerate()
        .filter(|(i, _)| shown_hp(*i) > 0)
        .map(|(_, s)| s.hex)
        .collect();
    hexes.extend(siege.towers().iter().filter(|t| !t.keep).map(|t| t.hex));
    hexes
}

/// The moat, its causeway and the rubble of fallen segments: everything that lies flat.
pub fn ground(view: &View) {
    let Some(siege) = view.battle.siege() else {
        return;
    };
    let layout = &view.screen.hex;
    let time = get_time() as f32;
    // Banks first, so that each stretch of water overlaps its neighbours' banks.
    for &hex in siege.moat() {
        let rim = outline(layout, hex, 1.12).map(|p| (p, faded(BANK, 0.0)));
        fan(layout.center(hex), faded(BANK, 0.85), &rim);
    }
    for &hex in siege.moat() {
        let centre = layout.center(hex);
        let edge = outline(layout, hex, 1.0).map(|p| (p, mix(WATER_LIT, BANK, 0.35)));
        fan(centre, WATER_DEEP, &edge);
        // Slow ripples catching the light.
        let r = layout.radius;
        for i in 0..4 {
            let phase = time * 0.8 + grain(hex.q, hex.r * 3 + i) * 6.0;
            let y = centre.y + (i as f32 - 1.5) * r * 0.3 + grain(i, hex.r) * r * 0.1;
            let x = centre.x + phase.sin() * r * 0.2 + (grain(hex.r, i) - 0.5) * r * 0.4;
            let half = r * (0.12 + 0.05 * (phase * 0.7).cos());
            soft_ellipse(vec2(x, y), vec2(half, r * 0.035), 0.3, faded(WATER_LIT, 0.55));
        }
    }
    if !siege.moat().is_empty() {
        causeway(view.theme, layout, realm_combat::field::from_offset(WALL_COLUMN - 1, GATE_ROW));
    }
}

/// A flagstone path across the moat to the gate.
fn causeway(theme: Theme, layout: &HexLayout, hex: Hex) {
    let (face, mortar) = stone(theme);
    let centre = layout.center(hex);
    let half = layout.hex_width() * 0.62;
    let high = layout.radius * 0.62;
    let r = Rect::new(centre.x - half, centre.y - high * 0.5, half * 2.0, high);
    soft_ellipse(centre + vec2(0.0, high * 0.35), vec2(half * 1.05, high * 0.6), 0.5, faded(skin::NIGHT, 0.4));
    courses(r, 2, mix(face, BANK, 0.25), mortar, hex.q * 13 + hex.r);
}

/// A low mound of broken blocks where a segment stood.
fn rubble(theme: Theme, layout: &HexLayout, hex: Hex) {
    let (face, mortar) = stone(theme);
    // Spilled towards the outer face, where the next stretch of wall does not hide it.
    let centre = layout.center(hex) + vec2(-layout.hex_width() * 0.2, layout.radius * 0.05);
    let wide = layout.hex_width();
    soft_ellipse(centre + vec2(0.0, wide * 0.1), vec2(wide * 0.62, wide * 0.3), 0.5, faded(skin::NIGHT, 0.55));
    soft_ellipse(centre, vec2(wide * 0.5, wide * 0.24), 0.7, mix(mortar, face, 0.35));
    let mut stones: Vec<(f32, Vec2, f32, f32, f32)> = (0..16)
        .map(|i| {
            let (a, b) = (grain(hex.q * 7 + i, hex.r), grain(hex.r * 5 + i, hex.q + 31));
            let x = (a - 0.5) * wide * 0.85;
            // Heaped higher in the middle.
            let rise = (1.0 - (2.0 * x / wide).abs() * 1.4).max(0.0) * wide * 0.22;
            let y = (b - 0.5) * wide * 0.34 - rise * grain(i, 9);
            (y, vec2(x, y), a, b, grain(i, hex.q * hex.r + 3))
        })
        .collect();
    stones.sort_by(|p, q| p.0.total_cmp(&q.0));
    for (_, offset, a, b, g) in stones {
        let at = centre + offset;
        let size = wide * (0.07 + 0.07 * g);
        let tone = mix(face, if a > 0.5 { WHITE } else { mortar }, (b - 0.5).abs() * 0.5);
        let tilt = (a - 0.5) * 0.9;
        let corner = |dx: f32, dy: f32| {
            let (s, c) = tilt.sin_cos();
            at + vec2(dx * c - dy * s, dx * s + dy * c) * size
        };
        let lit = mix(tone, WHITE, 0.12);
        let dark = mix(tone, BLACK, 0.3);
        quad(
            [corner(-1.0, -0.6), corner(1.0, -0.6), corner(1.0, 0.6), corner(-1.0, 0.6)],
            [lit, lit, dark, dark],
        );
    }
}

/// One standing segment of the wall, or the gate, with cracks to show its wounds and a bar
/// of what it has left.
pub fn segment(view: &View, walls: &[Hex], index: usize) {
    let Some(siege) = view.battle.siege() else {
        return;
    };
    let Some(seg) = siege.segments().get(index) else {
        return;
    };
    let hp = view.animator.segment_hp(index).unwrap_or(seg.hp);
    let layout = &view.screen.hex;
    if hp == 0 {
        rubble(view.theme, layout, seg.hex);
        return;
    }
    let shake = shaking(view, index);
    let jolt = vec2((shake * 40.0).sin() * layout.radius * 0.05 * shake, 0.0);
    let gatehouse = seg.kind == SegmentKind::Gate;
    let height = wall_height(layout) * if gatehouse { 1.25 } else { 1.0 };
    let base = block(view.theme, layout, seg.hex, height, jolt, walls);
    if gatehouse {
        gate(layout, base, height);
    }
    let wear = 1.0 - hp as f32 / seg.max_hp.max(1) as f32;
    cracks(layout, seg.hex, height, jolt, wear);
    if hp < seg.max_hp {
        health_bar(layout, seg.hex, hp as f32 / seg.max_hp.max(1) as f32);
    }
}

/// How tall the wall stands.
fn wall_height(layout: &HexLayout) -> f32 {
    layout.radius * 0.8
}

/// A stretch of wall: the hex raised as a block of coursed stone with a walk on top and
/// merlons along the side facing the attacker. Neighbouring blocks in `walls` meet without
/// a seam. Returns the ground corners, clockwise from the lower right.
fn block(theme: Theme, layout: &HexLayout, hex: Hex, height: f32, jolt: Vec2, walls: &[Hex]) -> [Vec2; 6] {
    let (face, mortar) = stone(theme);
    let ground = layout.corners(hex).map(|p| p + jolt);
    let up = vec2(0.0, height);
    let top = ground.map(|p| p - up);
    let centre = layout.center(hex) + jolt;
    soft_ellipse(
        centre + vec2(layout.radius * 0.25, layout.radius * 0.55),
        vec2(layout.hex_width() * 0.7, layout.radius * 0.45),
        0.4,
        faded(skin::NIGHT, 0.45),
    );
    let seed = hex.q * 31 + hex.r;
    // The two faces turned towards the viewer: lower left (lit) and lower right (shaded).
    for (a, b, light) in [(2, 1, 0.08), (1, 0, -0.22)] {
        let tone = if light > 0.0 { mix(face, WHITE, light) } else { mix(face, BLACK, -light) };
        quad(
            [top[a], top[b], ground[b], ground[a]],
            [tone, tone, mix(tone, BLACK, 0.3), mix(tone, BLACK, 0.3)],
        );
        coursing(top[a], top[b], height, mix(mortar, tone, 0.35), seed + a as i32);
    }
    // The wall walk: worn flagstones, shaded under the parapet.
    let walk = mix(face, mortar, 0.18);
    let edge = top.map(|p| (p, mix(walk, mortar, 0.3)));
    fan(centre - up, mix(walk, WHITE, 0.08), &edge);
    let r = layout.radius;
    for k in 0..3 {
        let y = centre.y - up.y + (k as f32 - 1.0) * r * 0.42;
        let half = layout.hex_width() * 0.5 * (1.0 - ((k as f32 - 1.0).abs() * 0.42));
        draw_line(centre.x - half, y, centre.x + half, y, 1.0, faded(mortar, 0.45));
        for j in 0..2 {
            let x = centre.x + (j as f32 - 0.5 + (k % 2) as f32 * 0.5 - 0.25) * half;
            draw_line(x, y - r * 0.2, x, y + r * 0.2, 1.0, faded(mortar, 0.3));
        }
    }
    for i in [0usize, 1, 2] {
        let (a, b) = (top[i], top[(i + 1) % 6]);
        draw_line(a.x, a.y, b.x, b.y, 1.5, faded(mortar, 0.8));
    }
    // Merlons along the outer face: upper left edge, left side, lower left edge.
    let run = [top[4], top[3], top[2], top[1]];
    let tooth = vec2(layout.hex_width() * 0.13, height * 0.26);
    let mut spots = Vec::new();
    for leg in run.windows(2) {
        for k in 0..2 {
            spots.push(leg[0].lerp(leg[1], 0.25 + 0.5 * k as f32));
        }
    }
    // A neighbour above joins along the upper edges; its own merlons cover that stretch.
    let above = walls.iter().any(|w| w.r + 1 == hex.r && w.distance(hex) == 1);
    spots.retain(|p| !above || p.y > top[3].y - 0.5);
    spots.sort_by(|a, b| a.y.total_cmp(&b.y));
    for p in spots {
        let r = Rect::new(p.x - tooth.x * 0.5, p.y - tooth.y, tooth.x, tooth.y);
        draw_rectangle(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, faded(mortar, 0.9));
        gradient(r, mix(face, WHITE, 0.12), mix(face, BLACK, 0.15));
        draw_rectangle(r.x, r.y, r.w, (r.h * 0.2).max(1.0), mix(face, WHITE, 0.3));
    }
    ground
}

fn gradient(r: Rect, top: Color, bottom: Color) {
    quad(
        [r.point(), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())],
        [top, top, bottom, bottom],
    );
}

/// Mortar lines on a wall face from `a` to `b` (its top edge), three courses deep, with
/// staggered joints.
fn coursing(a: Vec2, b: Vec2, height: f32, mortar: Color, seed: i32) {
    const ROWS: i32 = 3;
    for row in 1..ROWS {
        let y = height * row as f32 / ROWS as f32;
        let (p, q) = (a + vec2(0.0, y), b + vec2(0.0, y));
        draw_line(p.x, p.y, q.x, q.y, 1.2, mortar);
    }
    for row in 0..ROWS {
        let (y0, y1) = (height * row as f32 / ROWS as f32, height * (row + 1) as f32 / ROWS as f32);
        let offset = if row % 2 == 0 { 0.0 } else { 0.5 };
        for k in 0..3 {
            let t = ((k as f32 + offset) / 2.5 + grain(seed, row * 5 + k) * 0.08).fract();
            if t < 0.06 || t > 0.94 {
                continue;
            }
            let x = a.lerp(b, t);
            draw_line(x.x, x.y + y0, x.x, x.y + y1, 1.2, mortar);
        }
    }
}

/// 1 while the segment is struck, fading to 0.
fn shaking(view: &View, index: usize) -> f32 {
    match view.animator.current() {
        Some(p) => match p.event {
            BattleEvent::Battered { segment, .. } if segment == index => 1.0 - p.progress(),
            BattleEvent::CatapultFired { segment, damage } if segment == index && damage > 0 => {
                ((p.progress() - 0.85) / 0.15).clamp(0.0, 1.0)
            }
            _ => 0.0,
        },
        None => 0.0,
    }
}

/// An arched gateway with a pair of iron-banded doors, in the front of the gate's block.
fn gate(layout: &HexLayout, ground: [Vec2; 6], height: f32) {
    // In the lower right face, the one the next stretch of wall leaves in view.
    let feet = ground[1].lerp(ground[0], 0.5) + vec2(0.0, layout.radius * 0.02);
    let tall = height;
    let arch_w = layout.hex_width() * 0.34;
    let arch_h = tall * 0.8;
    let left = feet.x - arch_w * 0.5;
    let spring = feet.y - arch_h + arch_w * 0.5;
    // The dark opening.
    draw_rectangle(left - 2.0, spring, arch_w + 4.0, feet.y - spring, OUTLINE);
    draw_circle(feet.x, spring, arch_w * 0.5 + 2.0, OUTLINE);
    // Two leaves of planks.
    let door = |x0: f32, x1: f32, lit: f32| {
        let top = |x: f32| spring - ((arch_w * 0.5).powi(2) - (x - feet.x).powi(2)).max(0.0).sqrt();
        let face = mix(TIMBER, WHITE, lit);
        quad(
            [vec2(x0, top(x0)), vec2(x1, top(x1)), vec2(x1, feet.y), vec2(x0, feet.y)],
            [face, face, mix(face, TIMBER_DARK, 0.6), mix(face, TIMBER_DARK, 0.6)],
        );
        let planks = 3;
        for i in 1..planks {
            let x = x0 + (x1 - x0) * i as f32 / planks as f32;
            draw_line(x, top(x), x, feet.y, 1.0, faded(TIMBER_DARK, 0.8));
        }
    };
    let inset = arch_w * 0.06;
    door(left + inset, feet.x - 1.0, 0.10);
    door(feet.x + 1.0, left + arch_w - inset, 0.0);
    for y in [0.35, 0.75] {
        let y = feet.y - arch_h * y * 0.8;
        draw_line(left + inset, y, left + arch_w - inset, y, (tall * 0.05).max(1.5), IRON);
    }
    disc(vec2(feet.x - arch_w * 0.12, feet.y - arch_h * 0.32), tall * 0.035, skin::BRASS, skin::BRASS_DEEP);
    disc(vec2(feet.x + arch_w * 0.12, feet.y - arch_h * 0.32), tall * 0.035, skin::BRASS, skin::BRASS_DEEP);
}

/// Dark cracks down the face of the masonry, more of them the more worn it is.
fn cracks(layout: &HexLayout, hex: Hex, tall: f32, jolt: Vec2, wear: f32) {
    if wear <= 0.0 {
        return;
    }
    let feet = layout.center(hex) + jolt + vec2(0.0, layout.radius * 0.75);
    let wide = layout.hex_width() * 0.8;
    let count = (wear * 4.0).ceil() as i32;
    for i in 0..count {
        let start = feet + vec2((grain(hex.q + i, hex.r) - 0.5) * wide * 0.8, -tall * (0.95 - 0.1 * i as f32));
        let mut points = vec![start];
        let mut at = start;
        for step in 0..4 {
            let swing = (grain(hex.q * 3 + i, hex.r + step) - 0.5) * wide * 0.3;
            at += vec2(swing, tall * 0.18);
            points.push(at);
        }
        polyline(&points, (tall * 0.035).max(1.5), faded(OUTLINE, 0.85));
    }
}

/// A slim bar under a damaged segment: what is left of it.
fn health_bar(layout: &HexLayout, hex: Hex, share: f32) {
    let centre = layout.center(hex);
    let w = layout.hex_width() * 0.56;
    let h = (layout.radius * 0.11).max(3.0);
    let r = Rect::new(centre.x - w * 0.5, centre.y + layout.radius * 0.62, w, h);
    draw_rectangle(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, OUTLINE);
    let fill = mix(rgb(220, 70, 40), rgb(236, 206, 112), share);
    draw_rectangle(r.x, r.y, r.w * share.clamp(0.0, 1.0), r.h, fill);
}

/// A round arrow tower with a conical roof in the defender's colour. The keep is bigger.
pub fn tower(view: &View, walls: &[Hex], index: usize) {
    let Some(t) = view.battle.siege().and_then(|s| s.towers().get(index)) else {
        return;
    };
    let layout = &view.screen.hex;
    let theme = view.theme;
    let raised = if t.keep {
        0.0
    } else {
        block(theme, layout, t.hex, wall_height(layout), Vec2::ZERO, walls);
        wall_height(layout) * 0.75
    };
    let roof_colour = view.sides[1].color;
    let (face, mortar) = stone(theme);
    let (feet, base) = footing(layout, t.hex);
    let feet = feet - vec2(0.0, raised);
    let (tall, wide) = if t.keep {
        (base * 2.0, layout.hex_width() * 0.86)
    } else {
        (base * 1.6, layout.hex_width() * 0.72)
    };
    soft_ellipse(feet + vec2(wide * 0.12, 0.0), vec2(wide * 0.9, base * 0.34), 0.5, faded(skin::NIGHT, 0.55));
    let body = Rect::new(feet.x - wide * 0.5, feet.y - tall, wide, tall);
    let seed = t.hex.q * 41 + t.hex.r;
    courses(body, 6, face, mortar, seed);
    draw_rectangle(body.x, body.y, wide * 0.18, tall, faded(WHITE, 0.08));
    draw_rectangle(body.right() - wide * 0.26, body.y, wide * 0.26, tall, faded(skin::NIGHT, 0.28));
    // A corbelled gallery under the roof.
    let gallery = Rect::new(body.x - wide * 0.08, body.y - tall * 0.06, wide * 1.16, tall * 0.11);
    courses(gallery, 1, mix(face, WHITE, 0.10), mortar, seed + 7);
    // Arrow slits.
    for (dx, dy) in [(-0.18, 0.30), (0.16, 0.56)] {
        let slit = Rect::new(feet.x + wide * dx - wide * 0.04, body.y + tall * dy, wide * 0.08, tall * 0.16);
        draw_rectangle(slit.x, slit.y, slit.w, slit.h, skin::NIGHT);
    }
    // The roof: a lit half and a shaded half.
    let eave = body.y - tall * 0.05;
    let apex = vec2(feet.x, eave - tall * if t.keep { 0.62 } else { 0.55 });
    let (l, r) = (vec2(gallery.x - wide * 0.04, eave), vec2(gallery.right() + wide * 0.04, eave));
    let lit = mix(roof_colour, WHITE, 0.10);
    let dim = mix(roof_colour, skin::NIGHT, 0.55);
    draw_triangle(apex, l, vec2(feet.x, eave), lit);
    draw_triangle(apex, vec2(feet.x, eave), r, dim);
    draw_line(l.x, l.y, r.x, r.y, (tall * 0.03).max(1.5), mix(roof_colour, skin::NIGHT, 0.7));
    // A pennant streaming from the tip.
    let pole_top = apex - vec2(0.0, tall * 0.22);
    draw_line(apex.x, apex.y, pole_top.x, pole_top.y, (tall * 0.02).max(1.2), TIMBER_DARK);
    let wave = (get_time() as f32 * 3.0 + index as f32).sin() * tall * 0.02;
    draw_triangle(
        pole_top,
        pole_top + vec2(0.0, tall * 0.09),
        pole_top + vec2(wide * 0.42, tall * 0.045 + wave),
        mix(roof_colour, WHITE, 0.25),
    );
}

/// Where tower `index` looses its arrows from.
fn tower_top(view: &View, index: usize) -> Option<Vec2> {
    let t = view.battle.siege()?.towers().get(index)?;
    let layout = &view.screen.hex;
    let (feet, base) = footing(layout, t.hex);
    let raised = if t.keep { 0.0 } else { wall_height(layout) * 0.75 };
    Some(feet - vec2(0.0, raised + base * if t.keep { 1.9 } else { 1.5 }))
}

/// Art id of the catapult's painted picture.
const PAINTED_CATAPULT: &str = "unit/machine.catapult";

/// The attacker's catapult: its painted picture, rocking as it throws; failing that, a
/// wheeled frame and a throwing arm, swung forward while it throws.
pub fn catapult(view: &View) {
    let Some(siege) = view.battle.siege() else {
        return;
    };
    let layout = &view.screen.hex;
    let c = layout.center(siege.catapult());
    let r = layout.radius;
    let swing = match view.animator.current() {
        Some(p) if matches!(p.event, BattleEvent::CatapultFired { .. }) => {
            let t = p.progress();
            if t < 0.2 {
                t / 0.2
            } else {
                1.0 - ((t - 0.2) / 0.8)
            }
        }
        _ => 0.0,
    };
    soft_ellipse(c + vec2(0.0, r * 0.55), vec2(r * 1.0, r * 0.3), 0.5, faded(skin::NIGHT, 0.5));
    if let Some(sprite) = view.pictures.art.get(PAINTED_CATAPULT) {
        // The painted engine rocks back as it throws and settles again.
        let size = sprite.size();
        let height = (r * 2.4).min(r * 2.6 * size.y / size.x.max(1.0));
        let foot = c + vec2(-swing * r * 0.10, r * 0.62);
        crate::art::draw_anchored(sprite, foot, height * (1.0 + 0.04 * swing), false);
        return;
    }
    // Frame and wheels.
    let beam = Rect::new(c.x - r * 0.8, c.y + r * 0.18, r * 1.6, r * 0.2);
    draw_rectangle(beam.x - 1.5, beam.y - 1.5, beam.w + 3.0, beam.h + 3.0, OUTLINE);
    quad(
        [beam.point(), vec2(beam.right(), beam.y), vec2(beam.right(), beam.bottom()), vec2(beam.x, beam.bottom())],
        [mix(TIMBER, WHITE, 0.15), mix(TIMBER, WHITE, 0.15), TIMBER_DARK, TIMBER_DARK],
    );
    let pivot = c + vec2(r * 0.05, -r * 0.42);
    for foot in [beam.x + r * 0.25, beam.right() - r * 0.3] {
        draw_line(foot, beam.y, pivot.x, pivot.y, r * 0.14 + 2.0, OUTLINE);
        draw_line(foot, beam.y, pivot.x, pivot.y, r * 0.14, TIMBER);
    }
    // The arm: at rest the bucket lies low behind; thrown, it points up and forward.
    let angle = (160.0 + 120.0 * swing) * PI / 180.0;
    let along = vec2(angle.cos(), angle.sin());
    let tip = pivot + along * r * 1.05;
    let back = pivot - along * r * 0.32;
    draw_line(back.x, back.y, tip.x, tip.y, r * 0.12 + 2.0, OUTLINE);
    draw_line(back.x, back.y, tip.x, tip.y, r * 0.12, mix(TIMBER, WHITE, 0.08));
    // Counterweight box and bucket.
    let weight = Rect::new(back.x - r * 0.17, back.y - r * 0.12, r * 0.34, r * 0.28);
    draw_rectangle(weight.x - 1.5, weight.y - 1.5, weight.w + 3.0, weight.h + 3.0, OUTLINE);
    draw_rectangle(weight.x, weight.y, weight.w, weight.h, IRON);
    disc(tip, r * 0.16, TIMBER_DARK, OUTLINE);
    if swing < 0.5 {
        let (face, mortar) = stone(view.theme);
        disc(tip - vec2(0.0, r * 0.06), r * 0.11, face, mortar);
    }
    disc(pivot, r * 0.08, skin::BRASS, skin::BRASS_DEEP);
    for x in [beam.x + r * 0.22, beam.right() - r * 0.22] {
        let hub = vec2(x, beam.bottom() + r * 0.08);
        disc(hub, r * 0.26, OUTLINE, OUTLINE);
        disc(hub, r * 0.22, TIMBER, TIMBER_DARK);
        for k in 0..4 {
            let a = k as f32 * PI / 4.0;
            let spoke = vec2(a.cos(), a.sin()) * r * 0.2;
            draw_line(hub.x - spoke.x, hub.y - spoke.y, hub.x + spoke.x, hub.y + spoke.y, 1.5, TIMBER_DARK);
        }
        disc(hub, r * 0.06, IRON, OUTLINE);
    }
}

/// Stones in flight, tower arrows and the dust of a breach.
pub fn missiles(view: &View) {
    let (Some(siege), Some(playing)) = (view.battle.siege(), view.animator.current()) else {
        return;
    };
    let layout = &view.screen.hex;
    let r = layout.radius;
    let t = playing.progress();
    match playing.event {
        BattleEvent::CatapultFired { segment, damage } => {
            let Some(target) = siege.segments().get(segment) else {
                return;
            };
            let from = layout.center(siege.catapult()) - vec2(0.0, r * 1.2);
            let (feet, tall) = footing(layout, target.hex);
            let to = feet - vec2(0.0, tall * 0.6);
            let flight = ((t - 0.15) / 0.75).clamp(0.0, 1.0);
            if t > 0.15 && t < 0.9 {
                let at = from.lerp(to, flight) - vec2(0.0, (flight * PI).sin() * r * 4.0);
                soft_ellipse(at + vec2(0.0, r * 0.1), Vec2::splat(r * 0.24), 0.3, faded(skin::NIGHT, 0.35));
                let (face, mortar) = stone(view.theme);
                disc(at, r * 0.17, face, mortar);
            }
            if t >= 0.88 {
                let burst = (t - 0.88) / 0.12;
                let size = if damage > 0 { 1.0 } else { 0.6 };
                dust(to, r * size * (0.6 + burst), 1.0 - burst);
            }
        }
        BattleEvent::Breached { segment } => {
            if let Some(s) = siege.segments().get(segment) {
                dust(layout.center(s.hex) - vec2(0.0, r * 0.3), r * (0.8 + t), 1.0 - t);
            }
        }
        BattleEvent::TowerShot { tower, target } => {
            let (Some(from), Some(to)) = (tower_top(view, tower), view.animator.front_pixel(target, layout)) else {
                return;
            };
            let to = to - vec2(0.0, r * 0.5);
            let along = |k: f32| from.lerp(to, k) - vec2(0.0, (k * PI).sin() * r * 1.2);
            let head = along(t);
            let tail = along((t - 0.08).max(0.0));
            draw_line(tail.x, tail.y, head.x, head.y, (r * 0.07).max(2.0) + 2.0, OUTLINE);
            draw_line(tail.x, tail.y, head.x, head.y, (r * 0.07).max(2.0), skin::IVORY);
            let dir = (head - tail).normalize_or_zero();
            let side = vec2(-dir.y, dir.x) * r * 0.1;
            draw_triangle(head + dir * r * 0.16, head + side, head - side, IRON);
        }
        _ => {}
    }
}

/// A puff of grey dust and grit, fading with `life` (1 to 0).
fn dust(at: Vec2, size: f32, life: f32) {
    let life = life.clamp(0.0, 1.0);
    for i in 0..5 {
        let a = i as f32 * 1.3;
        let p = at + vec2(a.cos(), a.sin() * 0.6) * size * 0.45;
        soft_ellipse(p, vec2(size * 0.55, size * 0.4), 0.3, Color::new(0.62, 0.58, 0.52, 0.55 * life));
    }
}
