//! Spell guilds, forts and markets through the public session API.

use realm_adventure::MapObject;
use realm_combat::Side;
use realm_content::Content;
use realm_core::{
    Army, BuildingId, Controller, HeroId, PlayerId, ResourceKind, Resources, SpellId, Tile, TownId,
};
use realm_game::{GameError, GameSession, MapSize, NewGame, PlayerSetup, TradeError};
use std::collections::HashSet;

fn game(seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup {
            name: f.name.clone(),
            faction: f.id.clone(),
            controller: Controller::Human,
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

fn town_of(s: &GameSession, player: u8) -> TownId {
    s.towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(player)))
        .expect("town")
        .id
}

fn hero_of(s: &GameSession, player: u8) -> HeroId {
    s.world
        .heroes
        .iter()
        .find(|h| h.owner == PlayerId(player))
        .expect("hero")
        .id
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
    s.world.player_mut(me).expect("player").resources = Resources {
        gold: 100_000,
        timber: 500,
        stone: 500,
        aether: 100,
        glimmer: 100,
        brimsalt: 100,
    };
    s.towns[town.0 as usize].built_today = false;
    s.build(town, &id).expect("builds");
    s.world.player_mut(me).expect("player").resources = held;
}

fn known(s: &GameSession, hero: HeroId) -> HashSet<SpellId> {
    s.world.hero(hero).expect("hero").spells.iter().cloned().collect()
}

fn levels(s: &GameSession, spells: &[SpellId]) -> Vec<u8> {
    spells
        .iter()
        .map(|id| s.content.spell(id).expect("spell").level)
        .collect()
}

#[test]
fn a_guild_offers_spells_of_each_level_it_reaches() {
    let mut s = game(7);
    let town = town_of(&s, 0);
    assert_eq!(s.guild_level(town), 0);
    assert!(s.town_spells(town).is_empty());
    for (level, count) in [(1, 2), (2, 2), (3, 2), (4, 1)] {
        let preview = s.guild_spells(town, level);
        assert_eq!(levels(&s, &preview), vec![level; count], "level {level}");
        assert_eq!(preview.iter().collect::<HashSet<_>>().len(), count);
    }
    raise(&mut s, town, "common.spell_guild_2");
    assert_eq!(s.guild_level(town), 2);
    let mut expected = s.guild_spells(town, 1);
    expected.extend(s.guild_spells(town, 2));
    assert_eq!(s.town_spells(town), expected);
}

#[test]
fn guild_spells_are_fixed_for_a_game_and_vary_between_towns_and_maps() {
    let all = |s: &GameSession, town| -> Vec<SpellId> {
        (1..=4).flat_map(|l| s.guild_spells(town, l)).collect()
    };
    let s = game(7);
    assert_eq!(all(&s, TownId(0)), all(&game(7), TownId(0)));
    let loaded = GameSession::load_json(
        Content::load_embedded().expect("content"),
        &s.save_json().expect("save"),
    )
    .expect("load");
    assert_eq!(all(&s, TownId(0)), all(&loaded, TownId(0)));
    let distinct: HashSet<Vec<SpellId>> = (0..12)
        .flat_map(|seed| {
            let s = game(seed);
            [all(&s, TownId(0)), all(&s, TownId(1))]
        })
        .collect();
    assert!(distinct.len() > 6, "only {} spell sets", distinct.len());
}

#[test]
fn a_hero_learns_by_entering_by_standing_there_and_by_being_hired_there() {
    let mut s = game(7);
    let town = town_of(&s, 0);
    let hero = hero_of(&s, 0);
    let before = known(&s, hero);

    // Entering a town that has a guild.
    raise(&mut s, town, "common.spell_guild_1");
    assert_eq!(known(&s, hero), before, "not in town yet");
    let gate = s.town(town).expect("town").position;
    s.move_hero(hero, gate).expect("walks in");
    let first: HashSet<_> = s.town_spells(town).into_iter().collect();
    assert!(first.is_subset(&known(&s, hero)));
    assert!(s.log.iter().any(|l| l.contains(" learns ")), "{:?}", s.log);

    // The guild grows while the hero stands there.
    raise(&mut s, town, "common.spell_guild_2");
    let second: HashSet<_> = s.town_spells(town).into_iter().collect();
    assert!(second.is_subset(&known(&s, hero)));
    let learnt = s.world.hero(hero).expect("hero").spells.len();
    assert_eq!(learnt, known(&s, hero).len(), "nothing learnt twice");

    // A hero hired here knows the guild's spells from the start.
    s.world.hero_mut(hero).expect("hero").position = Tile::new(gate.x, gate.y + 1);
    s.world.players[0].resources.gold = 10_000;
    let hired = s.hire_hero(town).expect("hires");
    assert!(second.is_subset(&known(&s, hired)));
}

