//! Shared app state and the screen state machine. Owned by the boss; workers read it and may
//! ask for changes via BLOCKED.

use realm_core::{PlayerId, TownId};
use realm_game::GameSession;

use crate::art::Art;
use crate::audio::Audio;
use crate::sprites::Sprites;

/// Which screen is showing. Each frame `main` hands control to the module owning the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Title screen: New game, Load game, Quit. (world module)
    MainMenu,
    /// Choose players (human/computer), factions, map size. (world module)
    NewGame,
    /// The adventure map for the current human player. (world module)
    Adventure,
    /// Inside one of the current player's towns. (world module)
    Town(TownId),
    /// Hot-seat: a blank screen asking the next human to take the seat. (world module)
    Handover(PlayerId),
    /// `session.battle` is set and is fought on screen. (battle module)
    Battle,
    /// The game is over. (world module)
    Victory(PlayerId),
}

pub struct App {
    pub session: Option<GameSession>,
    pub screen: Screen,
    /// A one-line notice shown over the current screen until dismissed or replaced.
    pub notice: Option<String>,
    /// Set to leave the main loop.
    pub quit: bool,
    /// All art and fonts, loaded once at start-up.
    pub sprites: Sprites,
    /// Painted art, read from disk as it is first drawn; `sprites` covers what is missing.
    pub art: Art,
    /// Sound and music; updated once a frame by the main loop.
    pub audio: Audio,
}

impl App {
    /// Call after the window exists: loading the art creates GPU textures.
    pub fn new() -> Self {
        Self { session: None, screen: Screen::MainMenu, notice: None, quit: false, sprites: Sprites::load(), art: Art::load(), audio: Audio::load() }
    }

    /// Where to go after a battle finishes (the battle module calls this).
    pub fn after_battle(&mut self) {
        self.screen = match self.session.as_ref().and_then(|s| s.winner()) {
            Some(p) => Screen::Victory(p),
            None => Screen::Adventure,
        };
    }
}

/// Directory for save files: ~/Library/Application Support/Realmforge.
pub fn save_dir() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/Realmforge")
}
