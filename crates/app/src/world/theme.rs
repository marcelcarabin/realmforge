//! Colours for players and the resource displays shared by the map and town screens.

use super::format::resource_name;
use super::widgets::{Ui, BODY, HEADING, SMALL};
use crate::style::{self, BAD, CREAM, TAN};
use macroquad::prelude::*;
use realm_core::{PlayerId, ResourceKind, Resources};

pub const NEUTRAL: Color = Color::new(0.74, 0.72, 0.68, 1.0);

pub fn player_color(player: Option<PlayerId>) -> Color {
    // Matches `form::SEAT_NAMES`.
    match player.map(|p| p.0 % 4) {
        Some(0) => Color::new(0.90, 0.22, 0.22, 1.0),
        Some(1) => Color::new(0.30, 0.56, 1.00, 1.0),
        Some(2) => Color::new(1.00, 0.72, 0.12, 1.0),
        Some(_) => Color::new(0.72, 0.40, 0.95, 1.0),
        None => NEUTRAL,
    }
}

/// Draws the non-zero parts of `cost` as icon and number pairs from `x`, centred on `y`.
/// Amounts that `stock` cannot cover are red. Returns where the row ends.
pub fn cost_row(ui: &Ui, cost: &Resources, stock: &Resources, x: f32, y: f32) -> f32 {
    let mut at = x;
    for kind in ResourceKind::ALL.into_iter().filter(|&k| cost.get(k) != 0) {
        ui.icon(&ui.art.resource_icon(kind), vec2(at + ui.s(8.0), y), 1.0, 0.0);
        let amount = cost.get(kind).to_string();
        let color = if stock.get(kind) >= cost.get(kind) { CREAM } else { BAD };
        ui.text(&amount, at + ui.s(19.0), y + ui.s(6.0), SMALL, color);
        at += ui.s(19.0 + 10.0) + ui.width_of(&amount, SMALL);
    }
    if at == x {
        ui.text("Free", x, y + ui.s(6.0), SMALL, TAN);
    }
    at
}

/// The panel across the top: the owner's flag and a title, then the treasury.
pub fn resource_strip(ui: &Ui, r: Rect, owner: PlayerId, title: &str, stock: &Resources) {
    ui.panel(r);
    let mid = r.y + r.h / 2.0;
    let flag = ui.art.flag();
    let scale = ui.art_scale(2.0);
    ui.sprite(&flag, vec2(r.x + ui.s(28.0), mid) - flag.size * scale / 2.0, scale, get_time() as f32, player_color(Some(owner)));

    let title_w = r.w * 0.28;
    ui.heading(title, r.x + ui.s(52.0), mid + ui.s(9.0), HEADING, title_w - ui.s(60.0));
    let slot = (r.w - title_w - ui.s(10.0)) / ResourceKind::ALL.len() as f32;
    // Names appear only if every one of them fits.
    let named = ResourceKind::ALL.into_iter().all(|kind| {
        let used = ui.s(66.0) + ui.width_of(&stock.get(kind).to_string(), BODY);
        used + ui.width_of(resource_name(kind), SMALL) <= slot - ui.s(6.0)
    });
    let mut hovered = None;
    for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
        let cell = Rect::new(r.x + title_w + i as f32 * slot, r.y + ui.s(8.0), slot - ui.s(6.0), r.h - ui.s(16.0));
        ui.row(cell);
        ui.icon(&ui.art.resource_icon(kind), vec2(cell.x + ui.s(23.0), mid), 2.0, 0.0);
        let amount = stock.get(kind).to_string();
        ui.text(&amount, cell.x + ui.s(46.0), mid + ui.s(7.0), BODY, CREAM);
        if named {
            ui.text_right(resource_name(kind), cell.right() - ui.s(9.0), mid + ui.s(6.0), SMALL, style::TAN);
        }
        if ui.hovered(cell) {
            hovered = Some(resource_name(kind));
        }
    }
    if let Some(name) = hovered {
        ui.tooltip(&[name.to_string()], Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
}
