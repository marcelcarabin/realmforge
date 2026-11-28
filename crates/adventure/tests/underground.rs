mod common;
use common::*;
use realm_adventure::*;
use realm_core::*;
use std::collections::{HashSet, VecDeque};

const UP: Tile = Tile::new(5, 5);

/// The tile below the surface spot (`x`, `y`) on [`delve`]'s map.
fn deep(x: i32, y: i32) -> Tile {
    t(x, y + 13)
}

/// A 12x12 meadow over a 12x12 open cavern, joined by one Deepway at (5, 5).
fn delve() -> World {
    let mut w = world(12, 12);
    w.map.add_underground();
    for y in 0..12 {
        for x in 0..12 {
            w.map.set_terrain(deep(x, y), Terrain::CaveFloor);
        }
    }
    let down = deep(5, 5);
    w.objects.insert(UP, MapObject::Deepway { to: down });
    w.objects.insert(down, MapObject::Deepway { to: UP });
    World::new(w.map, w.objects, vec![player(0), player(1)])
}

#[test]
fn the_underground_lies_beneath_a_row_of_rock() {
    let w = delve();
    assert_eq!(
        (w.map.layers(), w.map.floor_height(), w.map.height),
        (2, 12, 25)
    );
    assert_eq!(w.map.layer_of(t(3, 11)), SURFACE);
    assert_eq!(w.map.layer_of(deep(3, 0)), UNDERGROUND);
    assert_eq!(w.map.on_layer(t(3, 4), UNDERGROUND), deep(3, 4));
    assert_eq!(w.map.local(deep(3, 4)), t(3, 4));
    assert!((0..12).all(|x| w.map.terrain(t(x, 12)) == Some(Terrain::Rock)));
    assert_eq!(w.map.playable_tiles(), 288);
    assert_eq!(world(12, 12).map.layers(), 1);
}

#[test]
fn walking_onto_a_deepway_leads_down_and_back_up() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    let events = walk(&mut w, 1, UP);
    assert_eq!(pos(&w, 1), deep(5, 5));
    assert!(events.contains(&AdventureEvent::Teleported {
        hero: HeroId(1),
        from: UP,
        to: deep(5, 5)
    }));
    // Two steps; coming through costs nothing more.
    assert_eq!(movement(&w, 1), 1500 - 200);

    // Step off and back on to climb again.
    walk(&mut w, 1, deep(4, 5));
    walk(&mut w, 1, deep(5, 5));
    assert_eq!(pos(&w, 1), UP);
    assert_eq!(movement(&w, 1), 1500 - 400);
}

#[test]
fn a_path_runs_through_a_deepway_to_the_far_side() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    let to = deep(8, 5);
    let found = path(&w, t(3, 5), to, HeroId(1)).expect("a way below");
    assert_eq!(
        found.tiles,
        vec![t(4, 5), UP, deep(5, 5), deep(6, 5), deep(7, 5), to]
    );
    assert_eq!(found.total_cost, 500);
    assert_eq!(w.map.steps_today(t(3, 5), &found.tiles, 500), 6);
    // With movement for two steps the hero gets through, and stands at the far mouth.
    assert_eq!(w.map.steps_today(t(3, 5), &found.tiles, 200), 3);
    walk(&mut w, 1, to);
    assert_eq!(pos(&w, 1), to);
    assert_eq!(movement(&w, 1), 1000);
    // And the way back.
    walk(&mut w, 1, t(2, 5));
    assert_eq!(pos(&w, 1), t(2, 5));
}

#[test]
fn either_mouth_may_be_aimed_at_and_costs_agree_with_paths() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(2, 2))));
    let near = path(&w, t(2, 2), UP, HeroId(1)).expect("the near mouth");
    let far = path(&w, t(2, 2), deep(5, 5), HeroId(1)).expect("the far mouth");
    assert_eq!(near, far);
    assert_eq!(near.tiles.last(), Some(&deep(5, 5)));
    let costs = travel_costs(&w, HeroId(1));
    for to in [UP, deep(5, 5), deep(0, 0), deep(11, 11), t(9, 9)] {
        let p = path(&w, t(2, 2), to, HeroId(1)).expect("path");
        assert_eq!(costs.get(&to), Some(&p.total_cost), "{to:?}");
    }
    let today = reachable_today(&w, HeroId(1));
    assert!(today.contains_key(&UP) && today.contains_key(&deep(7, 7)));
}

