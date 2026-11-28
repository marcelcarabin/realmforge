//! Weekly events, scenario goals and the turn summary.

use realm_adventure::{daily_movement, MapObject};
use realm_content::Content;
use realm_core::{Artifact, BuildingId, Controller, FactionId, PlayerId, ResourceKind, Tile};
use realm_game::events::roll_event;
use realm_game::goals::{HOLD_DAYS, SURVIVAL_DAY, TREASURES};
use realm_game::{GameSession, Goal, MapSize, NewGame, PlayerSetup, WeekEvent};

fn setup(goal: Goal, seed: u64) -> NewGame {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .enumerate()
        .map(|(i, f)| PlayerSetup { name: format!("P{i}"), faction: f.id.clone(), controller: Controller::Human })
        .collect();
    NewGame { players, size: MapSize::Small, seed, difficulty: Default::default(), goal }
}

fn game(goal: Goal) -> GameSession {
    GameSession::new_game(Content::load_embedded().unwrap(), &setup(goal, 7)).expect("starts")
}

/// Ends turns until it is `player`'s turn on a later day.
fn next_day(s: &mut GameSession) {
    let day = s.world.date.day;
    while s.world.date.day == day || s.world.current_player != PlayerId(0) {
        s.end_turn().unwrap();
    }
}

fn gold(s: &GameSession, p: u8) -> i64 {
    s.world.player(PlayerId(p)).unwrap().resources.gold
}

fn factions(s: &GameSession) -> Vec<FactionId> {
    s.content.factions.iter().map(|f| f.id.clone()).collect()
}

/// A seed whose week `week` rolls an event `wanted` accepts.
fn seed_for(s: &GameSession, week: u32, wanted: impl Fn(&WeekEvent) -> bool) -> u64 {
    let f = factions(s);
    (0..10_000).find(|&seed| wanted(&roll_event(seed, week, &f))).expect("some seed rolls it")
}

/// Gives player 0 a gold mine.
fn own_gold_mine(s: &mut GameSession) {
    let mine = s.world.objects.values_mut().find(|o| matches!(o, MapObject::Mine { kind: ResourceKind::Gold, .. }));
    match mine {
        Some(MapObject::Mine { owner, .. }) => *owner = Some(PlayerId(0)),
        _ => panic!("map has a gold mine"),
    }
}

/// Moves the game to the last day of week one.
fn to_week_end(s: &mut GameSession) {
    while s.world.date.day < 7 {
        next_day(s);
    }
}

#[test]
fn the_first_week_has_no_event_and_later_weeks_do() {
    let mut s = game(Goal::Conquest);
    assert!(s.week_event().is_none());
    to_week_end(&mut s);
    next_day(&mut s);
    assert_eq!(s.world.date.week(), 2);
    let rolled = roll_event(s.scenario.seed, 2, &factions(&s));
    assert_eq!(s.week_event(), Some(&rolled));
    assert_eq!(s.week_news(), Some(&rolled), "the human is told");
    s.dismiss_week_news();
    assert!(s.week_news().is_none(), "once");
    s.end_turn().unwrap();
    assert!(s.week_news().is_some(), "the next human is told too");
}

#[test]
fn gold_rush_doubles_gold_mines_and_ends_with_the_week() {
    let probe = game(Goal::Conquest);
    let f = factions(&probe);
    // Week 2 a gold rush, week 3 quiet.
    let seed = (0..100_000u64)
        .find(|&x| roll_event(x, 2, &f) == WeekEvent::GlintingVein && roll_event(x, 3, &f) == WeekEvent::Quiet)
        .unwrap();
    let mut s = game(Goal::Conquest);
    s.scenario.seed = seed;
    own_gold_mine(&mut s);
    to_week_end(&mut s);
    let before = gold(&s, 0);
    next_day(&mut s);
    let rush = gold(&s, 0) - before;
    assert_eq!(s.week_event(), Some(&WeekEvent::GlintingVein));
    let before = gold(&s, 0);
    next_day(&mut s);
    let normal_rush_day = gold(&s, 0) - before;
    assert_eq!(rush, normal_rush_day, "every day of the week");
    while s.world.date.week() < 3 {
        next_day(&mut s);
    }
    let before = gold(&s, 0);
    next_day(&mut s);
    assert_eq!(s.week_event(), Some(&WeekEvent::Quiet));
    assert_eq!(rush - (gold(&s, 0) - before), 600, "the mine's 600 is no longer doubled");
}

