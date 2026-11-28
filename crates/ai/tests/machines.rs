//! The computer player buying war machines.

use realm_ai::play_turn;
use realm_content::Content;
use realm_core::{BuildingId, Controller, HeroId, MachineKind, PlayerId};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

/// A computer game whose first player has a Forge Yard and its hero standing in town.
fn forge_game(gold: i64) -> (GameSession, HeroId) {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup { name: f.name.clone(), faction: f.id.clone(), controller: Controller::Computer })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 11, difficulty: Default::default(), goal: Default::default() };
    let mut s = GameSession::new_game(content, &setup).expect("game starts");
    let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).expect("town").id;
    let gate = s.town(town).expect("town").position;
    for b in ["common.fort", "common.forge_yard"] {
        s.towns[town.0 as usize].built.push(BuildingId::new(b));
    }
    let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).expect("hero").id;
    let h = s.world.hero_mut(hero).expect("hero");
    h.position = gate;
    // Spent for the day, so that it is still at home when the town is run.
    h.movement = 0;
    s.world.players[0].resources.gold = gold;
    (s, hero)
}

#[test]
fn a_rich_computer_equips_its_hero_at_a_forge_yard() {
    let (mut s, hero) = forge_game(40_000);
    play_turn(&mut s);
    let machines = &s.world.hero(hero).expect("hero").machines;
    assert!(machines.contains(&MachineKind::Thornbow), "{machines:?}");
}

#[test]
fn a_poor_computer_keeps_its_gold_for_troops() {
    let (mut s, hero) = forge_game(3_000);
    play_turn(&mut s);
    assert!(s.world.hero(hero).expect("hero").machines.is_empty());
}
