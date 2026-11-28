//! Realmforge: macOS app entry point and main loop.

mod app;
mod art;
mod audio;
mod battle;
mod style;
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
        // Not `fullscreen: true`: miniquad toggles it before the window is shown, and macOS
        // ignores that, leaving a titled window. main() enters fullscreen after a few frames.
        fullscreen: false,
        // No engine icon: macOS then shows the bundle's Realmforge.icns, also while running.
        icon: None,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    // Self-check hooks, used by the build checks; normal launches ignore them.
    //   REALMFORGE_DEMO=adventure|town|battle|brief|quick|chest|hero|levelup|meet|upgrades|recruits
    //                                          start a seeded game on that screen
    //   REALMFORGE_SHOT=/path/file.png         save one frame (after ~2 s) and quit
    if let Ok(which) = std::env::var("REALMFORGE_DEMO") {
        if let Err(e) = demo::start(&mut app, &which) {
            eprintln!("demo setup failed: {e}");
        }
    }
    let shot = std::env::var("REALMFORGE_SHOT").ok();
    let mut frames = 0u32;
    while !app.quit {
        match app.screen {
            Screen::Battle => battle::frame(&mut app),
            _ => world::frame(&mut app),
        }
        sound(&mut app);
        app.audio.update(get_frame_time()).await;
        frames += 1;
        if frames == 3 && shot.is_none() {
            set_fullscreen(true);
        }
        keep_bars_hidden();
        if let Some(path) = &shot {
            if frames == 120 {
                get_screen_data().export_png(path);
                app.quit = true;
            }
        }
        next_frame().await;
    }
}

/// In macOS full screen, keeps the menu bar and Dock hidden. By default macOS slides the menu
/// bar and title bar in over the top of the game whenever the mouse nears the screen's top edge.
fn keep_bars_hidden() {
    use macroquad::miniquad::native::apple::frameworks::*;
    const FULL_SCREEN_MASK: u64 = 1 << 14; // NSWindowStyleMaskFullScreen
    // NSApplicationPresentationFullScreen | HideDock | HideMenuBar
    const WANTED: u64 = (1 << 10) | (1 << 1) | (1 << 3);
    // SAFETY: plain AppKit messages to the live window and app, on the main thread.
    unsafe {
        let view = macroquad::miniquad::window::apple_view();
        if view.is_null() {
            return;
        }
        let window: ObjcId = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let mask: u64 = msg_send![window, styleMask];
        if mask & FULL_SCREEN_MASK == 0 {
            return;
        }
        let app: ObjcId = msg_send![class!(NSApplication), sharedApplication];
        let options: u64 = msg_send![app, presentationOptions];
        if options != WANTED {
            let () = msg_send![app, setPresentationOptions: WANTED];
        }
    }
}

/// Follows the screen with the music; M mutes.
fn sound(app: &mut App) {
    use audio::{Sfx, Track};
    if is_key_pressed(KeyCode::M) {
        let muted = app.audio.toggle_mute();
        app.notice = Some(if muted { "Sound off (M)" } else { "Sound on (M)" }.to_owned());
    }
    let computer_won = |player| {
        app.session
            .as_ref()
            .and_then(|s| s.world.player(player))
            .is_some_and(|p| p.controller == realm_core::Controller::Computer)
    };
    match app.screen {
        Screen::MainMenu | Screen::NewGame => app.audio.set_music(Track::Menu),
        Screen::Adventure | Screen::Handover(_) => app.audio.set_music(Track::Meadow),
        Screen::Town(_) => app.audio.set_music(Track::Adventure),
        Screen::Battle => app.audio.set_music(Track::Battle),
        Screen::Victory(player) if computer_won(player) => {
            // The music stops once, as the lost game's last screen appears.
            if app.audio.music() .is_some() {
                audio::cue(Sfx::Defeat);
                app.audio.stop_music();
            }
        }
        Screen::Victory(_) => app.audio.set_music(Track::Victory),
    }
}

mod demo {
    use crate::app::{App, Screen};
    use realm_adventure::MapObject;
    use realm_content::Content;
    use realm_core::{Controller, PlayerId, SkillKind, Tile};
    use realm_game::{GameError, GameSession, MapSize, NewGame, PlayerSetup};