#[test]
fn a_fair_pays_every_town_and_long_roads_add_movement() {
    let mut fair = game(Goal::Conquest);
    let mut base = game(Goal::Conquest);
    fair.scenario.week.event = Some(WeekEvent::Fair);
    next_day(&mut fair);
    next_day(&mut base);
    let towns = fair.towns.iter().filter(|t| t.owner == Some(PlayerId(0))).count() as i64;
    assert_eq!(gold(&fair, 0) - gold(&base, 0), 250 * towns);

    let mut roads = game(Goal::Conquest);
    roads.scenario.week.event = Some(WeekEvent::LongRoads);
    roads.end_turn().unwrap();
    let h = roads.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap();
    assert_eq!(h.movement, daily_movement(h) + 300);
}

#[test]
fn lantern_owl_teaches_more_and_clear_skies_see_farther() {
    let mut s = game(Goal::Conquest);
    let hero = s.world.heroes[0].id;
    s.scenario.week.event = Some(WeekEvent::LanternOwl);
    s.world.hero_mut(hero).unwrap().chest = Some(1000);
    s.open_chest(hero, false).unwrap();
    assert_eq!(s.world.hero(hero).unwrap().experience, 1200);

    let mut clear = game(Goal::Conquest);
    let base = game(Goal::Conquest);
    clear.scenario.week.event = Some(WeekEvent::ClearSkies);
    clear.end_turn().unwrap();
    let seen = |s: &GameSession| {
        let w = &s.world;
        (0..w.map.height as i32)
            .flat_map(|y| (0..w.map.width as i32).map(move |x| Tile::new(x, y)))
            .filter(|&t| w.visible(PlayerId(1), t))
            .count()
    };
    assert!(seen(&clear) > seen(&base));
}

#[test]
fn kindred_and_withered_weeks_change_growth() {
    let probe = game(Goal::Conquest);
    let mine = probe.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().faction.clone();
    let pool = |s: &GameSession| -> u32 {
        s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().available.iter().map(|(_, n)| n).sum()
    };
    let mut results = Vec::new();
    for wanted in [WeekEvent::Quiet, WeekEvent::Kindred(mine.clone()), WeekEvent::WitheredField] {
        let mut s = game(Goal::Conquest);
        s.scenario.seed = seed_for(&s, 2, |e| *e == wanted);
        to_week_end(&mut s);
        let before = pool(&s);
        next_day(&mut s);
        assert_eq!(s.week_event(), Some(&wanted));
        results.push(pool(&s) - before);
    }
    let [quiet, kindred, withered] = results[..] else { unreachable!() };
    assert!(quiet > 0);
    assert!(kindred > quiet, "{kindred} > {quiet}");
    assert!(withered < quiet, "{withered} < {quiet}");
}

#[test]
fn restless_wilds_swell_the_guards() {
    let guards = |s: &GameSession| -> u32 {
        s.world.objects.values().map(|o| if let MapObject::Guard { count, .. } = o { *count } else { 0 }).sum()
    };
    let mut s = game(Goal::Conquest);
    s.scenario.seed = seed_for(&s, 2, |e| *e == WeekEvent::RestlessWilds);
    to_week_end(&mut s);
    let before = guards(&s);
    next_day(&mut s);
    assert!(guards(&s) >= before + before / 4);
}

