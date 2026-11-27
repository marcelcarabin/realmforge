//! The look of the adventure map: terrain, roads, objects, heroes and fog.
//!
//! Everything is drawn relative to a tile rectangle, so it scales with zoom.

use super::theme::{player_color, resource_color};
use super::widgets::{Ui, ACCENT, INK};
use macroquad::prelude::*;
use realm_adventure::{AttributeKind, Map, MapObject, Terrain};
use realm_core::{PlayerId, Tile};

const SHADE: Color = Color::new(0.07, 0.05, 0.06, 1.0);

/// A point inside `r`, with both coordinates running 0..1.
fn pt(r: Rect, x: f32, y: f32) -> Vec2 {
    vec2(r.x + x * r.w, r.y + y * r.h)
}

fn fill(r: Rect, x: f32, y: f32, w: f32, h: f32, color: Color) {
    draw_rectangle(r.x + x * r.w, r.y + y * r.h, w * r.w, h * r.h, color);
}

fn tri(r: Rect, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
    draw_triangle(pt(r, a.0, a.1), pt(r, b.0, b.1), pt(r, c.0, c.1), color);
}

fn line(r: Rect, a: (f32, f32), b: (f32, f32), thickness: f32, color: Color) {
    let (a, b) = (pt(r, a.0, a.1), pt(r, b.0, b.1));
    draw_line(a.x, a.y, b.x, b.y, thickness * r.w, color);
}

fn dot(r: Rect, x: f32, y: f32, radius: f32, color: Color) {
    let p = pt(r, x, y);
    draw_circle(p.x, p.y, radius * r.w, color);
}

pub fn terrain_color(terrain: Terrain) -> Color {
    match terrain {
        Terrain::Grass => Color::new(0.36, 0.55, 0.27, 1.0),
        Terrain::Forest => Color::new(0.24, 0.43, 0.22, 1.0),
        Terrain::Hills => Color::new(0.52, 0.50, 0.28, 1.0),
        Terrain::Sand => Color::new(0.80, 0.70, 0.46, 1.0),
        Terrain::Snow => Color::new(0.85, 0.89, 0.93, 1.0),
        Terrain::Swamp => Color::new(0.30, 0.34, 0.25, 1.0),
        Terrain::Water => Color::new(0.15, 0.33, 0.55, 1.0),
        Terrain::Mountain => Color::new(0.38, 0.34, 0.33, 1.0),
    }
}

/// A fixed pseudo-random number per tile, to vary the decorations.
fn speckle(tile: Tile) -> u32 {
    (tile.x as u32).wrapping_mul(73_856_093) ^ (tile.y as u32).wrapping_mul(19_349_663)
}

pub fn terrain(map: &Map, tile: Tile, r: Rect) {
    let Some(kind) = map.terrain(tile) else { return };
    let noise = speckle(tile);
    let mut base = terrain_color(kind);
    let lift = ((noise >> 4) % 5) as f32 * 0.008 - 0.016;
    base.r += lift;
    base.g += lift;
    base.b += lift;
    // A pixel of overlap hides seams at fractional positions.
    draw_rectangle(r.x, r.y, r.w + 1.0, r.h + 1.0, base);
    let jitter = ((noise % 7) as f32 - 3.0) * 0.025;
    match kind {
        Terrain::Forest => {
            for (x, y) in [(0.30, 0.45), (0.68, 0.70)] {
                let x = x + jitter;
                fill(r, x - 0.03, y + 0.1, 0.06, 0.12, Color::new(0.30, 0.18, 0.10, 1.0));
                tri(r, (x - 0.2, y + 0.13), (x + 0.2, y + 0.13), (x, y - 0.27), Color::new(0.11, 0.29, 0.14, 1.0));
            }
        }
        Terrain::Mountain => {
            tri(r, (0.02, 0.92), (0.98, 0.92), (0.50 + jitter, 0.08), Color::new(0.54, 0.49, 0.47, 1.0));
            tri(r, (0.36 + jitter, 0.33), (0.64 + jitter, 0.33), (0.50 + jitter, 0.08), WHITE);
        }
        Terrain::Hills => {
            let hump = Color::new(0.43, 0.41, 0.22, 1.0);
            for (x, y) in [(0.34, 0.52), (0.66, 0.78)] {
                tri(r, (x - 0.28, y), (x + 0.28, y), (x + jitter, y - 0.2), hump);
            }
        }
        Terrain::Water => {
            let foam = Color::new(0.45, 0.66, 0.85, 0.7);
            let y = 0.40 + jitter;
            line(r, (0.2, y), (0.35, y - 0.08), 0.04, foam);
            line(r, (0.35, y - 0.08), (0.5, y), 0.04, foam);
            line(r, (0.52, y + 0.3), (0.65, y + 0.23), 0.04, foam);
            line(r, (0.65, y + 0.23), (0.78, y + 0.3), 0.04, foam);
        }
        Terrain::Swamp => {
            for (x, y) in [(0.28, 0.35), (0.7, 0.65)] {
                fill(r, x - 0.15, y + 0.06, 0.3, 0.07, Color::new(0.18, 0.26, 0.24, 1.0));
                line(r, (x + jitter, y + 0.08), (x + jitter, y - 0.14), 0.04, Color::new(0.52, 0.58, 0.30, 1.0));
            }
        }
        Terrain::Sand => {
            for (x, y) in [(0.25, 0.3), (0.6, 0.55), (0.35, 0.78)] {
                dot(r, x + jitter, y, 0.035, Color::new(0.66, 0.55, 0.33, 1.0));
            }
        }
        Terrain::Snow => {
            for (x, y) in [(0.3, 0.7), (0.72, 0.32)] {
                dot(r, x + jitter, y, 0.05, WHITE);
            }
        }
        Terrain::Grass => {
            if noise.is_multiple_of(3) {
                let blade = Color::new(0.50, 0.70, 0.34, 1.0);
                for dx in [-0.08, 0.0, 0.08] {
                    line(r, (0.5 + jitter, 0.68), (0.5 + jitter + dx, 0.54), 0.025, blade);
                }
            }
        }
    }
}

