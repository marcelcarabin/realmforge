//! Shared setup for unit tests.

use realm_content::Content;
use realm_core::Controller;
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

pub(crate) fn two_computers() -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup {
            name: f.name.clone(),
            faction: f.id.clone(),
            controller: Controller::Computer,
        })
        .collect();
    GameSession::new_game(
        content,
        &NewGame { water: Default::default(), underground: None,
            players,
            size: MapSize::Small,
            seed: 11,
            difficulty: Default::default(),
            goal: Default::default(),
        },
    )
    .expect("game starts")
}