#[test]
fn conquest_is_the_default_and_old_saves_load_as_conquest() {
    let s = game(Goal::Conquest);
    assert_eq!(s.goal(), Goal::Conquest);
    assert!(s.winner().is_none());
    // A setup from before goals.
    let json = serde_json::to_string(&setup(Goal::Conquest, 3)).unwrap().replace(",\"goal\":\"Conquest\"", "");
    assert!(!json.contains("goal"));
    let old: NewGame = serde_json::from_str(&json).unwrap();
    assert_eq!(old.goal, Goal::Conquest);
    // A save from before goals, events and summaries.
    let mut save: serde_json::Value = serde_json::from_str(&game(Goal::HoldCapital).save_json().unwrap()).unwrap();
    save.as_object_mut().unwrap().remove("scenario");
    let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &save.to_string()).unwrap();
    assert_eq!(loaded.goal(), Goal::Conquest);
    assert!(loaded.week_event().is_none());
    assert!(loaded.winner().is_none());
    // And a game saved with a goal keeps it.
    let kept = GameSession::load_json(Content::load_embedded().unwrap(), &game(Goal::Survival).save_json().unwrap()).unwrap();
    assert_eq!(kept.goal(), Goal::Survival);
}

#[test]
fn holding_the_capital_for_a_week_wins() {
    let mut s = game(Goal::HoldCapital);
    let capital = s.capital().expect("a capital");
    let t = s.town(capital).unwrap();
    assert!(t.owner.is_none() && !t.garrison.is_empty(), "an unowned, guarded town in the middle");
    assert!(s.world.visible(PlayerId(0), t.position), "everyone knows where it is");
    assert_eq!(s.capital_tile(), Some(s.town(capital).unwrap().position));
    s.towns[capital.0 as usize].owner = Some(PlayerId(1));
    for day in 1..HOLD_DAYS {
        next_day(&mut s);
        assert!(s.winner().is_none(), "not yet after {day} days");
        if day == 3 {
            // Lost and retaken: the count starts again.
            s.towns[capital.0 as usize].owner = Some(PlayerId(0));
            next_day(&mut s);
            s.towns[capital.0 as usize].owner = Some(PlayerId(1));
        }
    }
    assert!(s.goal_line(PlayerId(0)).contains("P1 holds it"));
    while s.winner().is_none() {
        next_day(&mut s);
        assert!(s.world.date.day < 30);
    }
    assert_eq!(s.winner(), Some(PlayerId(1)));
    assert!(s.victory_reason().unwrap().contains("capital"));
}

#[test]
fn carrying_enough_treasures_wins_a_treasure_hunt() {
    let mut s = game(Goal::TreasureHunt);
    let picks: Vec<Artifact> = s.content.artifacts.iter().take(TREASURES).map(|a| s.content.make_artifact(a)).collect();
    let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
    let carry = |s: &mut realm_game::GameSession, hero, items: &[Artifact]| {
        let gear = &mut s.world.hero_mut(hero).unwrap().gear;
        gear.take_all();
        gear.absorb(items.to_vec());
    };
    carry(&mut s, hero, &picks[..TREASURES - 1]);
    assert!(s.winner().is_none());
    carry(&mut s, hero, &picks);
    assert_eq!(s.winner(), Some(PlayerId(1)), "worn and packed treasures both count");
    // In a Conquest game treasures do not win.
    let mut c = game(Goal::Conquest);
    let hero = c.world.heroes[0].id;
    carry(&mut c, hero, &picks);
    assert!(c.winner().is_none());
}

#[test]
fn survival_scores_the_realm_when_time_runs_out() {
    let mut s = game(Goal::Survival);
    // Blue hires a second hero beside its first.
    let first = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().position;
    let faction = s.world.player(PlayerId(1)).unwrap().faction.clone();
    let spot = first.neighbors().into_iter().find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t)).unwrap();
    s.spawn_hero(PlayerId(1), &faction, spot, false).unwrap();
    s.world.date.day = SURVIVAL_DAY - 2;
    next_day(&mut s);
    assert!(s.winner().is_none());
    assert!(s.score_of(PlayerId(1)) > s.score_of(PlayerId(0)));
    next_day(&mut s);
    assert_eq!(s.world.date.day, SURVIVAL_DAY);
    assert_eq!(s.winner(), Some(PlayerId(1)));
    // Losing the hero afterwards changes nothing: the game was decided.
    let second = s.world.heroes.iter().rev().find(|h| h.owner == PlayerId(1)).unwrap().id;
    s.world.remove_hero(second);
    assert_eq!(s.winner(), Some(PlayerId(1)));
}

