//! One full human turn through the public GameSession API, the way the UI drives it.

use realm_adventure::{AdventureEvent, MapObject};
use realm_content::Content;
use realm_core::{BuildingId, Controller, PlayerId, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

fn game() -> GameSession {
    let content = Content::load_embedded().expect("content");
    let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
    let setup = NewGame { water: Default::default(), underground: None,
        players: vec![
            PlayerSetup { name: "You".into(), faction: f[0].clone(), controller: Controller::Human },
            PlayerSetup { name: "Rival".into(), faction: f[1].clone(), controller: Controller::Computer },
        ],
        size: MapSize::Small,
        seed: 2026,
        difficulty: Default::default(),
        goal: Default::default(),
    };
    GameSession::new_game(content, &setup).expect("starts")
}

#[test]
fn move_enter_town_build_recruit_and_fight() {
    let mut s = game();
    let me = PlayerId(0);
    let hero = s.world.heroes.iter().find(|h| h.owner == me).unwrap().id;
    let town = s.towns.iter().find(|t| t.owner == Some(me)).unwrap().clone();

    // Walk into the home town.
    let events = s.move_hero(hero, town.position).expect("path home");
    assert!(
        events.iter().any(|e| matches!(e, AdventureEvent::EnterTown { .. })) || s.world.hero(hero).unwrap().position == town.position,
        "hero reached the town: {events:?}"
    );

    // Build and recruit straight into the visiting hero.
    s.build(town.id, &BuildingId::new("common.tavern")).expect("build tavern");
    let army_before: u32 = s.world.hero(hero).unwrap().army.stacks().map(|x| x.count).sum();
    let (unit, available) = s.town(town.id).unwrap().available[0].clone();
    s.recruit(town.id, &unit, available.min(5)).expect("recruit");
    s.take_garrison(hero).expect("collect garrison");
    let army_after: u32 = s.world.hero(hero).unwrap().army.stacks().map(|x| x.count).sum();
    assert!(army_after > army_before, "army grew {army_before} -> {army_after}");

    // March on the nearest guard over the following days and fight it on screen-like steps.
    let mut guards: Vec<Tile> = s.world.objects.iter().filter(|(_, o)| matches!(o, MapObject::Guard { .. })).map(|(t, _)| *t).collect();
    let pos = s.world.hero(hero).unwrap().position;
    // Island guards are across the water.
    guards.retain(|&g| realm_adventure::path(&s.world, pos, g, hero).is_some());
    guards.sort_by_key(|g| (g.x - pos.x).abs().max((g.y - pos.y).abs()));
    let target = guards[0];
    let mut fought = false;
    for _day in 0..15 {
        let _ = s.move_hero(hero, target);
        if s.battle.is_some() {
            // Human side steps through the battle via the same calls the battle screen uses.
            let mut guard = 0;
            while s.battle.as_ref().unwrap().battle.outcome().is_none() && guard < 10_000 {
                s.battle_ai_step().expect("step");
                guard += 1;
            }
            let report = s.finish_battle().expect("finish");
            assert!(report.experience > 0 || !report.attacker_won);
            fought = true;
            break;
        }
        // End the day: our turn, the rival computer's turn.
        s.end_turn().unwrap();
        while s.world.current_player != me {
            s.end_turn().unwrap();
        }
    }
    assert!(fought, "reached the guard and fought");
    assert!(s.save_json().is_ok(), "saveable after the battle");
}

#[test]
fn stacks_move_between_hero_and_garrison() {
    let mut s = game();
    let me = PlayerId(0);
    let hero = s.world.heroes.iter().find(|h| h.owner == me).unwrap().id;
    let town = s.towns.iter().find(|t| t.owner == Some(me)).unwrap().clone();
    s.move_hero(hero, town.position).expect("path home");
    assert_eq!(s.world.hero(hero).unwrap().position, town.position);

    let stacks = |s: &GameSession| s.world.hero(hero).unwrap().army.stacks().count();
    let start = stacks(&s);
    let slot = s.world.hero(hero).unwrap().army.slots.iter().position(Option::is_some).unwrap();
    s.move_stack(hero, slot, true).expect("leave a stack in the garrison");
    assert_eq!(stacks(&s), start - 1);
    let g_slot = s.town(town.id).unwrap().garrison.slots.iter().position(Option::is_some).unwrap();
    s.move_stack(hero, g_slot, false).expect("take it back");
    assert_eq!(stacks(&s), start);
    assert!(s.move_stack(hero, 5, false).is_err(), "empty garrison slot");

    // The last stack never leaves the hero.
    while stacks(&s) > 1 {
        let slot = s.world.hero(hero).unwrap().army.slots.iter().position(Option::is_some).unwrap();
        s.move_stack(hero, slot, true).unwrap();
    }
    let last = s.world.hero(hero).unwrap().army.slots.iter().position(Option::is_some).unwrap();
    assert!(s.move_stack(hero, last, true).is_err());
}
