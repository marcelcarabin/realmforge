//! Lairs, trading posts, observatories, wellsprings, relics, and guards that flee or join.

use realm_adventure::MapObject;
use realm_content::Content;
use realm_core::{ArtifactId, Controller, HeroId, PlayerId, ResourceKind, Tile, UnitId, PACK_SLOTS};
use realm_game::{GameSession, JoinAnswer, MapSize, NewGame, PlayerSetup, Reaction, RELIC_SALE_GOLD};

fn game(controllers: [Controller; 2], size: MapSize) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = controllers
        .iter()
        .zip(content.factions.iter())
        .enumerate()
        .map(|(i, (&controller, f))| PlayerSetup { name: format!("P{i}"), faction: f.id.clone(), controller })
        .collect();
    GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size, seed: 11, difficulty: Default::default(), goal: Default::default() }).expect("starts")
}

fn human() -> GameSession {
    game([Controller::Human, Controller::Computer], MapSize::Small)
}

fn red(s: &GameSession) -> HeroId {
    s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).expect("hero").id
}

/// Strips the map to its towns and puts `object` on an open tile beside the red hero.
fn beside(s: &mut GameSession, object: MapObject) -> Tile {
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let at = s.world.hero(red(s)).unwrap().position;
    let open = at
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
        .expect("open tile");
    s.world.objects.insert(open, object);
    open
}

fn gold(s: &GameSession) -> i64 {
    s.world.player(PlayerId(0)).unwrap().resources.gold
}

fn weakest_unit(s: &GameSession) -> UnitId {
    s.content.units.iter().min_by_key(|u| (u.tier, u.id.clone())).unwrap().id.clone()
}

#[test]
fn new_games_have_stocked_lairs_and_relics_on_every_size() {
    for size in [MapSize::Small, MapSize::Medium, MapSize::Large] {
        let s = game([Controller::Computer; 2], size);
        let lairs: Vec<u32> = s
            .world
            .objects
            .values()
            .filter_map(|o| match o {
                MapObject::Lair { available, unit, .. } => {
                    assert!(s.content.unit(unit).unwrap().tier <= 4);
                    Some(*available)
                }
                _ => None,
            })
            .collect();
        assert!(!lairs.is_empty() && lairs.iter().all(|&n| n > 0), "{size:?}: stocked lairs");
        let relic = s.world.objects.values().find_map(|o| match o {
            MapObject::Relic { artifact } => Some(artifact.clone()),
            _ => None,
        });
        assert!(relic.is_some_and(|a| s.content.artifact(&a).is_some()), "{size:?}: a real artifact");
    }
}

#[test]
fn a_lair_is_claimed_recruited_from_and_grows_each_week() {
    let mut s = human();
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let tile = beside(&mut s, MapObject::Lair { unit: unit.clone(), available: 5, owner: None });
    s.move_hero(hero, tile).unwrap();
    assert!(matches!(&s.world.objects[&tile], MapObject::Lair { owner: Some(PlayerId(0)), .. }));
    let lair = s.lair_under(hero).expect("standing in it");
    assert_eq!(lair.available, 5);
    let cost = lair.cost.gold;
    assert!(cost > 0);

    let before = gold(&s);
    let had: u32 = s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum();
    assert!(s.recruit_from_lair(hero, 6).is_err(), "only five wait");
    s.recruit_from_lair(hero, 3).unwrap();
    assert_eq!(gold(&s), before - 3 * cost);
    let now: u32 = s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum();
    assert_eq!(now, had + 3);
    assert_eq!(s.lair_under(hero).unwrap().available, 2);

    s.world.player_mut(PlayerId(0)).unwrap().resources.gold = cost;
    assert_eq!(s.lair_most(hero), 1, "only one is affordable");
    assert!(s.recruit_from_lair(hero, 2).is_err());

    // A week later more have gathered.
    while s.world.date.day < 8 {
        s.end_turn().unwrap();
    }
    assert_eq!(s.lair_under(hero).unwrap().available, 2 + s.lair_growth(&unit));
}

