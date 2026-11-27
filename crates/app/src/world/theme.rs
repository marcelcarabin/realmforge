//! Colours for players, factions and resources, and the small shared emblems.

use super::format::resource_name;
use super::style;
use super::widgets::Ui;
use macroquad::prelude::*;
use realm_core::{FactionId, PlayerId, ResourceKind, Resources, UnitStats};

pub const NEUTRAL: Color = Color::new(0.62, 0.62, 0.60, 1.0);

pub fn player_color(player: Option<PlayerId>) -> Color {
    // Matches `form::SEAT_NAMES`.
    match player.map(|p| p.0 % 4) {
        Some(0) => Color::new(0.82, 0.18, 0.22, 1.0),
        Some(1) => Color::new(0.20, 0.46, 0.92, 1.0),
        Some(2) => Color::new(0.93, 0.64, 0.10, 1.0),
        Some(_) => Color::new(0.58, 0.30, 0.82, 1.0),
        None => NEUTRAL,
    }
}

pub fn faction_color(faction: &FactionId) -> Color {
    match faction.as_str() {
        "emberkin" => Color::new(0.86, 0.40, 0.16, 1.0),
        "tidewardens" => Color::new(0.14, 0.62, 0.66, 1.0),
        "thornfolk" => Color::new(0.38, 0.60, 0.22, 1.0),
        _ => NEUTRAL,
    }
}

pub fn resource_color(kind: ResourceKind) -> Color {
    match kind {
        ResourceKind::Gold => Color::new(1.00, 0.82, 0.18, 1.0),
        ResourceKind::Timber => Color::new(0.66, 0.42, 0.20, 1.0),
        ResourceKind::Stone => Color::new(0.74, 0.74, 0.78, 1.0),
        ResourceKind::Aether => Color::new(0.55, 0.85, 1.00, 1.0),
        ResourceKind::Glimmer => Color::new(0.95, 0.50, 0.90, 1.0),
        ResourceKind::Brimsalt => Color::new(0.95, 0.45, 0.20, 1.0),
    }
}

/// A creature's badge: a faction-coloured hexagon carrying its tier, gently bobbing.
pub fn unit_badge(ui: &Ui, unit: Option<&UnitStats>, centre: Vec2, radius: f32) {
    let color = unit.map_or(NEUTRAL, |u| faction_color(&u.faction));
    style::ground_shadow(centre + vec2(0.0, radius), radius);
    let bob = style::bob(get_time() as f32, centre.x * 0.05 + centre.y * 0.03);
    let centre = centre + vec2(0.0, bob * radius * 0.1);
    draw_poly(centre.x, centre.y, 6, radius, 30.0, color);
    draw_poly_lines(centre.x, centre.y, 6, radius, 30.0, ui.s(2.5), style::BRASS_DARK);
    let tier = unit.map_or_else(|| "?".to_string(), |u| u.tier.to_string());
    let r = Rect::new(centre.x - radius, centre.y - radius, radius * 2.0, radius * 2.0);
    ui.title(&tier, r, radius * 1.4 / ui.scale, style::CREAM);
}

/// A resource's gem: a cut stone in its colour.
pub fn resource_gem(centre: Vec2, radius: f32, kind: ResourceKind) {
    draw_poly(centre.x, centre.y, 6, radius * 1.3, 0.0, style::OUTLINE);
    draw_poly(centre.x, centre.y, 6, radius, 0.0, resource_color(kind));
    draw_circle(centre.x - radius * 0.3, centre.y - radius * 0.3, radius * 0.22, WHITE);
}

/// The gold-framed strip across the top: a title with the owner's shield, then the treasury.
pub fn resource_strip(ui: &Ui, r: Rect, owner: PlayerId, title: &str, stock: &Resources) {
    style::wood(r, ui.scale);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, ui.s(4.0), style::BRASS);
    draw_rectangle_lines(r.x + ui.s(5.0), r.y + ui.s(5.0), r.w - ui.s(10.0), r.h - ui.s(10.0), ui.s(1.5), style::GOLD);
    let mid = r.y + r.h / 2.0;
    let x = r.x + ui.s(20.0);
    let color = player_color(Some(owner));
    draw_rectangle(x, mid - ui.s(12.0), ui.s(20.0), ui.s(14.0), color);
    draw_triangle(vec2(x, mid + ui.s(2.0)), vec2(x + ui.s(20.0), mid + ui.s(2.0)), vec2(x + ui.s(10.0), mid + ui.s(13.0)), color);
    draw_line(x, mid - ui.s(12.0), x + ui.s(20.0), mid - ui.s(12.0), ui.s(2.0), style::GOLD);
    let title_w = r.w * 0.34;
    ui.text_fit(title, x + ui.s(34.0), mid + ui.s(10.0), 30.0, style::OUTLINE, title_w - ui.s(50.0));
    ui.text_fit(title, x + ui.s(32.0), mid + ui.s(8.0), 30.0, style::GOLD, title_w - ui.s(50.0));
    let slot = (r.w - title_w - ui.s(16.0)) / ResourceKind::ALL.len() as f32;
    for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
        let cell = Rect::new(r.x + title_w + i as f32 * slot, r.y + ui.s(9.0), slot - ui.s(6.0), r.h - ui.s(18.0));
        draw_rectangle(cell.x, cell.y, cell.w, cell.h, style::WOOD_DEEP);
        draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, ui.s(1.5), style::BRASS_DARK);
        resource_gem(vec2(cell.x + ui.s(15.0), mid), ui.s(7.0), kind);
        let amount = format!("{} {}", resource_name(kind), stock.get(kind));
        ui.text_fit(&amount, cell.x + ui.s(29.0), mid + ui.s(6.0), 20.0, style::CREAM, cell.w - ui.s(32.0));
    }
}
