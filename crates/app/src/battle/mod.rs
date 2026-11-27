//! The battle screen. Owned by `ui-battle`.

use crate::app::App;

/// Draws and handles input for `Screen::Battle`, one frame. When the battle has an outcome
/// and the player dismisses the result, call `session.finish_battle()` then `app.after_battle()`.
pub fn frame(app: &mut App) {
    macroquad::prelude::clear_background(macroquad::prelude::BLACK);
    let _ = app;
}