#[test]
fn taking_an_undefended_town_teaches_its_spells_but_a_rivals_guild_teaches_nothing() {
    let mut s = game(7);
    let rival = town_of(&s, 1);
    s.end_turn().expect("their turn");
    raise(&mut s, rival, "common.spell_guild_1");
    s.end_turn().expect("my turn");
    let hero = hero_of(&s, 0);
    let gate = s.town(rival).expect("town").position;
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let other = hero_of(&s, 1);
    s.world.remove_hero(other);
    let beside = gate
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
        .expect("open tile");
    s.world.hero_mut(hero).expect("hero").position = beside;
    s.move_hero(hero, gate).expect("marches in");
    assert_eq!(s.town(rival).expect("town").owner, Some(PlayerId(0)));
    let taught: HashSet<_> = s.town_spells(rival).into_iter().collect();
    assert!(taught.is_subset(&known(&s, hero)));
}

#[test]
fn learnt_spells_can_be_cast_in_battle() {
    let mut s = game(7);
    let town = town_of(&s, 0);
    let hero = hero_of(&s, 0);
    raise(&mut s, town, "common.spell_guild_1");
    let gate = s.town(town).expect("town").position;
    s.move_hero(hero, gate).expect("walks in");
    let taught = s.town_spells(town);
    let foe = hero_of(&s, 1);
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let beside = gate
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
        .expect("open tile");
    s.world.hero_mut(foe).expect("foe").position = beside;
    s.move_hero(hero, beside).expect("attacks");
    let battle = &s.battle.as_ref().expect("battle").battle;
    let in_battle: HashSet<_> = battle
        .spells(Side::Attacker)
        .iter()
        .map(|d| d.id.clone())
        .collect();
    assert!(taught.iter().all(|t| in_battle.contains(t)));
}

/// Marches player 0's hero against player 1's town (or the hero standing in it) and returns
/// the defense bonus each side gets.
fn assault(s: &mut GameSession, defender_in_town: bool) -> [i32; 2] {
    let rival = town_of(s, 1);
    let gate = s.town(rival).expect("town").position;
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let hero = hero_of(s, 0);
    let foe = hero_of(s, 1);
    if defender_in_town {
        s.world.hero_mut(foe).expect("foe").position = gate;
    } else {
        s.world.remove_hero(foe);
        let unit = s.content.units[0].id.clone();
        s.towns[rival.0 as usize].garrison = Army::default();
        s.towns[rival.0 as usize].garrison.add(&unit, 5);
    }
    let beside = gate
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
        .expect("open tile");
    s.world.hero_mut(hero).expect("hero").position = beside;
    s.move_hero(hero, gate).expect("attacks");
    let battle = &s.battle.as_ref().expect("battle").battle;
    // A siege's stone walls take the place of the fort's plain one.
    assert_eq!(
        battle.walls().is_empty(),
        battle.fort_bonus(Side::Defender) == 0 || battle.siege().is_some()
    );
    [
        battle.fort_bonus(Side::Attacker),
        battle.fort_bonus(Side::Defender),
    ]
}

#[test]
fn a_fort_shields_the_garrison_and_a_visiting_hero() {
    for defender_in_town in [false, true] {
        let mut open = game(7);
        assert_eq!(assault(&mut open, defender_in_town), [0, 0]);

        let mut s = game(7);
        let rival = town_of(&s, 1);
        assert_eq!(s.fort_bonus(rival), 0);
        s.end_turn().expect("their turn");
        raise(&mut s, rival, "common.fort");
        s.end_turn().expect("my turn");
        let bonus = s.fort_bonus(rival);
        assert!(bonus > 0);
        assert_eq!(assault(&mut s, defender_in_town), [0, bonus]);
    }
}

#[test]
fn fortifications_turn_an_assault_into_a_siege_of_their_level() {
    for defender_in_town in [false, true] {
        let mut s = game(7);
        assault(&mut s, defender_in_town);
        assert!(s.battle.as_ref().expect("battle").battle.siege().is_none());
        for level in 1..=3u8 {
            let mut s = game(7);
            let rival = town_of(&s, 1);
            let faction = s.town(rival).expect("town").faction.clone();
            s.end_turn().expect("their turn");
            raise(&mut s, rival, &format!("{faction}.fortification_{level}"));
            s.end_turn().expect("my turn");
            assert_eq!(s.fortification_level(rival), level);
            let bonus = assault(&mut s, defender_in_town);
            assert!(bonus[1] > 0, "the fort comes first");
            let battle = &s.battle.as_ref().expect("battle").battle;
            assert_eq!(battle.siege().map(|x| x.level()), Some(level));
            // The computer can play the siege out and foresee it.
            assert!(s.forecast().is_some());
            s.auto_resolve().expect("resolves");
            assert!(s.battle.is_none());
        }
    }
}

