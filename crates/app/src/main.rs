//! Realmforge: macOS app entry point and main loop.

mod app;
mod battle;
mod sprites;
mod world;

use app::{App, Screen};
use macroquad::prelude::*;
// The world module drives computer turns through realm_ai::play_turn.
use realm_ai as _;

fn window_conf() -> Conf {
    Conf {
        window_title: "Realmforge".to_owned(),
        window_width: 1440,
        window_height: 900,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    while !app.quit {
        match app.screen {
            Screen::Battle => battle::frame(&mut app),
            _ => world::frame(&mut app),
        }
        next_frame().await;
    }
}
