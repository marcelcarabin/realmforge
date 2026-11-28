//! Morale, luck and war machines through the public session API.

use realm_adventure::MapObject;
use realm_combat::Side;
use realm_content::Content;
use realm_core::{
    Army, Artifact, ArtifactId, BuildingId, Controller, HeroId, MachineKind, PlayerId, Resources, TownId,
};
use realm_game::{GameError, GameSession, MapSize, NewGame, PlayerSetup};

fn game(seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup { name: f.name.clone(), faction: f.id.clone(), controller: Controller::Human })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed, difficulty: Default::default(), goal: Default::default() };
    GameSession::new_game(content, &setup).expect("starts")
}

fn town_of(s: &GameSession, player: u8) -> TownId {
    s.towns.iter().find(|t| t.owner == Some(PlayerId(player))).expect("town").id
}

fn hero_of(s: &GameSession, player: u8) -> HeroId {
    s.world.heroes.iter().find(|h| h.owner == PlayerId(player)).expect("hero").id
}

/// Puts up `building` today, with whatever it needs, paying from a bottomless purse.
fn raise(s: &mut GameSession, town: TownId, building: &str) {
    let id = BuildingId::new(building);
    if s.town(town).expect("town").has_building(&id) {
        return;
    }
    for needed in s.content.building(&id).expect("building").requires.clone() {
        raise(s, town, needed.as_str());
    }
    let me = s.world.current_player;
    let held = s.world.player(me).expect("player").resources;
    s.world.player_mut(me).expect("player").resources =
        Resources { gold: 100_000, timber: 500, stone: 500, aether: 100, glimmer: 100, brimsalt: 100 };
    s.towns[town.0 as usize].built_today = false;
    s.build(town, &id).expect("builds");
    s.world.player_mut(me).expect("player").resources = held;
}

#[test]
fn a_forge_yard_sells_each_war_machine_once_to_a_hero_in_town() {
    let mut s = game(7);
    let town = town_of(&s, 0);
    let hero = hero_of(&s, 0);
    let gate = s.town(town).expect("town").position;
    s.move_hero(hero, gate).expect("walks in");
    assert!(matches!(s.buy_machine(hero, MachineKind::Thornbow), Err(GameError::Machine(_))));
    assert!(s.machines_for_sale(town, hero).is_empty());
    raise(&mut s, town, "common.forge_yard");
    assert!(s.has_forge_yard(town));
    assert_eq!(s.machines_for_sale(town, hero), MachineKind::ALL.to_vec());
    s.world.player_mut(PlayerId(0)).expect("player").resources.gold = 2000;
    s.buy_machine(hero, MachineKind::Thornbow).expect("buys");
    assert_eq!(s.world.player(PlayerId(0)).expect("player").resources.gold, 500);
    assert_eq!(s.world.hero(hero).expect("hero").machines, [MachineKind::Thornbow]);
    assert!(matches!(s.buy_machine(hero, MachineKind::Thornbow), Err(GameError::Machine(_))));
    assert!(matches!(s.buy_machine(hero, MachineKind::MendersTent), Err(GameError::Machine(_))));
    // A saved game keeps the machines.
    let loaded = GameSession::load_json(Content::load_embedded().expect("content"), &s.save_json().expect("save"))
        .expect("load");
    assert_eq!(loaded.world.hero(hero).expect("hero").machines, [MachineKind::Thornbow]);
}

#[test]
fn heroes_bring_machines_morale_and_luck_to_battle_and_wild_creatures_ignore_them() {
    let mut s = game(7);
    let hero = hero_of(&s, 0);
    let pick = |s: &GameSession, id: &str| {
        let a = s.content.artifact(&ArtifactId::new(id)).expect("artifact");
        Artifact { id: a.id.clone(), bonus: a.bonus }
    };
    let artifacts = vec![pick(&s, "ember_signet"), pick(&s, "sevenleague_saddle")];
    let at = s.world.hero(hero).expect("hero").position;
    let unit = s.world.hero(hero).expect("hero").army.stacks().next().expect("army").unit.clone();
    {
        let h = s.world.hero_mut(hero).expect("hero");
        h.artifacts = artifacts;
        h.machines = vec![MachineKind::Thornbow, MachineKind::QuiverWagon];
        h.army = Army::default();
        h.army.add(&unit, 30);
    }
    // One faction (+1) and the signet (+1); the saddle gives luck.
    assert_eq!(s.hero_spirit(s.world.hero(hero).expect("hero")), (2, 1));
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let beside = at
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.town_at(t).is_none())
        .expect("open tile");
    // A strong foreign guard, so that it fights rather than offering to join.
    let wild = s.content.factions[2].id.clone();
    let foe = s.content.units_of(&wild).find(|u| u.tier == 3).expect("unit").id.clone();
    s.world.objects.insert(beside, MapObject::Guard { unit: foe, count: 4 });
    s.move_hero(hero, beside).expect("attacks");
    let battle = &s.battle.as_ref().expect("battle").battle;
    for stack in battle.stacks() {
        match (stack.side, stack.machine) {
            (_, Some(_)) => assert_eq!((stack.morale, stack.luck), (0, 0)),
            (Side::Attacker, None) => assert_eq!((stack.morale, stack.luck), (2, 1)),
            (Side::Defender, None) => assert_eq!((stack.morale, stack.luck), (0, 0)),
        }
    }
    assert!(battle.has_machine(Side::Attacker, MachineKind::Thornbow));
    assert!(battle.has_machine(Side::Attacker, MachineKind::QuiverWagon));
    assert!(!battle.has_machine(Side::Defender, MachineKind::Thornbow));
    let forecast = s.forecast().expect("forecast");
    let report = s.auto_resolve().expect("resolves");
    assert_eq!(forecast.attacker_won, report.attacker_won);
    assert!(report.attacker_won);
    // Whatever survived stays with the hero; nothing new appears.
    let kept = &s.world.hero(hero).expect("hero").machines;
    assert!(kept.iter().all(|k| [MachineKind::Thornbow, MachineKind::QuiverWagon].contains(k)));
}

#[test]
fn mixing_three_factions_lowers_morale() {
    let s = game(7);
    let hero = s.world.hero(hero_of(&s, 0)).expect("hero").clone();
    let mut army = Army::default();
    for faction in &s.content.factions {
        let unit = s.content.units_of(&faction.id).next().expect("unit").id.clone();
        army.add(&unit, 5);
    }
    assert_eq!(s.army_spirit(&army, None), (-1, 0));
    let mut two = Army::default();
    for faction in s.content.factions.iter().take(2) {
        let unit = s.content.units_of(&faction.id).next().expect("unit").id.clone();
        two.add(&unit, 5);
    }
    assert_eq!(s.army_spirit(&two, None), (0, 0));
    assert_eq!(s.army_spirit(&hero.army, None).0, 1);
}