    pub fn start(app: &mut App, which: &str) -> Result<(), GameError> {
        let content = Content::load_embedded().map_err(|e| GameError::Setup(e.to_string()))?;
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame {
            players: vec![
                PlayerSetup { name: "You".into(), faction: f[0].clone(), controller: Controller::Human },
                PlayerSetup { name: "Rival".into(), faction: f[1].clone(), controller: Controller::Computer },
            ],
            size: MapSize::Small,
            seed: 2026,
            difficulty: Default::default(),
        };
        let mut s = GameSession::new_game(content, &setup)?;
        let me = PlayerId(0);
        app.screen = Screen::Adventure;
        match which {
            "town" => {
                if let Some(t) = s.towns.iter().find(|t| t.owner == Some(me)) {
                    app.screen = Screen::Town(t.id);
                }
            }
            "chest" => {
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner == me) {
                    h.chest = Some(1000);
                }
            }
            "battle" | "brief" | "quick" => {
                let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
                let pos = s.world.hero(hero).map(|h| h.position).ok_or(GameError::UnknownHero)?;
                let mut guards: Vec<Tile> = s.world.objects.iter().filter(|(_, o)| matches!(o, MapObject::Guard { .. })).map(|(t, _)| *t).collect();
                guards.sort_by_key(|g| (g.x - pos.x).abs().max((g.y - pos.y).abs()));
                for _ in 0..15 {
                    let _ = s.move_hero(hero, guards[0]);
                    if s.battle.is_some() {
                        app.screen = if which == "brief" { Screen::Adventure } else { Screen::Battle };
                        app.quick_battle = which == "quick";
                        break;
                    }
                    while { s.end_turn()?; s.world.current_player != me } {}
                }
            }
            "hero" | "levelup" => {
                let picks: Vec<_> = s.content.artifacts.iter().step_by(4).map(|a| realm_core::Artifact { id: a.id.clone(), bonus: a.bonus }).collect();
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner == me) {
                    h.artifacts = picks;
                    h.level = 5;
                    for k in [SkillKind::Swordcraft, SkillKind::Swordcraft, SkillKind::Pathfinding, SkillKind::Estates] {
                        h.learn(k);
                    }
                    if which == "levelup" {
                        h.skill_offers.push(vec![SkillKind::Pathfinding, SkillKind::Mysticism]);
                    }
                }
            }
            "meet" => {
                // A second hero beside the first, both with troops and treasures to trade.
                let first = s.world.heroes.iter().find(|h| h.owner == me).map(|h| (h.id, h.position)).ok_or(GameError::UnknownHero)?;
                let spot = first
                    .1
                    .neighbors()
                    .into_iter()
                    .find(|t| s.world.map.passable(*t) && s.world.hero_at(*t).is_none() && !s.world.objects.contains_key(t))
                    .ok_or(GameError::NoPath)?;
                let faction = s.current_player().faction.clone();
                let second = s.spawn_hero(me, &faction, spot, false)?;
                let picks: Vec<_> = s.content.artifacts.iter().step_by(5).map(|a| realm_core::Artifact { id: a.id.clone(), bonus: a.bonus }).collect();
                let first_unit = s.content.units_of(&faction).next().map(|u| u.id.clone());
                let upgraded = first_unit.and_then(|u| s.content.upgrade_of(&u)).map(|u| u.id.clone());
                if let Some(h) = s.world.hero_mut(second) {
                    h.artifacts = picks;
                    if let Some(up) = upgraded {
                        h.army.add(&up, 9);
                    }
                }
                crate::world::open_meeting(first.0, second);
            }
            "upgrades" | "recruits" => {
                let town = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| t.id).ok_or(GameError::UnknownTown)?;
                let faction = s.current_player().faction.clone();
                let first_unit = s.content.units_of(&faction).next().map(|u| u.id.clone());
                let t = &mut s.towns[town.0 as usize];
                for b in ["dwelling_3", "upgrade_1", "upgrade_2"] {
                    t.built.push(realm_core::BuildingId::new(format!("{faction}.{b}")));
                }
                if let Some(unit) = first_unit {
                    t.garrison.add(&unit, 12);
                }
                s.world.players[0].resources.gold += 20_000;
                app.screen = Screen::Town(town);
                if which == "recruits" {
                    crate::world::open_recruiting(town);
                }
            }
            _ => {}
        }
        app.session = Some(s);
        Ok(())
    }
}
