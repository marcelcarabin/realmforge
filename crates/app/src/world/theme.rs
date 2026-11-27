//! Colours for players and the resource displays shared by the map and town screens.

use super::format::resource_name;
use super::paint;
use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use crate::style::{self, BAD, CREAM, TAN};
use macroquad::prelude::*;
use realm_core::{PlayerId, ResourceKind, Resources};

pub const NEUTRAL: Color = Color::new(0.74, 0.72, 0.68, 1.0);

pub fn player_color(player: Option<PlayerId>) -> Color {
    // Matches `form::SEAT_NAMES`.
    match player.map(|p| p.0 % 4) {
        Some(0) => Color::new(0.82, 0.17, 0.17, 1.0),
        Some(1) => Color::new(0.20, 0.48, 0.94, 1.0),
        Some(2) => Color::new(0.98, 0.68, 0.10, 1.0),
        Some(_) => Color::new(0.62, 0.32, 0.88, 1.0),
        None => NEUTRAL,
    }
}

/// A small banner on a brass pole: `foot` is where the pole meets the ground.
pub fn banner_pole(foot: Vec2, height: f32, colour: Color, time: f32, phase: f32) {
    let width = (height * 0.034).max(2.0);
    let top = foot.y - height;
    draw_rectangle(foot.x - width / 2.0 - 1.0, top, width + 2.0, height, style::OUTLINE);
    style::gradient_across(
        Rect::new(foot.x - width / 2.0, top, width, height),
        style::GOLD,
        style::BRASS_DARK,
    );
    style::pennant(vec2(foot.x + width / 2.0, top + width), height * 0.52, height * 0.30, colour, time, phase);
    draw_circle(foot.x, top, width * 1.25, style::OUTLINE);
    draw_circle(foot.x, top, width, style::GOLD);
}

/// Draws the non-zero parts of `cost` as icon and number pairs from `x`, centred on `y`.
/// Amounts that `stock` cannot cover are red. Returns where the row ends.
pub fn cost_row(ui: &Ui, cost: &Resources, stock: &Resources, x: f32, y: f32) -> f32 {
    let mut at = x;
    for kind in ResourceKind::ALL.into_iter().filter(|&k| cost.get(k) != 0) {
        paint::resource(ui, kind, vec2(at + ui.s(10.0), y), ui.s(22.0));
        let amount = cost.get(kind).to_string();
        let color = if stock.get(kind) >= cost.get(kind) { CREAM } else { BAD };
        ui.text(&amount, at + ui.s(23.0), y + ui.s(5.5), TINY, color);
        at += ui.s(23.0 + 8.0) + ui.width_of(&amount, TINY);
    }
    if at == x {
        ui.text("Free", x, y + ui.s(6.0), TINY, TAN);
    }
    at
}

/// The panel across the top: the owner's banner and a title, then the treasury.
pub fn resource_strip(ui: &Ui, r: Rect, owner: PlayerId, title: &str, stock: &Resources) {
    ui.panel(r);
    let mid = r.y + r.h / 2.0;
    let foot = vec2(r.x + ui.s(24.0), r.bottom() - ui.s(11.0));
    banner_pole(foot, r.h - ui.s(21.0), player_color(Some(owner)), get_time() as f32, 0.0);

    let title_w = r.w * 0.29;
    ui.heading(title, r.x + ui.s(60.0), mid + ui.s(9.0), HEADING, title_w - ui.s(68.0));
    let slot = (r.w - title_w - ui.s(14.0)) / ResourceKind::ALL.len() as f32;
    // Names appear only if every one of them fits.
    let named = ResourceKind::ALL.into_iter().all(|kind| {
        let used = ui.s(64.0) + ui.width_of(&stock.get(kind).to_string(), BODY);
        used + ui.width_of(resource_name(kind), SMALL) <= slot - ui.s(6.0)
    });
    let mut hovered = None;
    for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
        let cell = Rect::new(r.x + title_w + i as f32 * slot, r.y + ui.s(10.0), slot - ui.s(6.0), r.h - ui.s(20.0));
        ui.row(cell);
        paint::resource(ui, kind, vec2(cell.x + ui.s(23.0), mid), ui.s(34.0));
        let amount = stock.get(kind).to_string();
        ui.text(&amount, cell.x + ui.s(46.0), mid + ui.s(7.5), BODY, CREAM);
        if named {
            ui.text_right(resource_name(kind), cell.right() - ui.s(10.0), mid + ui.s(6.0), SMALL, TAN);
        }
        if ui.hovered(cell) {
            hovered = Some(resource_name(kind));
        }
    }
    if let Some(name) = hovered {
        ui.tooltip(&[name.to_string()], Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
}