/// A road runs from the tile centre half way to each neighbouring road.
pub fn road(map: &Map, tile: Tile, r: Rect) {
    if !map.has_road(tile) {
        return;
    }
    let color = Color::new(0.72, 0.58, 0.38, 1.0);
    for n in tile.neighbors() {
        let diagonal = n.x != tile.x && n.y != tile.y;
        // Skip a diagonal link when the road already turns the corner.
        let cornered = diagonal && (map.has_road(Tile::new(n.x, tile.y)) || map.has_road(Tile::new(tile.x, n.y)));
        if map.has_road(n) && !cornered {
            let (dx, dy) = ((n.x - tile.x) as f32, (n.y - tile.y) as f32);
            line(r, (0.5, 0.5), (0.5 + dx * 0.5, 0.5 + dy * 0.5), 0.18, color);
        }
    }
    dot(r, 0.5, 0.5, 0.11, color);
}

/// Land the viewer has never seen.
pub fn fog(tile: Tile, r: Rect) {
    draw_rectangle(r.x, r.y, r.w + 1.0, r.h + 1.0, Color::new(0.06, 0.06, 0.09, 1.0));
    let noise = speckle(tile);
    if noise.is_multiple_of(4) {
        let x = 0.2 + ((noise >> 8) % 60) as f32 / 100.0;
        let y = 0.2 + ((noise >> 16) % 60) as f32 / 100.0;
        dot(r, x, y, 0.03, Color::new(0.25, 0.25, 0.34, 1.0));
    }
}

/// A keep between two round turrets with pointed caps.
pub fn town(r: Rect, color: Color) {
    let wall = Color::new(0.82, 0.78, 0.68, 1.0);
    fill(r, 0.08, 0.40, 0.20, 0.50, wall);
    fill(r, 0.72, 0.40, 0.20, 0.50, wall);
    fill(r, 0.24, 0.52, 0.52, 0.38, wall);
    for i in 0..4 {
        fill(r, 0.28 + 0.13 * i as f32, 0.45, 0.07, 0.08, wall);
    }
    tri(r, (0.04, 0.42), (0.32, 0.42), (0.18, 0.12), color);
    tri(r, (0.68, 0.42), (0.96, 0.42), (0.82, 0.12), color);
    line(r, (0.5, 0.46), (0.5, 0.04), 0.04, SHADE);
    tri(r, (0.5, 0.04), (0.5, 0.24), (0.76, 0.14), color);
    fill(r, 0.42, 0.68, 0.16, 0.22, SHADE);
    dot(r, 0.5, 0.68, 0.08, SHADE);
}

fn pennant(r: Rect, owner: Option<PlayerId>) {
    if owner.is_some() {
        line(r, (0.82, 0.48), (0.82, 0.08), 0.05, SHADE);
        tri(r, (0.82, 0.08), (0.82, 0.28), (0.56, 0.18), player_color(owner));
    }
}