#[test]
fn the_summary_tells_what_happened_since_the_last_turn() {
    let mut s = game(Goal::Conquest);
    assert!(s.turn_summary().is_none(), "nothing on the first day");
    let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().id;
    s.build(town, &BuildingId::new("common.tavern")).unwrap();
    let (unit, _) = s.town(town).unwrap().available[0].clone();
    s.recruit(town, &unit, 2).unwrap();
    s.end_turn().unwrap();

    // Blue's turn: Blue walks a hero up to Red's hero and attacks; Red is given a free town.
    let free = s.towns.iter().position(|t| t.owner == Some(PlayerId(1))).unwrap();
    let red_town_tile = s.town(town).unwrap().position;
    let blue = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
    let red = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
    let red_at = s.world.hero(red).unwrap().position;
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
    let beside = red_at
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
        .unwrap();
    s.world.hero_mut(blue).unwrap().position = beside;
    s.move_hero(blue, red_at).unwrap();
    assert!(s.battle.is_some(), "Blue attacks Red");
    s.auto_resolve().unwrap();
    s.towns[free].owner = Some(PlayerId(0));
    s.end_turn().unwrap();

    assert_eq!(s.world.current_player, PlayerId(0));
    let summary = s.turn_summary().expect("a summary for Red").clone();
    assert_eq!(summary.day, 2);
    assert!(summary.income.gold > 0);
    assert!(summary.built.iter().any(|b| b.contains("Tavern")), "{:?}", summary.built);
    assert_eq!(summary.recruited.len(), 1);
    assert!(summary.recruited[0].starts_with("2 "));
    assert_eq!(summary.battles.len(), 1, "{:?}", summary.battles);
    assert!(summary.battles[0].contains("(P1) attacked"));
    assert_eq!(summary.gained.len(), 1);
    assert!(summary.lost.is_empty());
    // Blue's hero is near Red's town if it survived and stands within reach of it.
    if let Some(h) = s.world.hero(blue) {
        let d = (h.position.x - red_town_tile.x).abs().max((h.position.y - red_town_tile.y).abs());
        if d <= realm_game::summary::NEAR_TOWN {
            assert_eq!(summary.sighted.len(), 1, "{:?}", summary.sighted);
        }
    }
    s.dismiss_summary(false);
    assert!(s.turn_summary().is_none());
    s.end_turn().unwrap();
    s.towns[free].owner = Some(PlayerId(1));
    s.end_turn().unwrap();
    let summary = s.turn_summary().expect("shown again");
    assert_eq!(summary.lost.len(), 1);
    assert!(summary.battles.is_empty() && summary.built.is_empty());
    s.dismiss_summary(true);
    next_day(&mut s);
    assert!(s.turn_summary().is_none(), "not shown again this game");
}

#[test]
fn every_map_gets_a_reachable_capital() {
    for size in [MapSize::Small, MapSize::Medium, MapSize::Large] {
        for players in 2..=4usize {
            for seed in 0..6 {
                let content = Content::load_embedded().unwrap();
                let mut setup = setup(Goal::HoldCapital, seed);
                setup.size = size;
                setup.players = (0..players)
                    .map(|i| PlayerSetup {
                        name: format!("P{i}"),
                        faction: content.factions[i % content.factions.len()].id.clone(),
                        controller: Controller::Computer,
                    })
                    .collect();
                let s = GameSession::new_game(content, &setup).expect("starts");
                let capital = s.capital().unwrap_or_else(|| panic!("{size:?} {players} {seed}: a capital"));
                assert!(s.town(capital).unwrap().owner.is_none());
            }
        }
    }
}
