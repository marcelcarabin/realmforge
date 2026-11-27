//! The tokens on the adventure map: towns, objects, heroes and the planned path.
//!
//! Everything is drawn relative to a tile rectangle, so it scales with zoom.

use super::style::{self, CREAM, GOLD};
use super::theme::{player_color, resource_color};
use super::widgets::Ui;
use macroquad::prelude::*;
use realm_adventure::{AttributeKind, MapObject};
use realm_core::PlayerId;

const SHADE: Color = style::OUTLINE;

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

fn shadow(r: Rect, x: f32, y: f32, radius: f32) {
    style::ground_shadow(pt(r, x, y), radius * r.w);
}

/// `r` raised or lowered by an idle bob.
fn bobbing(r: Rect, time: f32, phase: f32, height: f32) -> Rect {
    Rect { y: r.y + style::bob(time, phase) * height * r.h, ..r }
}

/// A keep between two turrets with pointed caps.
pub fn town(r: Rect, color: Color, time: f32) {
    let wall = Color::new(0.83, 0.77, 0.63, 1.0);
    let shade = Color::new(0.64, 0.56, 0.45, 1.0);
    shadow(r, 0.54, 0.90, 0.50);
    for x in [0.08, 0.72] {
        fill(r, x, 0.40, 0.20, 0.50, wall);
        fill(r, x + 0.13, 0.40, 0.07, 0.50, shade);
        fill(r, x + 0.07, 0.52, 0.05, 0.10, SHADE);
    }
    fill(r, 0.24, 0.52, 0.52, 0.38, wall);
    for i in 0..4 {
        fill(r, 0.28 + 0.13 * i as f32, 0.45, 0.07, 0.08, wall);
    }
    for y in [0.62, 0.76] {
        line(r, (0.28, y), (0.72, y), 0.018, shade);
    }
    for x in [0.04, 0.68] {
        tri(r, (x, 0.42), (x + 0.28, 0.42), (x + 0.14, 0.12), color);
        line(r, (x, 0.42), (x + 0.28, 0.42), 0.035, SHADE);
    }
    line(r, (0.5, 0.46), (0.5, 0.02), 0.04, SHADE);
    style::pennant(pt(r, 0.5, 0.03), r.w * 0.36, r.h * 0.19, color, time, r.x * 0.01);
    fill(r, 0.42, 0.68, 0.16, 0.22, SHADE);
    dot(r, 0.5, 0.68, 0.08, SHADE);
}

fn owner_flag(r: Rect, owner: Option<PlayerId>, time: f32) {
    if owner.is_some() {
        line(r, (0.70, 0.56), (0.70, 0.06), 0.05, SHADE);
        style::pennant(pt(r, 0.70, 0.07), r.w * 0.30, r.h * 0.19, player_color(owner), time, r.y * 0.02);
    }
}

