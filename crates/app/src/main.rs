//! Realmforge: macOS app entry point and main loop.

mod app;
mod art;
mod audio;
mod battle;
mod machine_art;
mod opaque;
mod settings;
mod style;
mod vfs;
#[cfg(target_arch = "wasm32")]
mod web_random;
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
    vfs::preload_art(std::path::Path::new("art"), art::MANIFEST_FILE).await;
    let mut app = App::new();
    apply_sound_settings(&mut app);
    // Self-check hooks, used by the build checks; normal launches ignore them.
    //   REALMFORGE_DEMO=adventure|town|battle|aim|brief|quick|chest|hero|levelup|route|walk|orders start a seeded game on that screen
    //   REALMFORGE_DEMO=week|newweek|summary|capital|treasure|realm|newgame  weekly event (newweek: a Swarm), turn summary, goals
    //   REALMFORGE_DEMO=sites|lair|post|join  map sites and guards
    //   REALMFORGE_DEMO=landmarks|inspect_landmarks|cave  mills, caves, the hermit, the font and
    //                                     a signpost around the first hero; their cards pinned;
    //                                     or the hero hiring at a cleared cave
    //   REALMFORGE_DEMO=herogear  the hero screen with worn and packed treasures
    //   REALMFORGE_DEMO=ledger|ledger_exact  the Whisper Ledger with one or two Rumor Halls
    //   REALMFORGE_DEMO=meet|upgrades|recruits|crowded  hero meetings and town upgrades
    //   REALMFORGE_DEMO=open  the whole map revealed
    //   REALMFORGE_DEMO=underground|underground-gate  a medium map revealed, the hero below
    //                                           ground, or on the surface planning a walk into a
    //                                           Deepway
    //   REALMFORGE_DEMO=inspect|inspect_map|inspect_build|inspect_battle  right-click cards pinned
    //   REALMFORGE_INSPECT_AT=x,y              hold the right button at window point x,y
    //   REALMFORGE_POINTER_AT=x,y              rest the pointer at window point x,y, no button held
    //   REALMFORGE_DEMO=townscene[-faction]  a town with nearly everything built, a building
    //                                        pointed at (the keep unless REALMFORGE_POINTER_AT)
    //   REALMFORGE_DEMO=mapspells|mapspells-pick  a hero with every map spell, its spellbook or town picker open
    //   REALMFORGE_DEMO=mapspells-cast  the same hero after casting far sight and a tailwind
    //   REALMFORGE_DEMO=machines|machines-auto  a battle with all three war machines and
    //                                           morale and luck; -auto lets the computer play
    //   REALMFORGE_DEMO=battlefx  the computer plays a battle with spells, shooters and war
    //                             machines, so its effects and blows play out on screen
    //   REALMFORGE_DEMO=forge  a town with a Forge Yard and a hero to equip
    //   REALMFORGE_DEMO=shipyard|sail-shore|sail  a shipyard in town; a hero beside its new boat;
    //                                           the hero at sea with a course set for an island
    //   REALMFORGE_DEMO=siege|siege1|siege2|breach  a siege of a level 3 (1, 2) town; breach plays on
    //                                               until the wall is broken
    //   REALMFORGE_DEMO=settings|settings-game|gamemenu  the settings over the title screen or
    //                                               the map, or the in-game menu
    //   REALMFORGE_DEMO=rivals  the rival's turn played back on the map
    //   REALMFORGE_DEMO=ambience|ambience-sun  the map on a Monday or a Sunday (the day's light, town smoke)
    //   REALMFORGE_DEMO=scenario-list  the New Game screen's scenarios
    //   REALMFORGE_DEMO=scenario[-id]  a scenario on its first day (the first one without an id)
    //   REALMFORGE_DEMO=scenario-intro[-id]  a scenario's story before play
    //   REALMFORGE_DEMO=scenario-open[-id]  the same with the whole map revealed
    //   REALMFORGE_DEMO=restart  the in-game menu asking whether to restart
    //   REALMFORGE_SHOT=/path/file.png         save one frame (after ~2 s) and quit
    //   REALMFORGE_SHOT_FRAME=n                take that frame instead of the 120th
    if let Ok(which) = std::env::var("REALMFORGE_DEMO") {
        if let Err(e) = demo::start(&mut app, &which) {
            eprintln!("demo setup failed: {e}");
        }
    }
    let pointer_at = std::env::var("REALMFORGE_POINTER_AT").ok();
    if let Some((x, y)) = pointer_at.as_deref().and_then(|v| v.split_once(',')) {
        if let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse()) {
            world::pretend_pointer_at(vec2(x, y));
        }
    } else if std::env::var("REALMFORGE_DEMO").is_ok_and(|d| d.starts_with("townscene")) {
        // Over the keep, in the middle of the town picture.
        world::pretend_pointer_at(vec2(screen_width() * 0.36, screen_height() * 0.42));
    }
    if let Some((x, y)) = std::env::var("REALMFORGE_INSPECT_AT").ok().as_deref().and_then(|v| v.split_once(',')) {
        if let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse()) {
            world::pretend_inspect_at(vec2(x, y));
        }
    }
    let shot = std::env::var("REALMFORGE_SHOT").ok();
    let shot_frame: u32 = std::env::var("REALMFORGE_SHOT_FRAME")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(120);
    let mut frames = 0u32;
    // Whether the window was last put in full screen; `None` before the first switch.
    // A browser only goes full screen at a click, so there the saved choice is not replayed.
    let mut fullscreen: Option<bool> = cfg!(target_arch = "wasm32").then_some(app.settings.fullscreen);
    while !app.quit {
        match app.screen {
            Screen::Battle => battle::frame(&mut app),
            _ => world::frame(&mut app),
        }
        sound(&mut app);
        app.audio.update(get_frame_time()).await;
        opaque::seal();
        frames += 1;
        // Not before the third frame: see `window_conf`. Never for a screenshot.
        if frames >= 3 && shot.is_none() && fullscreen != Some(app.settings.fullscreen) {
            // A window that was never full screen needs no switch out of it.
            if fullscreen.is_some() || app.settings.fullscreen {
                set_fullscreen(app.settings.fullscreen);
            }
            fullscreen = Some(app.settings.fullscreen);
        }
        keep_bars_hidden();
        if let Some(path) = &shot {
            if frames == shot_frame {
                get_screen_data().export_png(path);
                app.quit = true;
            }
        }
        next_frame().await;
    }
}

