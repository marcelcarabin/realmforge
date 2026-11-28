//! Behaviour of the computer player, driven through the public session API.

use realm_adventure::MapObject;
use realm_ai::{play_turn, AiStatus};
use realm_content::Content;
use realm_core::{Army, BuildingId, Controller, PlayerId, ResourceKind, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

fn game(controllers: [Controller; 2], seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = controllers
        .iter()
        .zip(&content.factions)
        .map(|(&controller, f)| PlayerSetup {
            name: f.name.clone(),
            faction: f.id.clone(),
            controller,
        })
        .collect();
    let setup = NewGame {
        players,
        size: MapSize::Small,
        seed,
        difficulty: Default::default(),
    };
    GameSession::new_game(content, &setup).expect("game starts")
}

fn army_strength(s: &GameSession, army: &Army) -> u64 {
    army.stacks()
        .filter_map(|st| {
            s.content
                .unit(&st.unit)
                .map(|u| u64::from(st.count) * (u.hit_points * (u.attack + u.defense)) as u64)
        })
        .sum()
}

/// Heroes plus owned garrisons.
fn total_strength(s: &GameSession) -> u64 {
    let heroes: u64 = s
        .world
        .heroes
        .iter()
        .map(|h| army_strength(s, &h.army))
        .sum();
    let towns: u64 = s
        .towns
        .iter()
        .filter(|t| t.owner.is_some())
        .map(|t| army_strength(s, &t.garrison))
        .sum();
    heroes + towns
}

fn owned_buildings(s: &GameSession) -> usize {
    s.towns
        .iter()
        .filter(|t| t.owner.is_some())
        .map(|t| t.built.len())
        .sum()
}

/// Plays whole turns until `days` have passed; returns whether a battle was logged.
fn run(s: &mut GameSession, days: u32) -> (bool, u64) {
    let mut battled = false;
    let mut peak = 0;
    let mut turns = 0;
    while s.world.date.day <= days {
        assert_eq!(play_turn(s), AiStatus::TurnEnded);
        assert!(s.battle.is_none());
        battled |= s.log.iter().any(|l| l.ends_with("enters battle!"));
        peak = peak.max(total_strength(s));
        turns += 1;
        assert!(turns <= days * 2, "the calendar stopped advancing");
    }
    (battled, peak)
}

#[test]
fn two_computers_play_sixty_days() {
    let mut s = game([Controller::Computer; 2], 11);
    let buildings = owned_buildings(&s);
    let strength = total_strength(&s);
    let (battled, peak) = run(&mut s, 60);
    assert!(
        owned_buildings(&s) >= buildings + 8,
        "{} -> {}",
        buildings,
        owned_buildings(&s)
    );
    assert!(peak > strength * 3, "armies grew {strength} -> {peak}");
    assert!(battled, "at least one battle");
}

#[test]
fn other_seeds_do_not_stall() {
    for seed in [1, 2, 3] {
        run(&mut game([Controller::Computer; 2], seed), 30);
    }
}

#[test]
fn same_seed_plays_the_same_game() {
    let mut a = game([Controller::Computer; 2], 5);
    let mut b = game([Controller::Computer; 2], 5);
    run(&mut a, 20);
    run(&mut b, 20);
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
}

#[test]
fn first_turn_builds_the_next_dwelling_and_keeps_a_gold_reserve() {
    let mut s = game([Controller::Computer; 2], 11);
    let faction = s.world.players[0].faction.clone();
    play_turn(&mut s);
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .unwrap();
    assert!(
        town.has_building(&BuildingId::new(format!("{faction}.dwelling_3"))),
        "{:?}",
        town.built
    );
    assert!(s.world.players[0].resources.gold >= 1000);
}

#[test]
fn first_turn_recruits_into_the_hero_beside_the_town() {
    let mut s = game([Controller::Computer; 2], 11);
    let hero = s.world.heroes[0].id;
    let before = army_strength(&s, &s.world.hero(hero).unwrap().army);
    play_turn(&mut s);
    let after = army_strength(&s, &s.world.hero(hero).unwrap().army);
    assert!(after > before, "{before} -> {after}");
}

/// Puts the second player's feeble hero next to the first player's hero on an emptied map.
fn face_off(controllers: [Controller; 2]) -> GameSession {
    let mut s = game(controllers, 11);
    s.world
        .objects
        .retain(|_, o| matches!(o, MapObject::Town(_)));
    let here = s.world.heroes[0].position;
    let beside: Tile = here
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
        .expect("open tile");
    let foe = &mut s.world.heroes[1];
    foe.position = beside;
    let unit = foe.army.stacks().next().unwrap().unit.clone();
    foe.army = Army::default();
    foe.army.add(&unit, 1);
    s
}

#[test]
fn attacking_a_human_hands_the_battle_to_the_app_and_resumes() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    assert_eq!(play_turn(&mut s), AiStatus::NeedsHumanBattle);
    assert_eq!(s.battle.as_ref().unwrap().human, [false, true]);
    assert_eq!(s.world.current_player, PlayerId(0));
    // Calling again while the battle is pending changes nothing.
    assert_eq!(play_turn(&mut s), AiStatus::NeedsHumanBattle);
    assert!(s.battle.is_some());

    while s.battle.as_ref().unwrap().battle.outcome().is_none() {
        s.battle_ai_step().unwrap();
    }
    s.finish_battle().unwrap();
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
    assert_eq!(s.world.current_player, PlayerId(1));
}

#[test]
fn battles_between_computers_resolve_within_the_turn() {
    let mut s = face_off([Controller::Computer; 2]);
    let foe = s.world.heroes[1].id;
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
    assert!(s.world.hero(foe).is_none(), "the weak hero was beaten");
}

#[test]
fn leaves_a_far_stronger_hero_alone() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    let unit = s.world.heroes[1].army.stacks().next().unwrap().unit.clone();
    s.world.heroes[1].army.add(&unit, 500);
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
}

#[test]
fn a_prize_under_a_stronger_hero_is_not_a_way_to_attack_it() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    let unit = s.world.heroes[1].army.stacks().next().unwrap().unit.clone();
    s.world.heroes[1].army.add(&unit, 500);
    let under = s.world.heroes[1].position;
    s.world.objects.insert(
        under,
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: Some(PlayerId(1)),
        },
    );
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
}

#[test]
fn ignores_a_prize_under_a_hero_that_cannot_be_fought() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    // The session cannot start a battle against a hero without creatures.
    s.world.heroes[1].army = Army::default();
    let under = s.world.heroes[1].position;
    s.world.objects.insert(
        under,
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: Some(PlayerId(1)),
        },
    );
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
    assert!(
        !s.log
            .iter()
            .any(|l| l.starts_with("Battle could not start")),
        "{:?}",
        s.log
    );
}

/// A friendly hero blocks its tile, so an idle one left on a town gate would keep the army
/// from ever collecting that town's garrison.
#[test]
fn a_second_hero_does_not_stay_on_the_town_gate() {
    let mut s = game([Controller::Computer; 2], 11);
    s.world
        .objects
        .retain(|_, o| matches!(o, MapObject::Town(_)));
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .unwrap()
        .clone();
    s.world.players[0].resources.gold = 3000;
    s.build(town.id, &BuildingId::new("common.tavern")).unwrap();
    s.world.players[0].resources.gold = 3000;
    let second = s.hire_hero(town.id).unwrap();
    s.world.hero_mut(second).unwrap().movement = 1500;
    play_turn(&mut s);
    assert_ne!(s.world.hero(second).unwrap().position, town.position);
}
