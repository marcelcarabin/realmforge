//! Hand-made scenarios and beginning a game again.

use realm_adventure::{path, MapObject};
use realm_content::{load_scenarios, Content, ScenarioDef};
use realm_core::{Controller, PlayerId, Tile};
use realm_game::{Aim, Difficulty, GameSession, Goal, MapSize, NewGame, Origin, PlayerSetup};

const ME: PlayerId = PlayerId(0);
const RIVAL: PlayerId = PlayerId(1);

fn content() -> Content {
    Content::load_embedded().expect("content")
}

fn defs() -> Vec<ScenarioDef> {
    load_scenarios(&content()).expect("scenarios")
}

fn start(id: &str) -> GameSession {
    let def = defs().into_iter().find(|d| d.id == id).expect("a shipped scenario");
    GameSession::new_scenario(content(), &def, Difficulty::Normal).expect("starts")
}

fn reload(s: &GameSession) -> GameSession {
    GameSession::load_json(content(), &s.save_json().expect("saves")).expect("loads")
}

#[test]
fn every_scenario_builds_undecided_and_lets_the_hero_reach_what_matters() {
    for def in defs() {
        for level in Difficulty::ALL {
            let s = GameSession::new_scenario(content(), &def, level).expect("starts");
            assert_eq!(s.goal(), Goal::Story, "{}", def.id);
            assert_eq!(s.winner(), None, "{} is not decided on day one", def.id);
            assert_eq!(s.world.heroes.len(), def.players.len());
            assert!(s.is_human_turn());
        }
        let s = GameSession::new_scenario(content(), &def, Difficulty::Normal).expect("starts");
        // Guards beaten, every town and every thing on the map can be walked to.
        let mut open = s.world.clone();
        open.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
        for hero in &s.world.heroes {
            let goals: Vec<Tile> = s.world.objects.keys().copied().collect();
            for to in goals.into_iter().filter(|&t| t != hero.position) {
                // Walk to it with nothing else in the way.
                let mut clear = open.clone();
                clear.objects.retain(|&t, _| t == to);
                clear.heroes.retain(|h| h.id == hero.id);
                assert!(path(&clear, hero.position, to, hero.id).is_some(), "{}: no way to {to:?}", def.id);
            }
        }
        // No hero begins inside a guard's zone.
        for hero in &s.world.heroes {
            let held = hero.position.neighbors().iter().any(|n| matches!(s.world.objects.get(n), Some(MapObject::Guard { .. })));
            assert!(!held, "{}: a hero begins held by a guard", def.id);
        }
    }
}

#[test]
fn taking_the_named_town_wins() {
    let mut s = start("saltreach_light");
    let Some(Aim::HoldTown(target)) = s.story().map(|st| st.aim.clone()) else { panic!("a town to take") };
    assert_eq!(s.town(target).expect("town").name, "Saltreach");
    assert!(s.goal_line(ME).contains("take Saltreach"), "{}", s.goal_line(ME));
    assert!(s.goal_line(ME).contains("Maren must live"), "{}", s.goal_line(ME));
    // March in on an undefended gate.
    let gate = s.town(target).expect("town").position;
    s.towns[target.0 as usize].garrison = Default::default();
    let rival_hero = s.world.heroes.iter().find(|h| h.owner == RIVAL).map(|h| h.id).expect("rival hero");
    s.world.remove_hero(rival_hero);
    let hero = s.world.heroes[0].id;
    let beside = Tile::new(gate.x - 1, gate.y);
    s.world.hero_mut(hero).expect("hero").position = beside;
    assert_eq!(s.winner(), None);
    s.move_hero(hero, gate).expect("walks in");
    assert_eq!(s.winner(), Some(ME));
    assert_eq!(s.victory_reason().as_deref(), Some("Saltreach is yours."));
}

#[test]
fn losing_the_starting_hero_loses() {
    let mut s = start("saltreach_light");
    let hero = s.world.heroes[0].id;
    s.world.remove_hero(hero);
    assert_eq!(s.winner(), Some(RIVAL));
    assert_eq!(s.victory_reason().as_deref(), Some("Maren has fallen."));
    assert_eq!(reload(&s).victory_reason().as_deref(), Some("Maren has fallen."));
}

#[test]
fn gathering_the_gold_in_time_wins_and_running_late_loses() {
    let mut s = start("hollowmere_ransom");
    let Some(Aim::Gold(ransom)) = s.story().map(|st| st.aim.clone()) else { panic!("gold to gather") };
    assert!(s.goal_line(ME).contains("42 days left"), "{}", s.goal_line(ME));
    s.world.player_mut(ME).expect("me").resources.gold = ransom - 1;
    assert_eq!(s.winner(), None);
    s.world.player_mut(ME).expect("me").resources.gold = ransom;
    assert_eq!(s.winner(), Some(ME));
    assert!(s.victory_reason().is_some_and(|r| r.contains("vaults")));

    // The last day of week six still counts; the dawn after does not.
    s.world.date.day = 42;
    assert_eq!(s.winner(), Some(ME));
    s.world.date.day = 43;
    assert_eq!(s.winner(), Some(RIVAL));
    assert_eq!(s.victory_reason().as_deref(), Some("Time has run out."));
    s.world.player_mut(ME).expect("me").resources.gold = 0;
    assert_eq!(s.winner(), Some(RIVAL));
}