#[test]
fn from_one_mouth_the_other_is_a_walk_off_and_back_on() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    walk(&mut w, 1, UP);
    let here = deep(5, 5);
    let stay = path(&w, here, here, HeroId(1)).expect("nowhere to go");
    assert!(stay.tiles.is_empty());
    let back = path(&w, here, UP, HeroId(1)).expect("back up");
    assert_eq!(back.tiles.len(), 3);
    assert_eq!(back.tiles[1..], [here, UP]);
}

#[test]
fn a_friend_at_the_far_mouth_bars_the_way_and_a_foe_is_attacked() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    assert!(w.add_hero(hero(2, 0, deep(5, 5))));
    assert!(path(&w, t(3, 5), UP, HeroId(1)).is_none());
    assert!(path(&w, t(3, 5), deep(9, 9), HeroId(1)).is_none());

    w.remove_hero(HeroId(2));
    assert!(w.add_hero(hero(3, 1, deep(5, 5))));
    let events = walk(&mut w, 1, UP);
    assert!(events.contains(&AdventureEvent::BattleRequested {
        attacker: HeroId(1),
        tile: deep(5, 5),
        foe: Foe::Hero(HeroId(3)),
    }));
    // No walk is planned on past a foe holding the far mouth.
    assert!(path(&w, pos(&w, 1), deep(9, 9), HeroId(1)).is_none());
}

#[test]
fn a_guard_by_the_far_mouth_attacks_on_arrival() {
    let mut w = delve();
    let guard = deep(6, 6);
    w.objects.insert(
        guard,
        MapObject::Guard {
            unit: UnitId::new("test.g"),
            count: 3,
        },
    );
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    assert!(path(&w, t(3, 5), deep(9, 5), HeroId(1)).is_none_or(|p| !p.tiles.contains(&UP)));
    let events = walk(&mut w, 1, UP);
    assert!(events.contains(&AdventureEvent::BattleRequested {
        attacker: HeroId(1),
        tile: guard,
        foe: Foe::Guard
    }));
    assert_eq!(pos(&w, 1), deep(5, 5));
}

#[test]
fn each_layer_has_its_own_fog() {
    let mut w = delve();
    // Sight at the bottom edge of the surface stops at the rock.
    assert!(w.add_hero(hero(1, 0, t(5, 11))));
    assert!(w.visible(PlayerId(0), t(5, 8)));
    assert!((0..12).all(|x| (0..12).all(|y| !w.visible(PlayerId(0), deep(x, y)))));
    walk(&mut w, 1, UP);
    assert!(w.visible(PlayerId(0), deep(5, 8)));
    assert!(!w.visible(PlayerId(1), deep(5, 8)));
    // Nothing above was uncovered from below.
    assert!(!w.visible(PlayerId(0), t(0, 0)));
}

#[test]
fn a_two_layer_world_survives_saving_and_old_maps_have_one_layer() {
    let mut w = delve();
    assert!(w.add_hero(hero(1, 0, t(3, 5))));
    walk(&mut w, 1, deep(8, 5));
    let json = serde_json::to_string(&w).expect("save");
    let loaded: World = serde_json::from_str(&json).expect("load");
    assert_eq!(loaded, w);

    let mut old = serde_json::to_value(world(12, 12)).expect("value");
    old["map"]
        .as_object_mut()
        .expect("map")
        .remove("floor_rows");
    let old: World = serde_json::from_value(old).expect("an old save loads");
    assert_eq!(old.map.layers(), 1);
}

// --- Generation ------------------------------------------------------------------------------

fn pool() -> Vec<UnitId> {
    (0..21)
        .map(|i| UnitId::new(format!("test.u{i:02}")))
        .collect()
}

fn relics() -> Vec<(ArtifactId, u8)> {
    (0..16)
        .map(|i| (ArtifactId::new(format!("r{i}")), 1 + i % 3))
        .collect()
}

fn gen(size: u32, players: u8, seed: u64) -> GeneratedMap {
    let params = MapParams {
        width: size,
        height: size,
        players,
        seed,
    };
    generate_with_underground(params, &pool(), &relics())
        .unwrap_or_else(|e| panic!("{size} / {players}p / seed {seed}: {e}"))
}

/// Tiles walkable from `from` with every guard beaten.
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

