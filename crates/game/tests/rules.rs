//! Regressions for rules found by the `sim` example, and the win/defeat and hot-seat flows.

use realm_adventure::MapObject;
use realm_content::Content;
use realm_core::{BuildingId, Controller, HeroId, PlayerId, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

fn game(controllers: &[Controller], seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = controllers
        .iter()
        .zip(content.factions.iter().cycle())
        .enumerate()
        .map(|(i, (&controller, f))| PlayerSetup {
            name: format!("Player {i}"),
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
    GameSession::new_game(content, &setup).expect("starts")
}

fn hero_of(s: &GameSession, player: u8) -> HeroId {
    s.world
        .heroes
        .iter()
        .find(|h| h.owner == PlayerId(player))
        .expect("hero")
        .id
}

/// Strips the map to its towns and returns an open tile next to `at`.
fn clear_beside(s: &mut GameSession, at: Tile) -> Tile {
    s.world
        .objects
        .retain(|_, o| matches!(o, MapObject::Town(_)));
    at.neighbors()
        .into_iter()
        .find(|&t| {
            s.world.map.passable(t)
                && !s.world.objects.contains_key(&t)
                && s.world.hero_at(t).is_none()
        })
        .expect("open tile")
}

#[test]
fn a_hired_hero_brings_an_escort() {
    // A hero without creatures cannot start a battle, so it would walk past every guard.
    let mut s = game(&[Controller::Human; 2], 7);
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .expect("town")
        .id;
    s.build(town, &BuildingId::new("common.tavern"))
        .expect("tavern");
    let hired = s.hire_hero(town).expect("hire");
    assert!(!s.world.hero(hired).expect("hero").army.is_empty());
}

#[test]
fn losing_the_last_town_and_hero_defeats_a_player_and_says_so() {
    let mut s = game(&[Controller::Human; 2], 7);
    let attacker = hero_of(&s, 0);
    let victim = hero_of(&s, 1);
    let rival_town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(1)))
        .expect("town")
        .clone();
    let beside = clear_beside(&mut s, rival_town.position);
    s.world.hero_mut(victim).expect("victim").army = Default::default();
    s.world.remove_hero(victim);
    s.world.hero_mut(attacker).expect("attacker").position = beside;
    assert_eq!(s.winner(), None, "a town alone keeps a player alive");
    s.move_hero(attacker, rival_town.position)
        .expect("marches in");
    assert_eq!(s.winner(), Some(PlayerId(0)));
    assert!(s.world.player(PlayerId(1)).expect("player").defeated);
    assert!(
        s.log.iter().any(|l| l == "Player 1 has been defeated."),
        "{:?}",
        s.log
    );
}

#[test]
fn a_hero_alone_keeps_a_player_alive_until_beaten() {
    let mut s = game(&[Controller::Human; 2], 7);
    let attacker = hero_of(&s, 0);
    let victim = hero_of(&s, 1);
    let here = s.world.hero(attacker).expect("attacker").position;
    let beside = clear_beside(&mut s, here);
    for t in &mut s.towns {
        if t.owner == Some(PlayerId(1)) {
            t.owner = None;
        }
    }
    s.end_turn().expect("turn passes");
    assert_eq!(s.winner(), None);
    assert_eq!(s.world.current_player, PlayerId(1));
    s.end_turn().expect("back");

    let foe = s.world.hero_mut(victim).expect("victim");
    foe.position = beside;
    let unit = foe.army.stacks().next().expect("stack").unit.clone();
    foe.army = Default::default();
    foe.army.add(&unit, 1);
    s.world
        .hero_mut(attacker)
        .expect("attacker")
        .army
        .add(&unit, 200);
    s.move_hero(attacker, beside).expect("attacks");
    assert_eq!(s.battle.as_ref().expect("battle").human, [true, true]);
    assert!(
        s.battle_wants_human(),
        "both sides of a hot-seat battle are human"
    );
    while s
        .battle
        .as_ref()
        .expect("battle")
        .battle
        .outcome()
        .is_none()
    {
        s.battle_ai_step().expect("step");
    }
    assert!(s.finish_battle().expect("finish").attacker_won);
    assert_eq!(s.winner(), Some(PlayerId(0)));
    assert!(s.log.iter().any(|l| l == "Player 1 has been defeated."));
}

#[test]
fn hot_seat_turns_rotate_skip_the_defeated_and_survive_saving() {
    let mut s = game(&[Controller::Human; 4], 3);
    for expected in [1, 2, 3, 0] {
        s.end_turn().expect("turn passes");
        assert_eq!(s.world.current_player, PlayerId(expected));
        assert!(s.is_human_turn());
    }
    assert_eq!(s.world.date.day, 2);

    // Each human commands only their own pieces.
    let mine = hero_of(&s, 0);
    s.end_turn().expect("turn passes");
    let at = s.world.hero(mine).expect("hero").position;
    assert!(s.move_hero(mine, at).is_err());
    let theirs = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .expect("town")
        .id;
    assert!(s.build(theirs, &BuildingId::new("common.tavern")).is_err());

    // The third player loses everything and is passed over from then on.
    let gone = hero_of(&s, 2);
    s.world.remove_hero(gone);
    for t in &mut s.towns {
        if t.owner == Some(PlayerId(2)) {
            t.owner = None;
        }
    }
    let json = s.save_json().expect("save");
    let mut s =
        GameSession::load_json(Content::load_embedded().expect("content"), &json).expect("load");
    s.end_turn().expect("turn passes");
    assert!(s.world.player(PlayerId(2)).expect("player").defeated);
    assert_eq!(s.world.current_player, PlayerId(3));
    for expected in [0, 1, 3, 0] {
        s.end_turn().expect("turn passes");
        assert_eq!(s.world.current_player, PlayerId(expected));
    }
    assert_eq!(s.winner(), None, "three players remain");
}
