mod common;
use common::*;
use realm_adventure::*;
use realm_core::*;

#[test]
fn step_costs_follow_terrain_roads_and_diagonals() {
    let mut map = Map::filled(4, 4, Terrain::Grass);
    assert_eq!(map.step_cost(t(0, 0), t(1, 0)), Some(100));
    assert_eq!(map.step_cost(t(0, 0), t(1, 1)), Some(141));
    map.set_road(t(1, 0), true);
    map.set_road(t(1, 1), true);
    assert_eq!(map.step_cost(t(0, 0), t(1, 0)), Some(50));
    assert_eq!(map.step_cost(t(0, 0), t(1, 1)), Some(71));
    map.set_terrain(t(2, 2), Terrain::Water);
    map.set_terrain(t(3, 3), Terrain::Mountain);
    assert_eq!(map.step_cost(t(1, 1), t(2, 2)), None);
    assert_eq!(map.step_cost(t(2, 3), t(3, 3)), None);
    assert_eq!(map.step_cost(t(0, 0), t(-1, 0)), None);
    assert_eq!(map.step_cost(t(0, 0), t(2, 0)), None, "not adjacent");
}

#[test]
fn straight_and_diagonal_paths_are_optimal() {
    let mut w = world(8, 8);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    assert_eq!(
        path(&w, t(0, 0), t(5, 0), HeroId(1)).unwrap().total_cost,
        500
    );
    let diag = path(&w, t(0, 0), t(4, 4), HeroId(1)).unwrap();
    assert_eq!(diag.total_cost, 4 * 141);
    assert_eq!(diag.tiles, vec![t(1, 1), t(2, 2), t(3, 3), t(4, 4)]);
}

#[test]
fn path_detours_around_expensive_ground_and_follows_roads() {
    let mut w = world(7, 5);
    for x in 1..6 {
        w.map.set_terrain(t(x, 2), Terrain::Swamp);
        w.map.set_road(t(x, 1), true);
    }
    assert!(w.add_hero(hero(1, 0, t(0, 2))));
    let p = path(&w, t(0, 2), t(6, 2), HeroId(1)).unwrap();
    // diagonal onto road (71), four road steps (200), diagonal off onto grass (141)
    assert_eq!(p.total_cost, 71 + 4 * 50 + 141);
}

#[test]
fn walls_force_detour_or_no_path() {
    let mut w = world(5, 5);
    for y in 0..4 {
        w.map.set_terrain(t(2, y), Terrain::Mountain);
    }
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    let p = path(&w, t(0, 0), t(4, 0), HeroId(1)).unwrap();
    assert!(p.tiles.contains(&t(2, 4)));
    w.map.set_terrain(t(2, 4), Terrain::Water);
    assert!(path(&w, t(0, 0), t(4, 0), HeroId(1)).is_none());
    assert!(path(&w, t(0, 0), t(2, 4), HeroId(1)).is_none());
    assert!(path(&w, t(0, 0), t(9, 9), HeroId(1)).is_none());
}

#[test]
fn objects_and_heroes_block_except_as_destination() {
    let mut w = world(5, 1);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(t(2, 0), MapObject::Chest { gold: 10 });
    assert!(path(&w, t(0, 0), t(4, 0), HeroId(1)).is_none());
    assert_eq!(
        path(&w, t(0, 0), t(2, 0), HeroId(1)).unwrap().total_cost,
        200
    );
    w.objects.clear();
    assert!(w.add_hero(hero(2, 1, t(2, 0))));
    assert!(path(&w, t(0, 0), t(4, 0), HeroId(1)).is_none());
    assert!(path(&w, t(0, 0), t(2, 0), HeroId(1)).is_some());
}

#[test]
fn guard_zone_is_avoided_unless_targeted() {
    let mut w = world(7, 5);
    w.objects.insert(
        t(3, 0),
        MapObject::Guard {
            unit: UnitId::new("u"),
            count: 5,
        },
    );
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    let around = path(&w, t(0, 0), t(6, 0), HeroId(1)).unwrap();
    assert!(around.tiles.iter().all(|s| (s.x - 3).abs() > 1 || s.y > 1));
    assert_eq!(
        path(&w, t(0, 0), t(3, 0), HeroId(1)).unwrap().total_cost,
        300
    );
    assert!(path(&w, t(0, 0), t(2, 0), HeroId(1)).is_some());
}

#[test]
fn reachable_today_respects_movement_and_blocking() {
    let mut w = world(10, 1);
    assert!(w.add_hero(Hero {
        movement: 350,
        ..hero(1, 0, t(0, 0))
    }));
    let r = reachable_today(&w, HeroId(1));
    assert_eq!(r.get(&t(3, 0)), Some(&300));
    assert!(!r.contains_key(&t(4, 0)));
    assert!(!r.contains_key(&t(0, 0)));
    w.objects.insert(t(2, 0), MapObject::Chest { gold: 1 });
    let r = reachable_today(&w, HeroId(1));
    assert!(r.contains_key(&t(2, 0)));
    assert!(!r.contains_key(&t(3, 0)));
}
