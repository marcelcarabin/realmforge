//! Mills, creature caves, hermits, charm fonts and signposts in a running game.

use realm_adventure::{signpost_text, MapObject, FONT_LUCK, WATERMILL_GOLD};
use realm_content::Content;
use realm_core::{Controller, HeroId, PlayerId, SkillKind, Tile, UnitId, MAX_SKILLS};
use realm_game::{Difficulty, GameSession, MapSize, NewGame, PlayerSetup};

fn game_at(controllers: [Controller; 2], difficulty: Difficulty) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = controllers
        .iter()
        .zip(content.factions.iter())
        .enumerate()
        .map(|(i, (&controller, f))| PlayerSetup { name: format!("P{i}"), faction: f.id.clone(), controller })
        .collect();
    GameSession::new_game(content, &NewGame { players, size: MapSize::Small, seed: 11, difficulty, goal: Default::default(), underground: Default::default(), water: Default::default() }).expect("starts")
}

fn human() -> GameSession {
    game_at([Controller::Human, Controller::Human], Difficulty::Normal)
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

/// Walks the red hero onto `tile` and puts it back where it stood.
fn visit(s: &mut GameSession, tile: Tile) {
    let hero = red(s);
    let from = s.world.hero(hero).unwrap().position;
    s.world.hero_mut(hero).unwrap().movement = 5000;
    s.move_hero(hero, tile).unwrap();
    if let Some(h) = s.world.hero_mut(hero) {
        h.position = from;
    }
}

fn said(s: &GameSession, what: &str) -> bool {
    s.log.iter().any(|line| line.contains(what))
}

fn weakest_unit(s: &GameSession) -> UnitId {
    s.content.units.iter().min_by_key(|u| (u.tier, u.id.clone())).unwrap().id.clone()
}

fn cave(unit: &UnitId, guards: u32) -> MapObject {
    MapObject::Cave { unit: unit.clone(), guards, available: 0, owner: None }
}

fn cave_guards(s: &GameSession) -> u32 {
    s.world.objects.values().map(|o| if let MapObject::Cave { guards, .. } = o { *guards } else { 0 }).sum()
}

#[test]
fn difficulty_scales_a_caves_keepers() {
    let seats = [Controller::Human, Controller::Computer];
    let hard = cave_guards(&game_at(seats, Difficulty::Hard));
    let easy = cave_guards(&game_at(seats, Difficulty::Easy));
    assert!(easy > 0 && hard > easy, "{easy} {hard}");
}

#[test]
fn a_cave_is_won_in_battle_and_then_hires_out_to_its_owner() {
    let mut s = human();
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let tile = beside(&mut s, cave(&unit, 2));
    assert!(s.lair_under(hero).is_none());
    s.move_hero(hero, tile).unwrap();
    assert!(s.battle.is_some(), "its keepers fight, and never flee or join");
    assert!(s.guard_offer.is_none());
    let report = s.auto_resolve().unwrap();
    assert!(report.attacker_won && report.experience > 0);
    let stock = s.lair_growth(&unit);
    assert_eq!(
        s.world.objects[&tile],
        MapObject::Cave { unit: unit.clone(), guards: 0, available: stock, owner: Some(PlayerId(0)) }
    );
    let name = s.content.unit(&unit).unwrap().name.clone();
    assert!(said(&s, &format!("cave of {name}")), "{:?}", s.log);

    s.world.hero_mut(hero).unwrap().movement = 5000;
    s.move_hero(hero, tile).unwrap();
    let offer = s.lair_under(hero).expect("hiring");
    assert!(offer.cave);
    assert_eq!(offer.available, stock);
    let count = |s: &GameSession| -> u32 {
        s.world.hero(hero).unwrap().army.stacks().filter(|st| st.unit == unit).map(|st| st.count).sum()
    };
    let had = count(&s);
    s.recruit_from_lair(hero, stock).unwrap();
    assert_eq!(count(&s), had + stock);
    assert_eq!(s.lair_under(hero).unwrap().available, 0);

    // Only the flag's owner may hire.
    if let Some(MapObject::Cave { owner, .. }) = s.world.objects.get_mut(&tile) {
        *owner = Some(PlayerId(1));
    }
    assert!(s.lair_under(hero).is_none());

    // The offer comes round with the new week.
    if let Some(MapObject::Cave { owner, .. }) = s.world.objects.get_mut(&tile) {
        *owner = Some(PlayerId(0));
    }
    while s.world.date.day < 8 {
        s.end_turn().unwrap();
    }
    assert!(matches!(s.world.objects[&tile], MapObject::Cave { available, .. } if available == stock));
}

#[test]
fn keepers_that_win_keep_their_cave() {
    let mut s = human();
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let tile = beside(&mut s, cave(&unit, 5000));
    s.move_hero(hero, tile).unwrap();
    assert!(!s.auto_resolve().unwrap().attacker_won);
    assert!(matches!(s.world.objects[&tile], MapObject::Cave { guards, owner: None, .. } if guards > 0 && guards <= 5000));
}

#[test]
fn a_charm_font_lends_luck_to_exactly_one_battle() {
    let mut s = human();
    let hero = red(&s);
    let unit = weakest_unit(&s);
    let font = beside(&mut s, MapObject::CharmFont { drunk: Vec::new() });
    let luck = |s: &GameSession| s.hero_spirit(s.world.hero(hero).unwrap()).1;
    let before = luck(&s);
    visit(&mut s, font);
    assert_eq!(luck(&s), before + FONT_LUCK);
    assert!(said(&s, "luck"));

    s.world.objects.remove(&font);
    // Too many to be daunted: they stand and fight.
    s.world.objects.insert(font, MapObject::Guard { unit, count: 40 });
    s.world.hero_mut(hero).unwrap().movement = 5000;
    s.move_hero(hero, font).unwrap();
    assert!(s.battle.is_some());
    assert_eq!(luck(&s), before + FONT_LUCK, "still lucky while it lasts");
    s.auto_resolve().unwrap();
    assert_eq!(s.world.fortune(hero), 0);
}

#[test]
fn mills_and_signposts_write_their_visit_down() {
    let mut s = human();
    let mill = beside(&mut s, MapObject::Watermill { visited: Vec::new() });
    let gold = s.current_player().resources.gold;
    visit(&mut s, mill);
    assert_eq!(s.current_player().resources.gold, gold + WATERMILL_GOLD);
    assert!(said(&s, "watermill"));

    let mill = beside(&mut s, MapObject::Windmill { seed: 3, visited: Vec::new() });
    visit(&mut s, mill);
    assert!(said(&s, "windmill"));

    let sign = beside(&mut s, MapObject::Signpost { line: 4 });
    visit(&mut s, sign);
    assert!(said(&s, signpost_text(4)));
}

#[test]
fn a_hermit_names_the_lesson_and_replaces_offers_it_spoils() {
    let mut s = human();
    let hero = red(&s);
    let hut = beside(&mut s, MapObject::Hermit { taught: Vec::new() });
    // One slot left, and a level-up choice that offers only skills new to the hero.
    {
        let h = s.world.hero_mut(hero).unwrap();
        h.skills.clear();
        for k in SkillKind::ALL.into_iter().take(MAX_SKILLS - 1) {
            h.learn(k);
        }
        let new: Vec<SkillKind> = SkillKind::ALL.into_iter().skip(MAX_SKILLS - 1).collect();
        h.skill_offers = vec![vec![new[0], new[1]]];
    }
    visit(&mut s, hut);
    let h = s.world.hero(hero).unwrap();
    assert_eq!(h.skills.len(), MAX_SKILLS);
    let learned = h.skills.last().unwrap().kind;
    assert!(said(&s, learned.name()), "{:?}", s.log);
    assert!(
        h.skill_offers.iter().all(|o| !o.is_empty() && o.iter().all(|k| h.learnable().contains(k))),
        "{:?}",
        h.skill_offers
    );
    assert_eq!(h.skill_offers.len(), 1, "the choice is still owed");
}

#[test]
fn blessings_and_landmarks_survive_a_save() {
    let mut s = human();
    let hero = red(&s);
    let font = beside(&mut s, MapObject::CharmFont { drunk: Vec::new() });
    visit(&mut s, font);
    let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &s.save_json().unwrap()).unwrap();
    assert_eq!(loaded.world, s.world);
    assert_eq!(loaded.world.fortune(hero), FONT_LUCK);
}
