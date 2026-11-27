//! Colours for players, factions and resources, and the small shared emblems.

use super::widgets::{Ui, INK};
use macroquad::prelude::*;
use realm_core::{FactionId, PlayerId, ResourceKind, UnitStats};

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

/// A creature's badge: a faction-coloured hexagon carrying its tier.
pub fn unit_badge(ui: &Ui, unit: Option<&UnitStats>, centre: Vec2, radius: f32) {
    let color = unit.map_or(NEUTRAL, |u| faction_color(&u.faction));
    draw_poly(centre.x, centre.y, 6, radius, 30.0, color);
    draw_poly_lines(centre.x, centre.y, 6, radius, 30.0, ui.s(2.0), Color::new(0.05, 0.04, 0.05, 1.0));
    let tier = unit.map_or_else(|| "?".to_string(), |u| u.tier.to_string());
    let r = Rect::new(centre.x - radius, centre.y - radius, radius * 2.0, radius * 2.0);
    ui.text_centered(&tier, r, radius * 1.4 / ui.scale, INK);
}
