//! Boats: boarding, sailing, landing, and planning across land and water.

mod common;
use common::*;
use realm_adventure::*;
use realm_core::*;

/// A 12x5 world: land on columns 0..=2 and 9..=11, a strait of water between.
fn strait() -> World {
    let mut w = world(12, 5);
    for y in 0..5 {
        for x in 3..9 {
            w.map.set_terrain(t(x, y), Terrain::Water);
        }
    }
    w
}

fn with_boat(hero_at: Tile, boat: Tile) -> World {
    let mut w = strait();
    w.objects.insert(boat, MapObject::Boat);
    assert!(w.add_hero(hero(1, 0, hero_at)));
    w
}

#[test]
fn boarding_takes_the_boat_and_the_rest_of_the_day() {
    let mut w = with_boat(t(2, 2), t(3, 2));
    let events = walk(&mut w, 1, t(3, 2));
    assert_eq!(pos(&w, 1), t(3, 2));
    assert_eq!(movement(&w, 1), 0);
    assert!(
        !w.objects.contains_key(&t(3, 2)),
        "the boat goes with the hero"
    );
    assert!(w.afloat(HeroId(1)));
    assert!(events.contains(&AdventureEvent::Embarked {
        hero: HeroId(1),
        tile: t(3, 2)
    }));
}

#[test]
fn boarding_needs_one_plain_step_of_movement() {
    let mut w = with_boat(t(2, 2), t(3, 2));
    w.hero_mut(HeroId(1)).unwrap().movement = BOARD_STEP - 1;
    let events = walk(&mut w, 1, t(3, 2));
    assert_eq!(pos(&w, 1), t(2, 2));
    assert_eq!(
        events,
        vec![AdventureEvent::OutOfMovement { hero: HeroId(1) }]
    );
    assert_eq!(w.objects.get(&t(3, 2)), Some(&MapObject::Boat));
}

#[test]
fn water_cannot_be_entered_without_a_boat() {
    let mut w = strait();
    assert!(w.add_hero(hero(1, 0, t(2, 2))));
    assert!(path(&w, t(2, 2), t(3, 2), HeroId(1)).is_none());
    assert!(path(&w, t(2, 2), t(10, 2), HeroId(1)).is_none());
    let forced = Path {
        tiles: vec![t(3, 2)],
        total_cost: 0,
    };
    assert_eq!(
        w.move_hero(HeroId(1), &forced),
        vec![AdventureEvent::Blocked {
            hero: HeroId(1),
            tile: t(3, 2)
        }]
    );
}

#[test]
fn sailing_has_its_own_cost() {
    let mut w = with_boat(t(2, 2), t(3, 2));
    walk(&mut w, 1, t(3, 2));
    w.hero_mut(HeroId(1)).unwrap().movement = 1500;
    walk(&mut w, 1, t(6, 2));
    assert_eq!(pos(&w, 1), t(6, 2));
    assert_eq!(movement(&w, 1), 1500 - 3 * SAIL_COST);
}

/// The hero already at sea on `at`, with a full day ahead.
fn at_sea(at: Tile) -> World {
    let mut w = with_boat(t(2, at.y), t(3, at.y));
    walk(&mut w, 1, t(3, at.y));
    w.hero_mut(HeroId(1)).unwrap().movement = 1500;
    if at != t(3, at.y) {
        walk(&mut w, 1, at);
        w.hero_mut(HeroId(1)).unwrap().movement = 1500;
    }
    w
}

#[test]
fn landing_leaves_the_boat_behind_and_ends_the_day() {
    let mut w = at_sea(t(8, 2));
    let events = walk(&mut w, 1, t(9, 1));
    assert_eq!(pos(&w, 1), t(9, 1));
    assert_eq!(movement(&w, 1), 0);
    assert!(!w.afloat(HeroId(1)));
    assert_eq!(w.objects.get(&t(8, 2)), Some(&MapObject::Boat));
    assert!(events.contains(&AdventureEvent::Disembarked {
        hero: HeroId(1),
        boat: t(8, 2)
    }));
}

#[test]
fn landing_on_a_treasure_picks_it_up() {
    let mut w = at_sea(t(8, 2));
    w.objects.insert(t(9, 2), MapObject::Chest { gold: 500 });
    walk(&mut w, 1, t(9, 2));
    assert_eq!(pos(&w, 1), t(9, 2));
    assert_eq!(w.player(PlayerId(0)).unwrap().resources.gold, 500);
    assert_eq!(w.objects.get(&t(8, 2)), Some(&MapObject::Boat));
}

#[test]
fn one_plan_covers_walking_boarding_sailing_and_landing() {
    let w = with_boat(t(0, 2), t(3, 2));
    let p = path(&w, t(0, 2), t(11, 2), HeroId(1)).expect("crosses by boat");
    assert!(p.tiles.contains(&t(3, 2)), "boards the boat");
    // Two steps to the shore, board, five sails, land, two steps.
    assert_eq!(
        p.total_cost,
        2 * 100 + 2 * BOARD_PLAN_COST + 5 * SAIL_COST + 2 * 100
    );
    assert_eq!(travel_costs(&w, HeroId(1))[&t(11, 2)], p.total_cost);
}

#[test]
fn todays_reach_ends_at_the_boat_or_the_shore() {
    let w = with_boat(t(1, 2), t(3, 2));
    let reach = reachable_today(&w, HeroId(1));
    assert_eq!(reach.get(&t(3, 2)), Some(&1500), "boarding spends the day");
    assert!(
        !reach.contains_key(&t(4, 2)),
        "nothing beyond the boat today"
    );
    let w = at_sea(t(8, 2));
    let reach = reachable_today(&w, HeroId(1));
    assert_eq!(reach.get(&t(9, 2)), Some(&1500));
    assert!(!reach.contains_key(&t(10, 2)));
    assert!(
        reach.contains_key(&t(4, 2)),
        "open water within a day's sail"
    );
}

#[test]
fn a_walk_stops_at_the_boat_and_goes_on_tomorrow() {
    let mut w = with_boat(t(1, 2), t(3, 2));
    let events = walk(&mut w, 1, t(11, 2));
    assert_eq!(pos(&w, 1), t(3, 2));
    assert!(!events.contains(&AdventureEvent::OutOfMovement { hero: HeroId(1) }));
}

#[test]
fn a_boat_blocks_other_boats_and_heroes_at_sea_are_attacked_only_from_the_sea() {
    let mut w = at_sea(t(5, 2));
    w.objects.insert(t(7, 2), MapObject::Boat);
    assert!(path(&w, t(5, 2), t(7, 2), HeroId(1)).is_none());
    assert!(w.add_hero(hero(2, 1, t(9, 2))));
    w.current_player = PlayerId(1);
    assert!(path(&w, t(9, 2), t(5, 2), HeroId(2)).is_none());
}

#[test]
fn shore_guards_do_not_reach_onto_the_water() {
    let mut w = at_sea(t(3, 0));
    w.objects.insert(
        t(9, 1),
        MapObject::Guard {
            unit: UnitId::new("g"),
            count: 3,
        },
    );
    let events = walk(&mut w, 1, t(8, 1));
    assert_eq!(pos(&w, 1), t(8, 1), "sails past the guard");
    assert!(!events
        .iter()
        .any(|e| matches!(e, AdventureEvent::BattleRequested { .. })));
    w.hero_mut(HeroId(1)).unwrap().movement = 1500;
    let events = walk(&mut w, 1, t(9, 0));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AdventureEvent::BattleRequested { .. })),
        "landing in its zone is fought"
    );
}
