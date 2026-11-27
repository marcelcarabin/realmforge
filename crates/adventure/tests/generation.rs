mod common;
use realm_adventure::*;
use realm_core::*;
use std::collections::{HashSet, VecDeque};

fn pool() -> Vec<UnitId> {
    (0..6).map(|i| UnitId::new(format!("test.u{i}"))).collect()
}

fn gen(size: u32, players: u8, seed: u64) -> GeneratedMap {
    generate(
        MapParams {
            width: size,
            height: size,
            players,
            seed,
        },
        &pool(),
    )
    .expect("generate")
}

fn dist(a: Tile, b: Tile) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// Tiles walkable from `from`: land, with only guards allowed to stand in the way.
fn flood(g: &GeneratedMap, from: Tile) -> HashSet<Tile> {
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        for n in at.neighbors() {
            let open = matches!(g.objects.get(&n), None | Some(MapObject::Guard { .. }));
            if g.map.passable(n) && open && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    seen
}

fn check(g: &GeneratedMap, players: usize) {
    assert_eq!(g.start_tiles.len(), players);
    assert_eq!(g.town_tiles.len(), players);
    let land = flood(g, g.start_tiles[0]);
    for (i, (&start, &town)) in g.start_tiles.iter().zip(&g.town_tiles).enumerate() {
        assert_eq!(
            g.objects.get(&town),
            Some(&MapObject::Town(TownId(i as u32)))
        );
        assert_eq!(dist(start, town), 1);
        assert!(!g.objects.contains_key(&start) && g.map.passable(start));
        assert!(land.contains(&start), "start {i} unreachable");
        for kind in [ResourceKind::Timber, ResourceKind::Stone] {
            assert!(
                g.objects.iter().any(
                    |(&at, o)| matches!(o, MapObject::Mine { kind: k, owner: None } if *k == kind)
                        && dist(at, town) <= 7
                ),
                "player {i} lacks a nearby {kind:?} mine"
            );
        }
    }
    let rare = [
        ResourceKind::Aether,
        ResourceKind::Glimmer,
        ResourceKind::Brimsalt,
    ];
    for kind in rare {
        assert!(g
            .objects
            .values()
            .any(|o| matches!(o, MapObject::Mine { kind: k, .. } if *k == kind)));
    }
    let mut guards = 0;
    for (&at, object) in &g.objects {
        assert!(g.map.passable(at), "object on impassable ground at {at:?}");
        assert!(
            at.neighbors().iter().any(|n| land.contains(n)),
            "{object:?} at {at:?} sealed off"
        );
        match object {
            MapObject::Mine { kind, .. } if rare.contains(kind) => {
                assert!(
                    g.town_tiles.iter().all(|&town| dist(at, town) > 7),
                    "rare mine too close"
                );
                assert!(at
                    .neighbors()
                    .iter()
                    .any(|n| matches!(g.objects.get(n), Some(MapObject::Guard { .. }))));
            }
            MapObject::Guard { unit, count } => {
                guards += 1;
                assert!(*count > 0 && pool().contains(unit));
                assert!(g
                    .town_tiles
                    .iter()
                    .chain(&g.start_tiles)
                    .all(|&s| dist(at, s) > 1));
            }
            MapObject::Portal { to } => {
                assert_eq!(g.objects.get(to), Some(&MapObject::Portal { to: at }));
            }
            _ => {}
        }
    }
    assert!(guards >= players);
    for want in [
        |o: &MapObject| matches!(o, MapObject::Pile { .. }),
        |o: &MapObject| matches!(o, MapObject::Chest { .. }),
        |o: &MapObject| matches!(o, MapObject::Shrine { .. }),
    ] {
        assert!(g.objects.values().any(want));
    }
}

#[test]
fn same_seed_same_map_different_seed_differs() {
    assert_eq!(gen(72, 4, 11), gen(72, 4, 11));
    assert_ne!(gen(72, 4, 11).map, gen(72, 4, 12).map);
}

#[test]
fn all_sizes_meet_the_requirements() {
    for (size, players) in [(36, 2), (36, 4), (72, 2), (72, 6), (108, 4), (108, 8)] {
        for seed in 0..6 {
            check(&gen(size, players, seed), players as usize);
        }
    }
}

#[test]
fn many_seeds_generate_on_the_small_size() {
    for seed in 0..200 {
        check(&gen(36, 4, seed), 4);
    }
}

#[test]
fn near_mines_are_reachable_without_fighting() {
    for seed in 0..10 {
        let g = gen(72, 4, seed);
        let mut w = World::new(
            g.map.clone(),
            g.objects.clone(),
            (0..4).map(common::player).collect(),
        );
        assert!(w.add_hero(common::hero(1, 0, g.start_tiles[0])));
        let near = g.objects.iter().filter(|(&at, o)| {
            matches!(
                o,
                MapObject::Mine {
                    kind: ResourceKind::Timber | ResourceKind::Stone,
                    ..
                }
            ) && dist(at, g.town_tiles[0]) <= 7
        });
        for (&mine, _) in near {
            let p = path(&w, g.start_tiles[0], mine, HeroId(1)).expect("path to near mine");
            let guarded = p.tiles.iter().any(|s| {
                s.neighbors()
                    .iter()
                    .any(|n| matches!(g.objects.get(n), Some(MapObject::Guard { .. })))
            });
            assert!(!guarded);
        }
    }
}

#[test]
fn bad_parameters_are_errors() {
    let p = MapParams {
        width: 36,
        height: 36,
        players: 2,
        seed: 1,
    };
    assert_eq!(generate(p, &[]).err(), Some(GenerateError::EmptyUnitPool));
    assert_eq!(
        generate(MapParams { players: 0, ..p }, &pool()).err(),
        Some(GenerateError::BadPlayerCount)
    );
    assert_eq!(
        generate(MapParams { players: 9, ..p }, &pool()).err(),
        Some(GenerateError::BadPlayerCount)
    );
    assert_eq!(
        generate(MapParams { width: 10, ..p }, &pool()).err(),
        Some(GenerateError::BadSize)
    );
}

#[test]
fn a_star_matches_exhaustive_search_on_generated_maps() {
    for seed in 0..3 {
        let g = gen(36, 2, seed);
        let mut w = World::new(g.map, g.objects, vec![common::player(0)]);
        assert!(w.add_hero(Hero {
            movement: i32::MAX,
            ..common::hero(1, 0, g.start_tiles[0])
        }));
        let reachable = reachable_today(&w, HeroId(1));
        assert!(reachable.len() > 100);
        for (&to, &cost) in &reachable {
            let found =
                path(&w, g.start_tiles[0], to, HeroId(1)).expect("reachable tile has a path");
            assert_eq!(found.total_cost, cost, "seed {seed} to {to:?}");
        }
    }
}

#[test]
fn extreme_player_counts_generate() {
    for seed in 0..40 {
        check_basic(36, 8, seed);
        check_basic(36, 1, seed);
    }
}

fn check_basic(size: u32, players: u8, seed: u64) {
    let g = generate(
        MapParams {
            width: size,
            height: size,
            players,
            seed,
        },
        &pool()[..1],
    );
    let g = g.unwrap_or_else(|e| panic!("{size} / {players} players / seed {seed}: {e}"));
    assert_eq!(g.town_tiles.len(), usize::from(players));
}