/// Elsewhere there is no menu bar to hide.
#[cfg(not(target_os = "macos"))]
fn keep_bars_hidden() {}

/// In macOS full screen, keeps the menu bar and Dock hidden. By default macOS slides the menu
/// bar and title bar in over the top of the game whenever the mouse nears the screen's top edge.
#[cfg(target_os = "macos")]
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

/// Gives the sound the volumes and mute of the settings.
fn apply_sound_settings(app: &mut App) {
    let s = &app.settings;
    app.audio.set_master_volume(s.master_volume);
    app.audio.set_music_volume(s.music_volume);
    app.audio.set_sfx_volume(s.effects_volume);
    if app.audio.is_muted() != s.muted {
        app.audio.set_muted(s.muted);
    }
}

/// Follows the screen with the music; M or the speaker button mutes.
fn sound(app: &mut App) {
    use audio::{Sfx, Track};
    let clicked = audio::take_mute_request();
    if clicked || is_key_pressed(KeyCode::M) {
        app.settings.muted = !app.settings.muted;
        let _ = app.settings.save(&app::save_dir());
        if !clicked {
            app.notice = Some(if app.settings.muted { "Sound off (M)" } else { "Sound on (M)" }.to_owned());
        }
    }
    // The settings screen changes them as the sliders move.
    apply_sound_settings(app);
    let computer_won = |player| {
        app.session
            .as_ref()
            .and_then(|s| s.world.player(player))
            .is_some_and(|p| p.controller == realm_core::Controller::Computer)
    };
    match app.screen {
        Screen::MainMenu | Screen::NewGame => app.audio.set_music(Track::Menu),
        Screen::Adventure => {
            let seat = app.session.as_ref().map(|s| s.world.current_player);
            app.audio.set_music(adventure_track(app, seat));
        }
        Screen::Handover(player) => app.audio.set_music(adventure_track(app, Some(player))),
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

/// The adventure music of the faction at `seat`, or of the first human player when that seat
/// is the computer's (or unknown). Meadow when there is no human player to follow.
fn adventure_track(app: &App, seat: Option<realm_core::PlayerId>) -> audio::Track {
    use realm_core::Controller;
    let Some(world) = app.session.as_ref().map(|s| &s.world) else {
        return audio::Track::Meadow;
    };
    let human = |p: &&realm_core::Player| p.controller == Controller::Human;
    seat.and_then(|id| world.player(id))
        .filter(human)
        .or_else(|| world.players.iter().find(human))
        .map_or(audio::Track::Meadow, |p| audio::Track::adventure_for(p.faction.as_str()))
}

mod demo {
    use crate::app::{App, Screen};
    use realm_adventure::MapObject;
    use realm_content::Content;
    use realm_core::{Controller, MachineKind, PlayerId, SkillKind, SpellId, Tile};
    use realm_game::{GameError, GameSession, MapSize, NewGame, PlayerSetup};

    /// For the `aim` demo: both sides play on until an attacking stack could strike an enemy
    /// in melee; it waits, and the others pass until its turn comes back at the round's end.
    fn close_in(battle: &mut realm_combat::Battle) {
        use realm_combat::{choose_action, Action, Side};
        let mut waiter = None;
        for _ in 0..60 {
            let Some(stack) = battle.active().and_then(|id| battle.stack(id)) else {
                return;
            };
            let ours = stack.side == Side::Attacker;
            if waiter == Some(stack.id) {
                return;
            }
            if waiter.is_none() && ours && battle.legal_actions().iter().any(|a| matches!(a, Action::Attack { .. })) {
                waiter = Some(stack.id);
                let _ = battle.apply(Action::Wait);
                continue;
            }
            let mut action = choose_action(battle);
            if ours || waiter.is_some() {
                action = Action::Defend;
            }
            let _ = battle.apply(action);
        }
    }

    /// Lays every kind of site around the first hero; `lair` and `post` stand it on one with
    /// its dialog open, `join` has a pack offering to join it.
    fn sites(s: &mut GameSession, which: &str) -> Result<(), GameError> {
        let me = PlayerId(0);
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
        let at = s.world.hero(hero).map(|h| h.position).ok_or(GameError::UnknownHero)?;
        let weak = s.content.units.iter().min_by_key(|u| (u.tier, u.id.clone())).map(|u| u.id.clone()).ok_or(GameError::UnknownHero)?;
        let relic = s.content.artifacts.iter().find(|a| a.rarity == 3).map(|a| a.id.clone()).ok_or(GameError::UnknownHero)?;
        let near: Vec<Tile> = (-3..=3)
            .flat_map(|dy| (-4..=4).map(move |dx| Tile::new(at.x + dx, at.y + dy)))
            .filter(|&t| t != at && s.world.map.passable(t) && s.world.hero_at(t).is_none() && s.town_at(t).is_none())
            .filter(|t| (t.x - at.x).abs() % 2 == 0 && (t.y - at.y).abs() % 2 == 1)
            .collect();
        for t in &near {
            if !matches!(s.world.objects.get(t), Some(MapObject::Town(_))) {
                s.world.objects.remove(t);
            }
        }
        let sites = [
            MapObject::Lair { unit: weak.clone(), available: 7, owner: None },
            MapObject::TradingPost,
            MapObject::Observatory { seen_by: Vec::new() },
            MapObject::Wellspring { drawn: Vec::new() },
            MapObject::Relic { artifact: relic },
            MapObject::Guard { unit: weak.clone(), count: 6 },
        ];
        for (t, site) in near.iter().zip(sites) {
            s.world.objects.insert(*t, site);
        }
        match which {
            "lair" | "post" => {
                let site = if which == "lair" { near[0] } else { near[1] };
                if let Some(h) = s.world.hero_mut(hero) {
                    h.position = site;
                }
                crate::world::open_site_soon();
            }
            "join" => {
                let guard = near[5];
                s.guard_offer = Some(realm_game::JoinOffer { hero, tile: guard, unit: weak, count: 6 });
            }
            _ => {}
        }
        Ok(())
    }

    /// Lays the landmarks around the first hero with the land about it explored. `cave`
    /// stands the hero on a cleared cave with its hiring dialog open.
    fn landmarks(s: &mut GameSession, which: &str) -> Result<(), GameError> {
        let me = PlayerId(0);
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
        let at = s.world.hero(hero).map(|h| h.position).ok_or(GameError::UnknownHero)?;
        let weak = s.content.units.iter().min_by_key(|u| (u.tier, u.id.clone())).map(|u| u.id.clone()).ok_or(GameError::UnknownHero)?;
        let middling = s.content.units.iter().find(|u| u.tier == 4).map(|u| u.id.clone()).ok_or(GameError::UnknownHero)?;
        s.world.objects.retain(|t, o| matches!(o, MapObject::Town(_)) || (t.x - at.x).abs() > 9 || (t.y - at.y).abs() > 6);
        // Dry land for all of them, whatever sea the seed put here.
        for t in (-4..=4).flat_map(|dy| (-6..=6).map(move |dx| Tile::new(at.x + dx, at.y + dy))) {
            if s.world.map.is_water(t) {
                s.world.map.set_terrain(t, realm_adventure::Terrain::Grass);
            }
        }
        let sites = [
            ((-5, -2), MapObject::Watermill { visited: Vec::new() }),
            ((-1, -3), MapObject::Windmill { seed: 4, visited: Vec::new() }),
            ((3, -2), MapObject::Cave { unit: middling, guards: 5, available: 0, owner: None }),
            ((5, 1), MapObject::Cave { unit: weak.clone(), guards: 0, available: 6, owner: Some(me) }),
            ((-4, 2), MapObject::Hermit { taught: Vec::new() }),
            ((0, 3), MapObject::CharmFont { drunk: Vec::new() }),
            ((3, 3), MapObject::Signpost { line: 1 }),
        ];
        let mut cleared = None;
        for ((dx, dy), site) in sites {
            let want = Tile::new(at.x + dx, at.y + dy);
            let spot = std::iter::once(want)
                .chain(want.neighbors())
                .find(|&t| {
                    s.world.map.passable(t) && s.world.hero_at(t).is_none() && !s.world.objects.contains_key(&t) && s.town_at(t).is_none()
                });
            if let Some(spot) = spot {
                if matches!(site, MapObject::Cave { guards: 0, .. }) {
                    cleared = Some(spot);
                }
                s.world.objects.insert(spot, site);
            }
        }
        s.world.reveal(me, at, 12);
        if which == "cave" {
            if let (Some(spot), Some(h)) = (cleared, s.world.hero_mut(hero)) {
                h.position = spot;
                crate::world::open_site_soon();
            }
        }
        Ok(())
    }

    /// The first hero knows a few battle spells and every map spell, with focus to spare, and
    /// a second town of ours lies elsewhere for the road home to lead to.
    fn map_spells(s: &mut GameSession, which: &str) -> Result<(), GameError> {
        let me = PlayerId(0);
        let spare = s.towns.iter().find(|t| t.owner.is_none()).or_else(|| s.towns.iter().find(|t| t.owner != Some(me))).map(|t| t.id);
        if let Some(t) = spare {
            s.towns[t.0 as usize].owner = Some(me);
        }
        let mut known: Vec<SpellId> = ["ember_spark", "bark_sheath", "swift_current", "thorn_snare"].map(SpellId::new).to_vec();
        known.extend(s.content.spells.iter().filter(|x| x.on_map()).map(|x| x.id.clone()));
        let hero = s.world.heroes.iter_mut().find(|h| h.owner == me).ok_or(GameError::UnknownHero)?;
        hero.spells = known;
        hero.attributes.lore = hero.attributes.lore.max(8);
        hero.focus = hero.max_focus();
        let id = hero.id;
        // A step out of town, so that the road home has somewhere to lead.
        let at = s.world.hero(id).map(|h| h.position).ok_or(GameError::UnknownHero)?;
        let out = (2..8)
            .flat_map(|d| [Tile::new(at.x + d, at.y + d), Tile::new(at.x - d, at.y + d), Tile::new(at.x + d, at.y - d), Tile::new(at.x - d, at.y - d)])
            .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none());
        if let (Some(out), Some(h)) = (out, s.world.hero_mut(id)) {
            h.position = out;
        }
        match which {
            "mapspells-pick" => crate::world::open_spellbook(Some(SpellId::new("lantern_road"))),
            "mapspells-cast" => {
                s.cast_adventure_spell(id, &SpellId::new("kestrel_eye"), None)?;
                s.cast_adventure_spell(id, &SpellId::new("tailwind_stride"), None)?;
                crate::world::open_spellbook(None);
            }
            _ => crate::world::open_spellbook(None),
        }
        Ok(())
    }

    /// Gives our town a shipyard. For `sail-shore` and `sail` it launches a boat and brings
    /// the first hero beside it; for `sail` the hero then boards and puts out to sea.
    fn sail(s: &mut GameSession, which: &str) -> Result<Screen, GameError> {
        let me = PlayerId(0);
        let (town, gate) = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| (t.id, t.position)).ok_or(GameError::UnknownTown)?;
        s.world.players[0].resources.gold += 5_000;
        s.world.players[0].resources.timber += 20;
        // The whole sea in view.
        s.world.reveal(me, gate, 16);
        s.build(town, &realm_core::BuildingId::new("common.shipyard"))?;
        if which == "shipyard" {
            return Ok(Screen::Town(town));
        }
        let boat = s.build_boat(town)?;
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
        let shore = boat
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
            .ok_or(GameError::NoPath)?;
        if let Some(h) = s.world.hero_mut(hero) {
            h.position = shore;
        }
        if which == "sail" {
            s.move_hero(hero, boat)?;
            while {
                s.end_turn()?;
                s.world.current_player != me
            } {}
            // A little way out, towards the island.
            let course = crate::world::island_course(s).ok_or(GameError::NoPath)?;
            let at = s.world.hero(hero).map(|h| h.position).ok_or(GameError::UnknownHero)?;
            let path = realm_adventure::path(&s.world, at, course, hero).ok_or(GameError::NoPath)?;
            let out = path.tiles.iter().take(2).take_while(|&&t| s.world.map.is_water(t)).last().copied();
            if let Some(out) = out {
                s.move_hero(hero, out)?;
            }
            // Straight to the map, past the morning's news.
            s.dismiss_summary(false);
        }
        Ok(Screen::Adventure)
    }

    /// Fortifies the rival's town to `level`, garrisons it and marches the first hero in.
    /// With `breach`, the computer plays both sides until the wall is broken.
    fn siege(s: &mut GameSession, level: u8, breach: bool) -> Result<(), GameError> {
        let me = PlayerId(0);
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
        let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(1))).map(|t| t.id).ok_or(GameError::UnknownTown)?;
        let (gate, faction) = s.town(town).map(|t| (t.position, t.faction.clone())).ok_or(GameError::UnknownTown)?;
        let mine = s.current_player().faction.clone();
        let theirs: Vec<_> = s.content.units_of(&faction).map(|u| u.id.clone()).collect();
        let ours: Vec<_> = s.content.units_of(&mine).map(|u| u.id.clone()).collect();
        let t = &mut s.towns[town.0 as usize];
        t.built.push(realm_core::BuildingId::new("common.fort"));
        for l in 1..=level {
            t.built.push(realm_core::BuildingId::new(format!("{faction}.fortification_{l}")));
        }
        t.garrison = realm_core::Army::default();
        for (unit, count) in theirs.iter().zip([24, 14, 8, 4]) {
            t.garrison.add(unit, count);
        }
        if let Some(h) = s.world.hero_mut(hero) {
            h.army = realm_core::Army::default();
            for (unit, count) in ours.iter().zip([30, 18, 12, 8, 4]) {
                h.army.add(unit, count);
            }
        }
        // Clear the way: no rival hero about, and a free tile beside the town.
        let rivals: Vec<_> = s.world.heroes.iter().filter(|h| h.owner != me).map(|h| h.id).collect();
        for r in rivals {
            s.world.remove_hero(r);
        }
        let beside = gate
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.passable(t) && s.town_at(t).is_none())
            .ok_or(GameError::NoPath)?;
        s.world.objects.remove(&beside);
        if let Some(h) = s.world.hero_mut(hero) {
            h.position = beside;
        }
        s.move_hero(hero, gate)?;
        if breach {
            let broken = |s: &GameSession| {
                s.battle.as_ref().is_none_or(|b| {
                    let attacker_to_act = b
                        .battle
                        .active()
                        .and_then(|id| b.battle.stack(id))
                        .is_some_and(|x| x.side == realm_combat::Side::Attacker);
                    // A breach in view: no creature standing in its rubble.
                    let open = b.battle.siege().is_some_and(|x| {
                        x.segments().iter().any(|g| !g.standing() && b.battle.stack_at(g.hex).is_none())
                    });
                    open && attacker_to_act
                })
            };
            for _ in 0..400 {
                if broken(s) {
                    break;
                }
                s.battle_ai_step()?;
            }
        }
        Ok(())
    }

    /// The whole map revealed, and the first hero a few steps from the Deepway nearest home:
    /// below ground, or else on the surface.
    fn go_below(s: &mut GameSession, below: bool) -> Result<(), GameError> {
        let me = PlayerId(0);
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| (h.id, h.position)).ok_or(GameError::UnknownHero)?;
        let (hero, home) = hero;
        let (up, down) = s
            .world
            .objects
            .iter()
            .filter_map(|(&at, o)| match o {
                MapObject::Deepway { to } if s.world.map.layer_of(at) == realm_adventure::SURFACE => Some((at, *to)),
                _ => None,
            })
            .min_by_key(|(at, _)| ((at.x - home.x).abs().max((at.y - home.y).abs()), *at))
            .ok_or(GameError::NoPath)?;
        let mouth = if below { down } else { up };
        let spot = (2..6)
            .flat_map(|d| [(d, 0), (-d, 0), (0, d), (0, -d), (d, d), (-d, d), (d, -d), (-d, -d)])
            .map(|(dx, dy)| Tile::new(mouth.x + dx, mouth.y + dy))
            .find(|&t| {
                s.world.map.passable(t)
                    && s.world.map.layer_of(t) == s.world.map.layer_of(mouth)
                    && !s.world.objects.contains_key(&t)
                    && s.world.hero_at(t).is_none()
            })
            .ok_or(GameError::NoPath)?;
        if let Some(h) = s.world.hero_mut(hero) {
            h.position = spot;
        }
        let (w, h) = (s.world.map.width as i32, s.world.map.floor_height() as i32);
        for layer in 0..s.world.map.layers() {
            let middle = s.world.map.on_layer(Tile::new(w / 2, h / 2), layer);
            s.world.reveal(me, middle, w.max(h));
        }
        Ok(())
    }

    /// Hands `hero` these treasures in order: each is worn if its slot is free, else packed.
    fn outfit(s: &mut GameSession, hero: realm_core::HeroId, ids: &[&str]) {
        let items: Vec<_> = ids.iter().filter_map(|id| s.content.item(&realm_core::ArtifactId::new(*id))).collect();
        if let Some(h) = s.world.hero_mut(hero) {
            for item in items {
                // A demo list never overflows the backpack.
                let _ = h.gear.receive(item);
            }
        }
    }

    /// Gives the hero every war machine, treasures for morale and luck, and shooters for the
    /// quiver wagon to keep supplied.
    fn equip_for_war(s: &mut GameSession, hero: realm_core::HeroId) {
        outfit(s, hero, &["ember_signet", "crown_of_cinders", "copper_tithe_box", "sevenleague_saddle"]);
        let faction = s.current_player().faction.clone();
        let shooter = s.content.units_of(&faction).find(|u| u.shots > 0).map(|u| u.id.clone());
        if let Some(h) = s.world.hero_mut(hero) {
            h.machines = MachineKind::ALL.to_vec();
            if let Some(unit) = shooter {
                h.army.add(&unit, 8);
            }
        }
    }

    /// The scenario demos; `rest` is what follows "scenario".
    fn scenario(app: &mut App, content: Content, rest: &str) -> Result<(), GameError> {
        let (mode, id) = match rest.strip_prefix('-') {
            Some(rest) => ["list", "intro", "open"]
                .into_iter()
                .find_map(|m| rest.strip_prefix(m).map(|id| (m, id.trim_start_matches('-'))))
                .unwrap_or(("play", rest)),
            None => ("play", ""),
        };
        if mode == "list" || mode == "intro" {
            app.screen = Screen::NewGame;
            crate::world::open_scenarios((mode == "intro").then_some(id));
            return Ok(());
        }
        let all = realm_content::load_scenarios(&content).map_err(|e| GameError::Setup(e.to_string()))?;
        let def = all.iter().find(|d| d.id == id).or_else(|| all.first()).ok_or_else(|| GameError::Setup("no scenarios".into()))?;
        let mut s = GameSession::new_scenario(content, def, Default::default())?;
        if mode == "open" {
            let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
            s.world.reveal(PlayerId(0), Tile::new(w / 2, h / 2), w.max(h));
        }
        app.screen = Screen::Adventure;
        app.session = Some(s);
        Ok(())
    }

    pub fn start(app: &mut App, which: &str) -> Result<(), GameError> {
        let content = Content::load_embedded().map_err(|e| GameError::Setup(e.to_string()))?;
        if let Some(rest) = which.strip_prefix("scenario") {
            return scenario(app, content, rest);
        }
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame { water: Default::default(), underground: None,
            players: vec![
                PlayerSetup { name: "You".into(), faction: f[0].clone(), controller: Controller::Human },
                PlayerSetup { name: "Rival".into(), faction: f[1].clone(), controller: Controller::Computer },
            ],
            size: if which.starts_with("underground") { MapSize::Medium } else { MapSize::Small },
            seed: 2026,
            difficulty: Default::default(),
            goal: match which {
                "capital" | "realm" => realm_game::Goal::HoldCapital,
                "treasure" => realm_game::Goal::TreasureHunt,
                _ => Default::default(),
            },
        };
        let mut s = GameSession::new_game(content, &setup)?;
        let me = PlayerId(0);
        app.screen = Screen::Adventure;
        match which {
            "town" | "inspect_build" => {
                if let Some(t) = s.towns.iter().find(|t| t.owner == Some(me)) {
                    app.screen = Screen::Town(t.id);
                }
            }
            "chest" => {
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner == me) {
                    h.chest = Some(1000);
                }
            }
            "battle" | "aim" | "brief" | "quick" | "inspect_battle" | "machines" | "machines-auto" | "battlefx" => {
                let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
                if which.starts_with("machines") || which == "battlefx" {
                    equip_for_war(&mut s, hero);
                }
                if which == "battlefx" {
                    // Spells of fire, water, thorns and growth, so every kind of effect shows.
                    if let Some(h) = s.world.hero_mut(hero) {
                        h.spells = ["ember_spark", "undertow", "thorn_snare", "tidal_salve", "cinder_surge"]
                            .into_iter()
                            .map(realm_core::SpellId::new)
                            .collect();
                    }
                }
                let pos = s.world.hero(hero).map(|h| h.position).ok_or(GameError::UnknownHero)?;
                let mut guards: Vec<Tile> = s.world.objects.iter().filter(|(_, o)| matches!(o, MapObject::Guard { .. })).map(|(t, _)| *t).collect();
                // Island guards are across the water.
                guards.retain(|&g| realm_adventure::path(&s.world, pos, g, hero).is_some());
                // Ties broken by place, so the same guard is chosen every run.
                guards.sort_by_key(|g| ((g.x - pos.x).abs().max((g.y - pos.y).abs()), g.x, g.y));
                for _ in 0..15 {
                    let _ = s.move_hero(hero, guards[0]);
                    if s.battle.is_some() {
                        app.screen = if which == "brief" { Screen::Adventure } else { Screen::Battle };
                        app.quick_battle = which == "quick";
                        if which == "machines-auto" || which == "battlefx" {
                            if let Some(pending) = s.battle.as_mut() {
                                pending.human = [false, false];
                            }
                        }
                        if which == "aim" {
                            if let Some(pending) = s.battle.as_mut() {
                                close_in(&mut pending.battle);
                            }
                        }
                        break;
                    }
                    while { s.end_turn()?; s.world.current_player != me } {}
                }
            }
            "route" => {
                // Little movement left today, so that the planned walk takes two days.
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner == me) {
                    h.movement = 400;
                }
            }
            "orders" => {
                // Three heroes, the second asleep; the first has just taken a step that can be
                // undone.
                let first = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
                let at = s.world.hero(first).map(|h| h.position).ok_or(GameError::UnknownHero)?;
                let faction = f[0].clone();
                let free = |s: &GameSession, t: Tile| s.world.map.step_cost(at, t).is_some() && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none();
                let spots: Vec<Tile> = at.neighbors().into_iter().filter(|&t| free(&s, t)).collect();
                for &t in spots.iter().skip(1).take(2) {
                    s.spawn_hero(me, &faction, t, false)?;
                }
                if let Some(second) = s.world.heroes.iter().filter(|h| h.owner == me).nth(1).map(|h| h.id) {
                    s.set_asleep(second, true)?;
                }
                if let Some(&step) = spots.first() {
                    s.move_hero(first, step)?;
                }
            }
            "herogear" => {
                // A whole set worn, another begun, and spares in the backpack; the hero
                // screen open.
                let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
                let worn = ["millpond_pendant", "heronbone_ring", "eelsilver_band", "watchfire_helm", "signal_hatchet", "riveted_brigandine", "waxed_gaiters", "saltglass_buckler"];
                let packed = ["crown_of_cinders", "tidecallers_conch", "drowned_reeves_sabre", "oakheart_pavise", "gamblers_knot", "moonwell_diadem"];
                outfit(&mut s, hero, &worn);
                outfit(&mut s, hero, &packed);
                if let Some(h) = s.world.hero_mut(hero) {
                    h.level = 5;
                    for k in [SkillKind::Swordcraft, SkillKind::Sorcery, SkillKind::Sorcery, SkillKind::Estates] {
                        h.learn(k);
                    }
                }
                crate::world::open_hero_screen(hero);
            }
            "hero" | "levelup" | "inspect" => {
                let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).ok_or(GameError::UnknownHero)?;
                let picks: Vec<_> = s.content.artifacts.iter().step_by(4).map(|a| a.id.clone()).collect();
                let picks: Vec<&str> = picks.iter().map(|a| a.as_str()).collect();
                outfit(&mut s, hero, &picks);
                if let Some(h) = s.world.hero_mut(hero) {
                    h.level = 5;
                    for k in [SkillKind::Swordcraft, SkillKind::Swordcraft, SkillKind::Siegecraft, SkillKind::Estates] {
                        h.learn(k);
                    }
                    if which == "levelup" {
                        h.skill_offers.push(vec![SkillKind::Siegecraft, SkillKind::Volley]);
                        h.level_gains.push(Some(realm_core::Attribute::Might));
                    }
                }
            }
            "mapspells" | "mapspells-pick" | "mapspells-cast" => map_spells(&mut s, which)?,
            "forge" => {
                let town = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| t.id).ok_or(GameError::UnknownTown)?;
                let at = s.town(town).map(|t| t.position).ok_or(GameError::UnknownTown)?;
                for b in ["common.fort", "common.forge_yard"] {
                    s.towns[town.0 as usize].built.push(realm_core::BuildingId::new(b));
                }
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner == me) {
                    h.position = at;
                    h.machines = vec![MachineKind::MendersTent];
                }
                s.world.players[0].resources.gold += 5_000;
                app.screen = Screen::Town(town);
                crate::world::open_forge(town);
            }
            "siege" | "siege1" | "siege2" | "breach" => {
                let level = match which {
                    "siege1" => 1,
                    "siege2" => 2,
                    _ => 3,
                };
                siege(&mut s, level, which == "breach")?;
                app.screen = Screen::Battle;
            }
            _ if which.starts_with("townscene") => {
                // Every building of the faction but a few, which show as outlines to build.
                let town = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| t.id).ok_or(GameError::UnknownTown)?;
                let faction = match which.strip_prefix("townscene-") {
                    Some(name) => realm_core::FactionId::new(name),
                    None => s.current_player().faction.clone(),
                };
                let skip = ["common.tavern", "common.spell_guild_4", "common.grand_exchequer"];
                let wanted: Vec<_> = s
                    .content
                    .buildings
                    .iter()
                    .filter(|b| b.faction.as_ref().is_none_or(|f| f == &faction))
                    .filter(|b| !skip.contains(&b.id.as_str()) && b.id.as_str() != format!("{faction}.dwelling_7"))
                    .map(|b| b.id.clone())
                    .collect();
                let t = &mut s.towns[town.0 as usize];
                let place = t.name.split(" (").next().unwrap_or_default().to_string();
                let mut title = faction.as_str().to_string();
                if let Some(first) = title.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                t.name = format!("{place} ({title})");
                t.faction = faction;
                t.built = wanted;
                t.available.clear();
                s.world.players[0].resources = realm_core::Resources {
                    gold: 50_000,
                    timber: 50,
                    stone: 50,
                    aether: 20,
                    glimmer: 20,
                    brimsalt: 20,
                };
                app.screen = Screen::Town(town);
            }
            // The map on a Monday morning, or on a Sunday evening (see world/ambience.rs).
            "ambience" | "ambience-sun" => {
                s.world.date.day = if which == "ambience" { 1 } else { 7 };
                let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
                s.world.reveal(me, Tile::new(w / 2, h / 2), w.max(h));
            }
            "newgame" => app.screen = Screen::NewGame,
            "settings" => {
                app.screen = Screen::MainMenu;
                crate::world::open_settings(false, false);
                return Ok(());
            }
            "settings-game" | "gamemenu" => crate::world::open_settings(which == "settings-game", which == "gamemenu"),
            "restart" => crate::world::open_restart(),
            "rivals" => {
                // The whole map in view, then the rival's turn: its marches are played back.
                let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
                s.world.reveal(me, Tile::new(w / 2, h / 2), w.max(h));
                s.walks.clear();
                s.end_turn()?;
                while s.world.current_player != me {
                    let _ = realm_ai::play_turn(&mut s);
                    if s.battle.is_some() {
                        s.auto_resolve()?;
                    }
                }
                s.dismiss_week_news();
                app.settings.watch_rivals = true;
                app.settings.animation_speed = crate::settings::AnimationSpeed::Normal;
            }
            "underground" | "underground-gate" => go_below(&mut s, which == "underground")?,
            "shipyard" | "sail-shore" | "sail" => app.screen = sail(&mut s, which)?,
            "open" => {
                // The whole map in view, to judge how it reads.
                let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
                s.world.reveal(me, Tile::new(w / 2, h / 2), w.max(h));
            }
            "week" | "newweek" => {
                // Play on into week two: its event is announced. `newweek` picks a seed whose
                // week two is a Swarm, so the announcement names a creature.
                if which == "newweek" {
                    if let Some(seed) = (0..10_000u64).find(|&x| matches!(s.rolled_event(x, 2), realm_game::WeekEvent::Swarm(_))) {
                        s.scenario.seed = seed;
                    }
                }
                while s.world.date.day < 8 || s.world.current_player != me {
                    if s.world.current_player == me {
                        s.end_turn()?;
                    } else {
                        let _ = realm_ai::play_turn(&mut s);
                    }
                    if s.battle.is_some() {
                        s.auto_resolve()?;
                    }
                }
                if which == "newweek" {
                    // The rival's marches are not the point of this shot.
                    s.walks.clear();
                }
            }
            "ledger" | "ledger_exact" => {
                // Rumor Halls in my towns, taking a rival's town if I hold fewer than needed.
                let halls = if which == "ledger" { 1 } else { 2 };
                let mut order: Vec<usize> = (0..s.towns.len()).collect();
                order.sort_by_key(|&i| s.towns[i].owner != Some(me));
                for &i in order.iter().take(halls) {
                    s.towns[i].owner = Some(me);
                    s.towns[i].built.push(realm_core::BuildingId::new("common.rumor_hall"));
                }
                s.world.players[0].resources.gold += 2_750;
            }
            "summary" => {
                // Build and recruit, then let the rival move: the next morning brings a summary.
                let town = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| t.id).ok_or(GameError::UnknownTown)?;
                s.build(town, &realm_core::BuildingId::new("common.tavern"))?;
                if let Some((unit, _)) = s.town(town).and_then(|t| t.available.first().cloned()) {
                    s.recruit(town, &unit, 3)?;
                }
                s.end_turn()?;
                // The rival takes a step towards our town, so that it is sighted.
                let at = s.town(town).map(|t| t.position).ok_or(GameError::UnknownTown)?;
                if let Some(h) = s.world.heroes.iter_mut().find(|h| h.owner != me) {
                    h.position = Tile::new(at.x + 4, at.y + 3);
                }
                s.end_turn()?;
            }
            "sites" | "lair" | "post" | "join" => sites(&mut s, which)?,
            "landmarks" | "inspect_landmarks" | "cave" => landmarks(&mut s, which)?,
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
                let picks: Vec<_> = s.content.artifacts.iter().step_by(3).map(|a| a.id.clone()).collect();
                let picks: Vec<&str> = picks.iter().map(|a| a.as_str()).collect();
                outfit(&mut s, second, &picks);
                outfit(&mut s, first.0, &["millpond_pendant", "heronbone_ring", "waxed_gaiters"]);
                let first_unit = s.content.units_of(&faction).next().map(|u| u.id.clone());
                let upgraded = first_unit.and_then(|u| s.content.upgrade_of(&u)).map(|u| u.id.clone());
                if let Some(h) = s.world.hero_mut(second) {
                    if let Some(up) = upgraded {
                        h.army.add(&up, 9);
                    }
                }
                crate::world::open_meeting(first.0, second);
            }
            "upgrades" | "recruits" | "crowded" => {
                let town = s.towns.iter().find(|t| t.owner == Some(me)).map(|t| t.id).ok_or(GameError::UnknownTown)?;
                let faction = s.current_player().faction.clone();
                let first_unit = s.content.units_of(&faction).next().map(|u| u.id.clone());
                let every_unit: Vec<_> = s.content.units_of(&faction).map(|u| u.id.clone()).collect();
                let t = &mut s.towns[town.0 as usize];
                for b in ["dwelling_3", "upgrade_1", "upgrade_2"] {
                    t.built.push(realm_core::BuildingId::new(format!("{faction}.{b}")));
                }
                if which == "crowded" {
                    // Every dwelling and upgrade: the busiest the recruiting list gets.
                    for b in (1..=7).flat_map(|n| [format!("dwelling_{n}"), format!("upgrade_{n}")]) {
                        let id = realm_core::BuildingId::new(format!("{faction}.{b}"));
                        if !t.built.contains(&id) {
                            t.built.push(id);
                        }
                    }
                    t.available = every_unit.into_iter().map(|u| (u, 5)).collect();
                }
                if let Some(unit) = first_unit {
                    t.garrison.add(&unit, 12);
                }
                s.world.players[0].resources.gold += 20_000;
                app.screen = Screen::Town(town);
                if which != "upgrades" {
                    crate::world::open_recruiting(town);
                }
            }
            _ => {}
        }
        app.session = Some(s);
        if which == "realm" {
            crate::world::demo_realm(app);
        }
        if which.starts_with("ledger") {
            crate::world::demo_ledger(app);
        }
        if which.starts_with("inspect") {
            crate::world::demo_inspect(app, which);
        }
        Ok(())
    }
}
