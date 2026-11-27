//! Adventure map, towns, menus, hot-seat handover and victory screens. Owned by `ui-world`.

use crate::app::App;

/// Draws and handles input for every screen except `Screen::Battle`, one frame.
pub fn frame(app: &mut App) {
    macroquad::prelude::clear_background(macroquad::prelude::DARKGRAY);
    let _ = app;
}