#[test]
fn a_hero_met_in_the_open_gets_no_fort() {
    let mut s = game(7);
    s.end_turn().expect("their turn");
    let rival = town_of(&s, 1);
    raise(&mut s, rival, "common.fort");
    s.end_turn().expect("my turn");
    let (hero, foe) = (hero_of(&s, 0), hero_of(&s, 1));
    let here = s.world.hero(hero).expect("hero").position;
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let beside = here
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
        .expect("open tile");
    s.world.hero_mut(foe).expect("foe").position = beside;
    s.move_hero(hero, beside).expect("attacks");
    let battle = &s.battle.as_ref().expect("battle").battle;
    assert_eq!(battle.fort_bonus(Side::Defender), 0);
}

#[test]
fn markets_trade_and_more_of_them_trade_better() {
    use ResourceKind::{Gold, Timber};
    let mut s = game(7);
    let me = PlayerId(0);
    let town = town_of(&s, 0);
    assert_eq!(s.markets_owned(me), 0);
    assert_eq!(
        s.trade(me, Gold, Timber, 1000),
        Err(GameError::Trade(TradeError::NoMarket))
    );
    raise(&mut s, town, "common.market");
    assert_eq!(s.markets_owned(me), 1);

    s.world.players[0].resources = Resources::gold(1000);
    let quoted = s.trade_quote(me, Gold, Timber, 1000).expect("quote");
    assert_eq!(s.world.players[0].resources, Resources::gold(1000), "a quote is free");
    let done = s.trade(me, Gold, Timber, 1000).expect("trades");
    assert_eq!(done, quoted);
    let held = s.world.players[0].resources;
    assert_eq!((held.gold, held.timber), (1000 - done.paid, done.received));
    assert!(s.log.last().is_some_and(|l| l.starts_with("Traded ")));
    let price = s.trade_price(me, Gold, Timber, 3).expect("price");
    assert_eq!(s.trade_quote(me, Gold, Timber, price).expect("quote").received, 3);

    // A second market in a second town improves the rate.
    s.towns[1].owner = Some(me);
    raise(&mut s, TownId(1), "common.market");
    assert_eq!(s.markets_owned(me), 2);
    let better = s.trade_quote(me, Gold, Timber, 90_000).expect("quote");
    s.towns[1].owner = Some(PlayerId(1));
    let worse = s.trade_quote(me, Gold, Timber, 90_000).expect("quote");
    assert!(better.received > worse.received);
}

#[test]
fn refused_trades_change_nothing() {
    use ResourceKind::{Gold, Stone};
    let mut s = game(7);
    let me = PlayerId(0);
    let town = town_of(&s, 0);
    raise(&mut s, town, "common.market");
    let before = s.world.players.clone();
    let held = before[0].resources.gold;
    assert_eq!(
        s.trade(me, Gold, Stone, held + 1_000),
        Err(GameError::Trade(TradeError::CannotAfford))
    );
    assert_eq!(
        s.trade(me, Gold, Gold, 100),
        Err(GameError::Trade(TradeError::SameResource))
    );
    assert_eq!(
        s.trade(PlayerId(1), Gold, Stone, 1000),
        Err(GameError::NotYourTurn)
    );
    assert_eq!(s.world.players, before);
}

#[test]
fn the_guild_offer_turns_over_each_week_and_a_hero_in_town_keeps_learning() {
    let mut s = game(7);
    let town = town_of(&s, 0);
    let hero = hero_of(&s, 0);
    raise(&mut s, town, "common.spell_guild_1");
    let gate = s.town(town).expect("town").position;
    s.world.hero_mut(hero).expect("hero").position = gate;
    let week_one = s.guild_spells(town, 1);
    assert_eq!(week_one.len(), 2);
    let all_first: HashSet<SpellId> = s
        .content
        .spells
        .iter()
        .filter(|sp| sp.level == 1)
        .map(|sp| sp.id.clone())
        .collect();
    let mut offered: HashSet<SpellId> = week_one.iter().cloned().collect();
    // On to week two: the offer changes and the hero standing there learns it.
    while s.world.date.week() < 2 {
        s.end_turn().expect("turn ends");
    }
    let week_two = s.guild_spells(town, 1);
    assert_ne!(week_two, week_one, "a new week, a new offer");
    offered.extend(week_two.iter().cloned());
    assert!(
        week_two.iter().all(|sp| known(&s, hero).contains(sp)),
        "learnt without walking in again"
    );
    assert_eq!(offered, all_first, "two weeks show every first-circle spell");
    // From week three the guild offers one more spell of each circle.
    while s.world.date.week() < 3 {
        s.end_turn().expect("turn ends");
    }
    assert_eq!(s.guild_spells(town, 1).len(), 3);
    assert_eq!(s.guild_spells(town, 4).len(), 2);
    let week_three: HashSet<SpellId> = s.guild_spells(town, 1).into_iter().collect();
    assert!(week_three.is_subset(&known(&s, hero)), "each week's offer is learnt");
}
