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
    let setup = NewGame { water: Default::default(), underground: None,
        players,
        size: MapSize::Small,
        seed,
        difficulty: Default::default(),
        goal: Default::default(),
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

fn heroes_of(s: &GameSession, player: PlayerId) -> usize {
    s.world.heroes.iter().filter(|h| h.owner == player).count()
}

/// A rival that lost every hero must not sit in its town for the rest of the game.
#[test]
fn hires_a_hero_after_losing_them_all() {
    let mut s = game([Controller::Computer; 2], 11);
    s.world.heroes.retain(|h| h.owner != PlayerId(0));
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .unwrap()
        .id;
    let tavern = BuildingId::new("common.tavern");
    assert!(!s.town(town).unwrap().has_building(&tavern));
    let faction = s.town(town).unwrap().faction.clone();
    let unit = s.content.units_of(&faction).next().unwrap().id.clone();
    s.towns[town.0 as usize].garrison.add(&unit, 30);
    s.world.players[0].resources.gold = 3000;
    s.world.players[0].resources.timber = 20;
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
    assert!(
        s.town(town).unwrap().has_building(&tavern),
        "builds the tavern first"
    );
    assert_eq!(heroes_of(&s, PlayerId(0)), 1);
    let hero = s
        .world
        .heroes
        .iter()
        .find(|h| h.owner == PlayerId(0))
        .unwrap();
    let carried: u32 = hero
        .army
        .stacks()
        .filter(|st| st.unit == unit)
        .map(|st| st.count)
        .sum();
    assert!(
        carried >= 30,
        "the new hero takes the garrison: {:?}",
        hero.army
    );
}

#[test]
fn attacks_a_clearly_weaker_hero_beside_it() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    // A third as strong as the computer's starting army: worth a fight, not a walkover.
    let own = army_strength(&s, &s.world.heroes[0].army);
    let unit = s.world.heroes[1].army.stacks().next().unwrap().unit.clone();
    let mut one = Army::default();
    one.add(&unit, 1);
    let each = army_strength(&s, &one);
    s.world.heroes[1].army.add(&unit, (own / 3 / each) as u32);
    assert!(army_strength(&s, &s.world.heroes[1].army) * 4 > own);
    assert_eq!(play_turn(&mut s), AiStatus::NeedsHumanBattle);
    assert_eq!(s.battle.as_ref().unwrap().attacker, s.world.heroes[0].id);
}

/// A hero that cannot win against a rival next to it walks off rather than wait to be caught.
#[test]
fn steps_out_of_reach_of_a_stronger_hero() {
    let mut s = face_off([Controller::Computer, Controller::Human]);
    let unit = s.world.heroes[1].army.stacks().next().unwrap().unit.clone();
    s.world.heroes[1].army.add(&unit, 500);
    let (hero, foe) = (s.world.heroes[0].id, s.world.heroes[1].id);
    let before = s.world.hero(hero).unwrap().position;
    assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
    let after = s.world.hero(hero).unwrap().position;
    assert_ne!(after, before);
    let mut world = s.world.clone();
    let f = world.hero_mut(foe).unwrap();
    f.movement = realm_adventure::daily_movement(f);
    let reach = realm_adventure::reachable_today(&world, foe);
    // Its own town, garrison and fort included, is the other way out.
    let home = s
        .town_at(after)
        .is_some_and(|t| t.owner == Some(PlayerId(0)));
    assert!(
        home || !reach.contains_key(&after),
        "still in reach at {after:?}"
    );
}

fn mines_of(s: &GameSession, player: PlayerId) -> usize {
    s.world
        .objects
        .values()
        .filter(|o| matches!(o, MapObject::Mine { owner: Some(p), .. } if *p == player))
        .count()
}

/// Over a month of play each computer keeps a hero in the field nearly every day and takes
/// mines.
#[test]
fn keeps_heroes_in_the_field_and_takes_mines_over_a_month() {
    let mut s = game([Controller::Computer; 2], 11);
    let mut days_with_heroes = [0u32; 2];
    let mut days = [0u32; 2];
    let mut most_mines = [0usize; 2];
    while s.world.date.day <= 28 && s.winner().is_none() {
        let player = s.world.current_player;
        assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
        let i = player.0 as usize;
        if s.world.player(player).is_some_and(|p| !p.defeated) {
            days[i] += 1;
            days_with_heroes[i] += u32::from(heroes_of(&s, player) > 0);
            most_mines[i] = most_mines[i].max(mines_of(&s, player));
        }
    }
    for i in 0..2 {
        assert!(
            days_with_heroes[i] * 10 >= days[i] * 9,
            "player {i} had heroes on {} of {} days",
            days_with_heroes[i],
            days[i]
        );
        assert!(
            most_mines[i] >= 2,
            "player {i} held at most {} mines",
            most_mines[i]
        );
    }
}