#[test]
fn the_underground_is_one_warren_joined_to_the_surface_by_deepways() {
    let mut most = 0;
    for (size, players) in [(36, 2), (72, 2), (72, 4), (72, 8), (108, 4), (108, 8)] {
        for seed in 0..4 {
            let g = gen(size, players, seed);
            let name = format!("{size} / {players}p / seed {seed}");
            assert_eq!((g.map.layers(), g.map.floor_height()), (2, size), "{name}");
            let mouths: Vec<(Tile, Tile)> = g
                .objects
                .iter()
                .filter_map(|(&at, o)| match o {
                    MapObject::Deepway { to } => Some((at, *to)),
                    _ => None,
                })
                .collect();
            let ups: Vec<(Tile, Tile)> = mouths
                .iter()
                .copied()
                .filter(|m| g.map.layer_of(m.0) == SURFACE)
                .collect();
            assert!((2..=4).contains(&ups.len()), "{name}: {} gates", ups.len());
            most = most.max(ups.len());
            assert_eq!(mouths.len(), 2 * ups.len(), "{name}");
            let surface = flood(&g, g.start_tiles[0]);
            for &(up, down) in &ups {
                assert_eq!(g.map.layer_of(down), UNDERGROUND, "{name}");
                assert_eq!(g.map.local(down), up, "{name}");
                assert_eq!(g.objects.get(&down), Some(&MapObject::Deepway { to: up }));
                assert!(g.map.passable(up) && g.map.passable(down), "{name}");
                assert!(
                    up.neighbors().iter().any(|n| surface.contains(n)),
                    "{name}: surface mouth {up:?} out of reach"
                );
            }

            // From the first arrival, everything below can be walked to.
            let first = ups[0].1;
            let below = flood(&g, first);
            let mut open = 0;
            for y in g.map.layer_rows(UNDERGROUND) {
                for x in 0..size as i32 {
                    let at = t(x, y);
                    let terrain = g.map.terrain(at).expect("on map");
                    assert!(
                        matches!(
                            terrain,
                            Terrain::Rock | Terrain::CaveFloor | Terrain::Fungus
                        ),
                        "{name}: {terrain:?} below"
                    );
                    assert!(!g.map.has_road(at));
                    open += usize::from(g.map.passable(at));
                }
            }
            assert!(
                open * 100 / (size * size) as usize >= 12,
                "{name}: only {open} open"
            );
            let mut rare = HashSet::new();
            let mut treasure = 0;
            for (&at, object) in &g.objects {
                if g.map.layer_of(at) != UNDERGROUND {
                    continue;
                }
                assert!(g.map.passable(at), "{name}: {object:?} in rock");
                assert!(
                    at == first || at.neighbors().iter().any(|n| below.contains(n)),
                    "{name}: {object:?} at {at:?} sealed off"
                );
                match object {
                    MapObject::Mine { kind, .. } => {
                        rare.insert(*kind);
                        assert!(
                            at.neighbors()
                                .iter()
                                .any(|n| matches!(g.objects.get(n), Some(MapObject::Guard { .. }))),
                            "{name}: unguarded mine below"
                        );
                    }
                    MapObject::Chest { .. } | MapObject::Pile { .. } => treasure += 1,
                    MapObject::Guard { .. } => {
                        for &(_, down) in &ups {
                            let d = (at.x - down.x).abs().max((at.y - down.y).abs());
                            assert!(d >= 2, "{name}: guard watches a mouth");
                        }
                    }
                    _ => {}
                }
            }
            for kind in [
                ResourceKind::Aether,
                ResourceKind::Glimmer,
                ResourceKind::Brimsalt,
                ResourceKind::Gold,
            ] {
                assert!(rare.contains(&kind), "{name}: no {kind:?} mine below");
            }
            assert!(treasure >= 3, "{name}: {treasure} treasures");
        }
    }
    assert!(most >= 3, "larger maps get more ways down");
}

#[test]
fn the_same_seed_digs_the_same_underground() {
    assert_eq!(gen(72, 4, 5), gen(72, 4, 5));
    assert_ne!(gen(72, 4, 5).map, gen(72, 4, 6).map);
}

#[test]
fn walks_across_generated_layers_cost_what_the_search_says() {
    for seed in 0..3 {
        let g = gen(36, 2, seed);
        let mut w = World::new(g.map.clone(), g.objects.clone(), vec![player(0)]);
        assert!(w.add_hero(Hero {
            movement: i32::MAX,
            ..hero(1, 0, g.start_tiles[0])
        }));
        let reachable = reachable_today(&w, HeroId(1));
        let costs = travel_costs(&w, HeroId(1));
        let below = reachable
            .keys()
            .filter(|&&at| g.map.layer_of(at) == UNDERGROUND)
            .count();
        assert!(below > 30, "seed {seed}: only {below} below");
        for (&to, &cost) in &reachable {
            let found = path(&w, g.start_tiles[0], to, HeroId(1)).expect("a path");
            assert_eq!(found.total_cost, cost, "seed {seed} to {to:?}");
            assert_eq!(costs.get(&to), Some(&cost), "seed {seed} to {to:?}");
        }
    }
}