/// An object other than a town; `ui` is for the labels and `phase` keeps tiles out of step.
pub fn object(ui: &Ui, r: Rect, object: &MapObject, time: f32, phase: f32) {
    match object {
        MapObject::Town(_) => town(r, player_color(None), time),
        MapObject::Mine { kind, owner } => {
            shadow(r, 0.55, 0.90, 0.48);
            tri(r, (0.05, 0.9), (0.95, 0.9), (0.5, 0.30), Color::new(0.30, 0.21, 0.15, 1.0));
            tri(r, (0.05, 0.9), (0.45, 0.9), (0.5, 0.30), Color::new(0.43, 0.31, 0.21, 1.0));
            dot(r, 0.5, 0.76, 0.19, SHADE);
            dot(r, 0.5, 0.76, 0.15, resource_color(*kind));
            // The pick: a handle crossed by a curved head.
            line(r, (0.22, 0.72), (0.60, 0.24), 0.07, Color::new(0.74, 0.52, 0.28, 1.0));
            let steel = Color::new(0.85, 0.87, 0.92, 1.0);
            line(r, (0.34, 0.10), (0.60, 0.22), 0.08, steel);
            line(r, (0.60, 0.22), (0.74, 0.48), 0.08, steel);
            owner_flag(r, *owner, time);
        }
        MapObject::Pile { kind, .. } => {
            shadow(r, 0.53, 0.84, 0.40);
            let color = resource_color(*kind);
            for (x, y) in [(0.34, 0.68), (0.66, 0.68), (0.50, 0.44)] {
                dot(r, x, y, 0.20, SHADE);
                dot(r, x, y, 0.16, color);
                dot(r, x - 0.05, y - 0.05, 0.04, WHITE);
            }
            // A passing glint.
            let spark = ((time * 1.4 + phase).sin() - 0.8).max(0.0) * 5.0;
            if spark > 0.0 {
                let arm = 0.14 * spark;
                line(r, (0.68 - arm, 0.30), (0.68 + arm, 0.30), 0.03, WHITE);
                line(r, (0.68, 0.30 - arm), (0.68, 0.30 + arm), 0.03, WHITE);
            }
        }
        MapObject::Chest { .. } => {
            let wood = Color::new(0.52, 0.30, 0.14, 1.0);
            shadow(r, 0.54, 0.84, 0.44);
            fill(r, 0.16, 0.38, 0.68, 0.46, SHADE);
            fill(r, 0.19, 0.41, 0.62, 0.17, wood);
            fill(r, 0.19, 0.61, 0.62, 0.20, wood);
            for x in [0.30, 0.64] {
                fill(r, x, 0.41, 0.07, 0.40, GOLD);
            }
            fill(r, 0.44, 0.54, 0.12, 0.15, GOLD);
        }
        MapObject::Shrine { attribute, .. } => {
            shadow(r, 0.55, 0.90, 0.42);
            fill(r, 0.14, 0.80, 0.72, 0.12, Color::new(0.55, 0.53, 0.52, 1.0));
            tri(r, (0.24, 0.80), (0.76, 0.80), (0.50, 0.06), Color::new(0.88, 0.85, 0.90, 1.0));
            tri(r, (0.50, 0.80), (0.76, 0.80), (0.50, 0.06), Color::new(0.68, 0.64, 0.74, 1.0));
            let letter = match attribute {
                AttributeKind::Might => "M",
                AttributeKind::Ward => "W",
                AttributeKind::Arcana => "A",
                AttributeKind::Lore => "L",
            };
            let label = Rect::new(r.x, r.y + r.h * 0.42, r.w, r.h * 0.38);
            ui.text_centered(letter, label, r.w * 0.46 / ui.scale, Color::new(0.25, 0.10, 0.40, 1.0));
        }
        MapObject::Guard { count, .. } => {
            shadow(r, 0.5, 0.66, 0.34);
            let beast = bobbing(r, time, phase, 0.035);
            let hide = Color::new(0.45, 0.09, 0.09, 1.0);
            tri(beast, (0.14, 0.20), (0.38, 0.30), (0.20, 0.02), SHADE);
            tri(beast, (0.86, 0.20), (0.62, 0.30), (0.80, 0.02), SHADE);
            dot(beast, 0.5, 0.40, 0.31, SHADE);
            dot(beast, 0.5, 0.40, 0.27, hide);
            for x in [0.40, 0.60] {
                dot(beast, x, 0.36, 0.05, GOLD);
            }
            let badge = Rect::new(r.x + r.w * 0.12, r.y + r.h * 0.64, r.w * 0.76, r.h * 0.34);
            draw_rectangle(badge.x, badge.y, badge.w, badge.h, SHADE);
            draw_rectangle_lines(badge.x, badge.y, badge.w, badge.h, r.w * 0.05, style::BRASS);
            ui.text_centered(&count.to_string(), badge, r.w * 0.40 / ui.scale, CREAM);
        }
        MapObject::Portal { .. } => {
            shadow(r, 0.55, 0.90, 0.40);
            dot(r, 0.5, 0.5, 0.44, SHADE);
            for (i, (radius, glow)) in [(0.40, 0.25), (0.28, 0.55), (0.16, 0.85)].into_iter().enumerate() {
                let p = pt(r, 0.5, 0.5);
                let swell = 1.0 + 0.08 * (time * 3.0 + phase - i as f32 * 1.4).sin();
                let color = Color::new(0.45 + glow * 0.4, glow * 0.5, 1.0, 1.0);
                draw_circle_lines(p.x, p.y, radius * swell * r.w, r.w * 0.07, color);
            }
            dot(r, 0.5, 0.5, 0.06, WHITE);
        }
    }
}

/// A hero: a waving swallow-tailed banner on a pole over a round base.
pub fn hero(r: Rect, color: Color, selected: bool, time: f32, phase: f32) {
    if selected {
        style::glow_ring(pt(r, 0.5, 0.5), r.w * 0.52, time);
    }
    shadow(r, 0.40, 0.90, 0.28);
    let r = bobbing(r, time, phase, 0.03);
    dot(r, 0.34, 0.82, 0.16, SHADE);
    dot(r, 0.34, 0.82, 0.12, style::BRASS);
    dot(r, 0.34, 0.81, 0.08, color);
    line(r, (0.34, 0.82), (0.34, 0.06), 0.07, SHADE);
    line(r, (0.34, 0.80), (0.34, 0.08), 0.03, style::BRASS);
    style::pennant(pt(r, 0.36, 0.10), r.w * 0.58, r.h * 0.46, color, time, phase);
    dot(r, 0.34, 0.07, 0.07, GOLD);
    dot(r, 0.52, 0.33, 0.07, CREAM);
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