#[test]
fn time_runs_out_through_ordinary_turns() {
    let mut s = start("hollowmere_ransom");
    while s.world.date.day < 43 {
        assert_eq!(s.winner(), None, "day {}", s.world.date.day);
        s.world.player_mut(ME).expect("me").resources.gold = 0;
        s.end_turn().expect("ends");
    }
    assert_eq!(s.winner(), Some(RIVAL));
}

/// Gives the hero of `owner` an army nothing withstands and marches it onto `tile`.
fn storm(s: &mut GameSession, owner: PlayerId, tile: Tile) {
    let hero = s.world.heroes.iter().find(|h| h.owner == owner).map(|h| h.id).expect("hero");
    let beside = Tile::new(tile.x, tile.y + 2);
    let h = s.world.hero_mut(hero).expect("hero");
    h.army = Default::default();
    h.army.add(&realm_core::UnitId::new("emberkin.magma_sovereign"), 500);
    h.position = beside;
    h.movement = 5000;
    s.world.reveal(owner, tile, 4);
    s.move_hero(hero, tile).expect("marches");
    assert!(s.battle.is_some(), "the guardian fights: it neither flees nor joins");
    assert!(s.auto_resolve().expect("fought").attacker_won);
}

#[test]
fn beating_the_guardian_wins() {
    let mut s = start("beneath_the_cairn");
    let Some(Aim::Guardian { at, name }) = s.story().map(|st| st.aim.clone()) else { panic!("a guardian") };
    assert_eq!(s.guardian_at(at), Some(name.as_str()));
    assert!(s.goal_line(ME).contains("defeat Old Mawroot"), "{}", s.goal_line(ME));
    assert!(s.goal_about().contains("Kestra falls or week 10"), "{}", s.goal_about());
    storm(&mut s, ME, at);
    assert_eq!(s.winner(), Some(ME));
    assert_eq!(s.victory_reason().as_deref(), Some("Old Mawroot has fallen."));
    assert_eq!(reload(&s).winner(), Some(ME));
}

#[test]
fn a_rival_beating_the_guardian_first_loses() {
    let mut s = start("beneath_the_cairn");
    let Some(Aim::Guardian { at, .. }) = s.story().map(|st| st.aim.clone()) else { panic!("a guardian") };
    s.end_turn().expect("ends");
    storm(&mut s, RIVAL, at);
    assert_eq!(s.winner(), Some(RIVAL));
    assert_eq!(s.victory_reason().as_deref(), Some("A rival reached Old Mawroot first."));
}

#[test]
fn conquest_still_wins_a_scenario() {
    let mut s = start("hollowmere_ransom");
    s.world.players[1].defeated = true;
    assert_eq!(s.winner(), Some(ME));
    s.world.date.day = 60;
    assert_eq!(s.winner(), Some(ME), "nobody left to lose to");
}

#[test]
fn a_scenario_and_its_progress_survive_a_save() {
    let mut s = start("beneath_the_cairn");
    s.end_turn().expect("ends");
    let loaded = reload(&s);
    assert_eq!(loaded.story(), s.story());
    assert_eq!(loaded.origin(), s.origin());
    assert_eq!(loaded.world, s.world);
}

fn random_setup(goal: Goal) -> NewGame {
    let factions: Vec<_> = content().factions.into_iter().map(|f| f.id).collect();
    let players = (0..3)
        .map(|i| PlayerSetup {
            name: format!("P{i}"),
            faction: factions[i % factions.len()].clone(),
            controller: if i == 0 { Controller::Human } else { Controller::Computer },
        })
        .collect();
    NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 99, difficulty: Difficulty::Hard, goal }
}

/// Restarting a game, even one saved and played on, gives the day one it began with.
fn restarts_alike(mut s: GameSession) {
    let first = s.save_json().expect("saves");
    let hero = s.world.heroes[0].id;
    let at = s.world.heroes[0].position;
    for to in at.neighbors() {
        if s.move_hero(hero, to).is_ok() {
            break;
        }
    }
    if s.battle.is_some() {
        s.auto_resolve().expect("fought");
    }
    for _ in 0..s.world.players.len() * 3 {
        s.end_turn().expect("ends");
    }
    let played = reload(&s);
    let origin = played.origin().expect("kept in the save").clone();
    let again = GameSession::from_origin(content(), &origin).expect("starts again");
    assert_eq!(again.save_json().expect("saves"), first);
}

#[test]
fn restarting_a_random_game_rebuilds_day_one() {
    for goal in Goal::ALL {
        let setup = random_setup(goal);
        let s = GameSession::new_game(content(), &setup).expect("starts");
        assert_eq!(s.origin(), Some(&Origin::Random(setup)));
        restarts_alike(s);
    }
}

#[test]
fn restarting_a_scenario_rebuilds_day_one() {
    for def in defs() {
        restarts_alike(GameSession::new_scenario(content(), &def, Difficulty::Easy).expect("starts"));
    }
}

#[test]
fn saves_from_before_scenarios_load_with_no_origin() {
    let s = GameSession::new_game(content(), &random_setup(Goal::Conquest)).expect("starts");
    let mut json: serde_json::Value = serde_json::from_str(&s.save_json().expect("saves")).expect("json");
    let scenario = json["scenario"].as_object_mut().expect("scenario");
    assert!(scenario.remove("origin").is_some());
    let goal = scenario["goal"].as_object_mut().expect("goal");
    assert!(goal.remove("story").is_some());
    let loaded = GameSession::load_json(content(), &json.to_string()).expect("loads");
    assert_eq!(loaded.origin(), None);
    assert_eq!(loaded.story(), None);
    assert_eq!(loaded.goal(), Goal::Conquest);
}