/// An object other than a town; `ui` is for the labels.
pub fn object(ui: &Ui, r: Rect, object: &MapObject) {
    match object {
        MapObject::Town(_) => town(r, player_color(None)),
        MapObject::Mine { kind, owner } => {
            tri(r, (0.05, 0.9), (0.95, 0.9), (0.5, 0.30), Color::new(0.24, 0.20, 0.19, 1.0));
            dot(r, 0.5, 0.76, 0.17, resource_color(*kind));
            // The pick: a handle crossed by a curved head.
            line(r, (0.22, 0.72), (0.60, 0.24), 0.07, Color::new(0.74, 0.52, 0.28, 1.0));
            let steel = Color::new(0.85, 0.87, 0.92, 1.0);
            line(r, (0.34, 0.10), (0.60, 0.22), 0.08, steel);
            line(r, (0.60, 0.22), (0.74, 0.48), 0.08, steel);
            pennant(r, *owner);
        }
        MapObject::Pile { kind, .. } => {
            let color = resource_color(*kind);
            for (x, y) in [(0.34, 0.68), (0.66, 0.68), (0.50, 0.44)] {
                dot(r, x, y, 0.20, SHADE);
                dot(r, x, y, 0.16, color);
                dot(r, x - 0.05, y - 0.05, 0.04, WHITE);
            }
        }
        MapObject::Chest { .. } => {
            let wood = Color::new(0.52, 0.30, 0.14, 1.0);
            fill(r, 0.16, 0.38, 0.68, 0.46, SHADE);
            fill(r, 0.19, 0.41, 0.62, 0.17, wood);
            fill(r, 0.19, 0.61, 0.62, 0.20, wood);
            for x in [0.30, 0.64] {
                fill(r, x, 0.41, 0.07, 0.40, ACCENT);
            }
            fill(r, 0.44, 0.54, 0.12, 0.15, ACCENT);
        }
        MapObject::Shrine { attribute, .. } => {
            fill(r, 0.14, 0.80, 0.72, 0.12, Color::new(0.55, 0.55, 0.60, 1.0));
            tri(r, (0.24, 0.80), (0.76, 0.80), (0.50, 0.06), Color::new(0.88, 0.86, 0.95, 1.0));
            let letter = match attribute {
                AttributeKind::Might => "M",
                AttributeKind::Ward => "W",
                AttributeKind::Arcana => "A",
                AttributeKind::Lore => "L",
            };
            let label = Rect::new(r.x, r.y + r.h * 0.42, r.w, r.h * 0.38);
            ui.text_centered(letter, label, r.w * 0.46 / ui.scale, Color::new(0.25, 0.12, 0.45, 1.0));
        }
        MapObject::Guard { count, .. } => {
            let hide = Color::new(0.40, 0.08, 0.10, 1.0);
            tri(r, (0.14, 0.20), (0.38, 0.30), (0.20, 0.02), SHADE);
            tri(r, (0.86, 0.20), (0.62, 0.30), (0.80, 0.02), SHADE);
            dot(r, 0.5, 0.40, 0.28, hide);
            for x in [0.40, 0.60] {
                dot(r, x, 0.36, 0.05, ACCENT);
            }
            let badge = Rect::new(r.x + r.w * 0.12, r.y + r.h * 0.62, r.w * 0.76, r.h * 0.34);
            draw_rectangle(badge.x, badge.y, badge.w, badge.h, SHADE);
            ui.text_centered(&count.to_string(), badge, r.w * 0.40 / ui.scale, INK);
        }
        MapObject::Portal { .. } => {
            let rings = [(0.40, 0.25), (0.28, 0.55), (0.16, 0.85)];
            dot(r, 0.5, 0.5, 0.44, SHADE);
            for (radius, glow) in rings {
                let p = pt(r, 0.5, 0.5);
                draw_circle_lines(p.x, p.y, radius * r.w, r.w * 0.07, Color::new(0.45 + glow * 0.4, glow * 0.5, 1.0, 1.0));
            }
            dot(r, 0.5, 0.5, 0.06, WHITE);
        }
    }
}

/// A hero: a swallow-tailed banner on a pole over a round base.
pub fn hero(r: Rect, color: Color, selected: bool) {
    if selected {
        let p = pt(r, 0.5, 0.5);
        draw_circle_lines(p.x, p.y, r.w * 0.52, r.w * 0.08, ACCENT);
    }
    dot(r, 0.34, 0.84, 0.15, SHADE);
    dot(r, 0.34, 0.84, 0.10, color);
    line(r, (0.34, 0.84), (0.34, 0.08), 0.07, SHADE);
    dot(r, 0.34, 0.08, 0.06, ACCENT);
    tri(r, (0.36, 0.10), (0.92, 0.12), (0.36, 0.34), color);
    tri(r, (0.36, 0.34), (0.92, 0.56), (0.36, 0.58), color);
    line(r, (0.36, 0.10), (0.92, 0.12), 0.035, SHADE);
    line(r, (0.36, 0.58), (0.92, 0.56), 0.035, SHADE);
    dot(r, 0.50, 0.34, 0.08, INK);
}

/// One step of the planned path; the destination is marked with a cross.
pub fn path_mark(r: Rect, today: bool, destination: bool) {
    let color = if today { Color::new(0.35, 0.95, 0.30, 1.0) } else { Color::new(0.68, 0.68, 0.72, 1.0) };
    if destination {
        for (a, b) in [((0.25, 0.25), (0.75, 0.75)), ((0.75, 0.25), (0.25, 0.75))] {
            line(r, a, b, 0.17, SHADE);
            line(r, a, b, 0.10, color);
        }
    } else {
        dot(r, 0.5, 0.5, 0.15, SHADE);
        dot(r, 0.5, 0.5, 0.11, color);
    }
}