#[test]
fn a_trading_post_trades_worse_than_a_market_and_only_on_the_spot() {
    let mut s = human();
    let hero = red(&s);
    let tile = beside(&mut s, MapObject::TradingPost);
    assert!(s.post_trade(hero, ResourceKind::Gold, ResourceKind::Timber, 3000).is_err(), "not there yet");
    s.move_hero(hero, tile).unwrap();
    assert!(s.at_trading_post(hero));
    let post = s.post_quote(ResourceKind::Gold, ResourceKind::Timber, 3000).unwrap();
    let market = realm_town::market::quote(1, ResourceKind::Gold, ResourceKind::Timber, 3000).unwrap();
    assert!(post.received < market.received, "worse than a single market");
    let (g, t) = (gold(&s), s.world.player(PlayerId(0)).unwrap().resources.timber);
    let trade = s.post_trade(hero, ResourceKind::Gold, ResourceKind::Timber, 3000).unwrap();
    assert_eq!(gold(&s), g - trade.paid);
    assert_eq!(s.world.player(PlayerId(0)).unwrap().resources.timber, t + trade.received);
}

#[test]
fn an_observatory_and_a_wellspring_help_the_visitor() {
    let mut s = human();
    let hero = red(&s);
    let tile = beside(&mut s, MapObject::Observatory { seen_by: Vec::new() });
    let far = Tile::new(tile.x, (tile.y + 13).min(s.world.map.height as i32 - 1));
    let far = if s.world.visible(PlayerId(0), far) { Tile::new(tile.x, (tile.y - 13).max(0)) } else { far };
    s.move_hero(hero, tile).unwrap();
    assert!(s.world.visible(PlayerId(0), far), "the land far off comes into view");

    let mut s = human();
    let hero = red(&s);
    s.world.hero_mut(hero).unwrap().focus = 0;
    let tile = beside(&mut s, MapObject::Wellspring { drawn: Vec::new() });
    s.move_hero(hero, tile).unwrap();
    let h = s.world.hero(hero).unwrap();
    assert_eq!(h.focus, h.max_focus());
    assert!(matches!(&s.world.objects[&tile], MapObject::Wellspring { drawn } if drawn == &vec![hero]));
    while s.world.date.day < 8 {
        s.end_turn().unwrap();
    }
    assert!(matches!(&s.world.objects[&tile], MapObject::Wellspring { drawn } if drawn.is_empty()), "refills weekly");
}

#[test]
fn a_relic_gives_its_artifact_or_is_sold_from_full_packs() {
    let mut s = human();
    let hero = red(&s);
    let id: ArtifactId = s.content.artifacts.iter().find(|a| a.rarity == 2).unwrap().id.clone();
    let tile = beside(&mut s, MapObject::Relic { artifact: id.clone() });
    s.move_hero(hero, tile).unwrap();
    assert!(s.world.hero(hero).unwrap().gear.has(&id));
    assert!(!s.world.objects.contains_key(&tile));

    let mut s = human();
    let hero = red(&s);
    // Every slot filled and the backpack full: nothing more fits.
    let kinds = realm_core::Slot::ALL.map(|s| s.kind()).into_iter().chain([realm_core::SlotKind::Head; PACK_SLOTS]);
    let gear = &mut s.world.hero_mut(hero).unwrap().gear;
    for (i, slot) in kinds.enumerate() {
        let filler = realm_core::Artifact { id: ArtifactId::new(format!("filler{i}")), bonus: Default::default(), slot, set: None };
        gear.receive(filler).unwrap();
    }
    let carried = gear.len();
    let tile = beside(&mut s, MapObject::Relic { artifact: id.clone() });
    let before = gold(&s);
    s.move_hero(hero, tile).unwrap();
    assert_eq!(gold(&s), before + 2 * RELIC_SALE_GOLD);
    assert_eq!(s.world.hero(hero).unwrap().gear.len(), carried);
}

/// A guard of `count` weakest creatures beside the red hero, whose army is made `boost`
/// creatures stronger. Returns the guard's tile.
fn guard_beside(s: &mut GameSession, count: u32, boost: u32) -> Tile {
    let unit = weakest_unit(s);
    let hero = red(s);
    let strong = s.content.units.iter().max_by_key(|u| u.tier).unwrap().id.clone();
    s.world.hero_mut(hero).unwrap().army.add(&strong, boost);
    beside(s, MapObject::Guard { unit, count })
}

#[test]
fn guards_fight_a_hero_who_is_not_much_stronger() {
    let mut s = human();
    let hero = red(&s);
    s.world.hero_mut(hero).unwrap().army = Default::default();
    let unit = weakest_unit(&s);
    s.world.hero_mut(hero).unwrap().army.add(&unit, 10);
    let tile = beside(&mut s, MapObject::Guard { unit, count: 10 });
    assert_eq!(s.guard_reaction(hero, tile), Reaction::Fight);
    s.move_hero(hero, tile).unwrap();
    assert!(s.battle.is_some());
}

#[test]
fn weak_guards_flee_from_a_far_stronger_hero() {
    let mut s = human();
    let hero = red(&s);
    let tile = guard_beside(&mut s, 30, 20);
    assert_eq!(s.guard_reaction(hero, tile), Reaction::Flee, "a horde never joins, and is routed");
    let xp = s.world.hero(hero).unwrap().experience;
    s.move_hero(hero, tile).unwrap();
    assert!(s.battle.is_none());
    assert!(!s.world.objects.contains_key(&tile), "they ran");
    assert!(s.world.hero(hero).unwrap().experience > xp, "a little experience");
}

/// Finds a game and tile where a small pack offers to join the red hero.
fn joining(controllers: [Controller; 2]) -> (GameSession, Tile) {
    let mut s = game(controllers, MapSize::Small);
    let first = guard_beside(&mut s, 6, 20);
    let hero = red(&s);
    let guard = s.world.objects.remove(&first).expect("guard");
    // Whether a pack joins is fixed by its tile: try every tile around the hero.
    let around = s.world.hero(hero).unwrap().position.neighbors();
    for t in around {
        if s.world.map.passable(t) && s.world.hero_at(t).is_none() && !s.world.objects.contains_key(&t) {
            s.world.objects.insert(t, guard.clone());
            if s.guard_reaction(hero, t) == Reaction::Join {
                return (s, t);
            }
            s.world.objects.remove(&t);
        }
    }
    panic!("no tile where the pack joins");
}

#[test]
fn a_small_pack_may_offer_to_join_and_the_human_decides() {
    let (mut s, tile) = joining([Controller::Human, Controller::Computer]);
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let had: u32 = s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum();
    s.move_hero(hero, tile).unwrap();
    assert!(s.battle.is_none());
    let offer = s.guard_offer.clone().expect("an offer");
    assert_eq!((offer.tile, offer.count), (tile, 6));
    s.answer_offer(JoinAnswer::Accept).unwrap();
    assert!(s.guard_offer.is_none());
    assert!(!s.world.objects.contains_key(&tile));
    let now: u32 = s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum();
    assert_eq!(now, had + 6);

    // Asked again, the same pack makes the same offer; this time it is fought.
    let (mut s, tile) = joining([Controller::Human, Controller::Computer]);
    let hero = red(&s);
    s.move_hero(hero, tile).unwrap();
    s.answer_offer(JoinAnswer::Leave).unwrap();
    assert!(s.world.objects.contains_key(&tile), "left standing");
    let back = s.world.hero(hero).unwrap().position;
    s.world.hero_mut(hero).unwrap().movement = 1000;
    s.move_hero(hero, tile).unwrap();
    assert!(s.guard_offer.is_some(), "the same offer from {back:?}");
    s.answer_offer(JoinAnswer::Fight).unwrap();
    assert!(s.battle.is_some());
}

#[test]
fn computers_accept_a_pack_that_joins() {
    let (mut s, tile) = joining([Controller::Computer, Controller::Computer]);
    let hero = red(&s);
    s.move_hero(hero, tile).unwrap();
    assert!(s.guard_offer.is_none() && s.battle.is_none());
    assert!(!s.world.objects.contains_key(&tile));
}

#[test]
fn sites_survive_a_save() {
    let mut s = human();
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let tile = beside(&mut s, MapObject::Lair { unit, available: 5, owner: None });
    s.move_hero(hero, tile).unwrap();
    let json = s.save_json().unwrap();
    let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).unwrap();
    assert_eq!(loaded.world, s.world);

    let full = game([Controller::Human, Controller::Computer], MapSize::Medium);
    let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &full.save_json().unwrap()).unwrap();
    assert_eq!(loaded.world, full.world);
}
