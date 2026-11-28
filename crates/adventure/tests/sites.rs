//! The map's sites and relics: where the generator lays them and what visiting them does.

mod common;

use realm_adventure::*;
use realm_core::*;

fn units() -> Vec<UnitId> {
    (0..14).map(|i| UnitId::new(format!("test.u{i}"))).collect()
}

fn relic_pool() -> Vec<(ArtifactId, u8)> {
    (0..12)
        .map(|i| (ArtifactId::new(format!("relic{i}")), 1 + (i % 3) as u8))
        .collect()
}

fn gen(size: u32, players: u8, seed: u64) -> GeneratedMap {
    let params = MapParams {
        width: size,
        height: size,
        players,
        seed,
    };
    generate_with_relics(params, &units(), &relic_pool()).expect("generate")
}

fn count(g: &GeneratedMap, f: fn(&MapObject) -> bool) -> usize {
    g.objects.values().filter(|o| f(o)).count()
}

#[test]
fn every_map_size_has_every_site_and_relics() {
    for (size, players) in [
        (36, 2),
        (36, 4),
        (72, 2),
        (72, 6),
        (108, 2),
        (108, 8),
        (144, 3),
    ] {
        for seed in [1, 2, 3] {
            let g = gen(size, players, seed);
            let what = format!("{size} tiles, {players} players, seed {seed}");
            assert!(
                count(&g, |o| matches!(o, MapObject::Lair { .. })) >= 1,
                "lair on {what}"
            );
            assert!(
                count(&g, |o| matches!(o, MapObject::TradingPost)) >= 1,
                "trading post on {what}"
            );
            assert!(
                count(&g, |o| matches!(o, MapObject::Observatory { .. })) >= 1,
                "observatory on {what}"
            );
            assert!(
                count(&g, |o| matches!(o, MapObject::Wellspring { .. })) >= 1,
                "wellspring on {what}"
            );
            let relics: Vec<&ArtifactId> = g
                .objects
                .values()
                .filter_map(|o| match o {
                    MapObject::Relic { artifact } => Some(artifact),
                    _ => None,
                })
                .collect();
            assert!(!relics.is_empty(), "relic on {what}");
            let mut unique = relics.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(
                unique.len(),
                relics.len(),
                "each relic is a different artifact on {what}"
            );
        }
    }
}

#[test]
fn larger_maps_have_more_sites() {
    let lairs = |g: &GeneratedMap| count(g, |o| matches!(o, MapObject::Lair { .. }));
    assert!(lairs(&gen(108, 2, 5)) > lairs(&gen(36, 2, 5)));
}

#[test]
fn lairs_house_weak_creatures_and_rare_relics_are_guarded() {
    let pool = units();
    for seed in 1..6 {
        let g = gen(72, 2, seed);
        for (&at, object) in &g.objects {
            match object {
                MapObject::Lair {
                    unit,
                    available,
                    owner,
                } => {
                    let rank = pool.iter().position(|u| u == unit).unwrap();
                    assert!(rank < pool.len() * 4 / 7, "tier 1 to 4");
                    assert_eq!((*available, *owner), (0, None));
                }
                MapObject::Relic { artifact } => {
                    let rarity = relic_pool()
                        .iter()
                        .find(|(id, _)| id == artifact)
                        .unwrap()
                        .1;
                    let guarded = at
                        .neighbors()
                        .iter()
                        .any(|n| matches!(g.objects.get(n), Some(MapObject::Guard { .. })));
                    if rarity > 1 {
                        assert!(guarded, "a rarer relic always has a guard");
                    }
                }
                _ => {}
            }
        }
    }
}

#[test]
fn without_a_relic_pool_no_relics_are_laid() {
    let g = generate(
        MapParams {
            width: 36,
            height: 36,
            players: 2,
            seed: 4,
        },
        &units(),
    )
    .unwrap();
    assert_eq!(count(&g, |o| matches!(o, MapObject::Relic { .. })), 0);
}

/// A bare world with heroes 0 and 1 of player 0, hero 2 of player 1, and `object` at (1, 0).
fn world_with(object: MapObject) -> (World, HeroId) {
    let mut w = common::world(20, 20);
    w.objects.insert(Tile::new(1, 0), object);
    for (id, owner, at) in [
        (0, 0, Tile::new(0, 0)),
        (1, 0, Tile::new(0, 2)),
        (2, 1, Tile::new(5, 5)),
    ] {
        let mut hero = common::hero(id, owner, at);
        hero.attributes.lore = 2;
        hero.focus = 3;
        hero.movement = 5000;
        assert!(w.add_hero(hero));
    }
    (w, HeroId(0))
}

fn visit(w: &mut World, hero: HeroId) -> Vec<AdventureEvent> {
    let from = w.hero(hero).unwrap().position;
    let to = Tile::new(1, 0);
    let walk = path(w, from, to, hero).expect("path");
    w.move_hero(hero, &walk)
}

/// Steps the hero off the site, back to where it started.
fn step_off(w: &mut World, hero: HeroId, to: Tile) {
    w.hero_mut(hero).unwrap().position = to;
}

#[test]
fn a_lair_is_flagged_by_its_visitor() {
    let unit = UnitId::new("u");
    let (mut w, hero) = world_with(MapObject::Lair {
        unit: unit.clone(),
        available: 4,
        owner: None,
    });
    let events = visit(&mut w, hero);
    assert!(events.contains(&AdventureEvent::LairVisited {
        hero,
        tile: Tile::new(1, 0),
        unit: unit.clone(),
        claimed: true
    }));
    assert_eq!(
        w.objects[&Tile::new(1, 0)],
        MapObject::Lair {
            unit: unit.clone(),
            available: 4,
            owner: Some(PlayerId(0))
        }
    );
    step_off(&mut w, hero, Tile::new(0, 0));
    let events = visit(&mut w, hero);
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::LairVisited { claimed: false, .. })));
    w.refresh_sites(|_| 3);
    assert!(matches!(
        w.objects[&Tile::new(1, 0)],
        MapObject::Lair { available: 7, .. }
    ));
}

#[test]
fn an_observatory_reveals_far_once_per_player() {
    let (mut w, hero) = world_with(MapObject::Observatory {
        seen_by: Vec::new(),
    });
    let far = Tile::new(1, OBSERVATORY_SIGHT - 1);
    assert!(!w.visible(PlayerId(0), far));
    let events = visit(&mut w, hero);
    assert!(events.contains(&AdventureEvent::ObservatoryUsed {
        player: PlayerId(0),
        tile: Tile::new(1, 0)
    }));
    assert!(w.visible(PlayerId(0), far));
    assert!(!w.visible(PlayerId(1), far));
    // A second hero of the same player gets nothing more.
    step_off(&mut w, hero, Tile::new(3, 3));
    let events = visit(&mut w, HeroId(1));
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::ObservatoryAlreadyUsed { .. })));
}

#[test]
fn a_wellspring_refills_focus_once_per_hero_each_week() {
    let (mut w, hero) = world_with(MapObject::Wellspring { drawn: Vec::new() });
    let events = visit(&mut w, hero);
    assert!(events.contains(&AdventureEvent::WellspringDrawn {
        hero,
        tile: Tile::new(1, 0),
        restored: 17
    }));
    assert_eq!(w.hero(hero).unwrap().focus, 20);
    w.hero_mut(hero).unwrap().focus = 0;
    step_off(&mut w, hero, Tile::new(0, 0));
    let events = visit(&mut w, hero);
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::WellspringDry { .. })));
    assert_eq!(w.hero(hero).unwrap().focus, 0);
    // Another hero may still drink.
    step_off(&mut w, hero, Tile::new(3, 3));
    let events = visit(&mut w, HeroId(1));
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::WellspringDrawn { .. })));
    w.refresh_sites(|_| 0);
    step_off(&mut w, HeroId(1), Tile::new(3, 4));
    step_off(&mut w, hero, Tile::new(0, 0));
    let events = visit(&mut w, hero);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AdventureEvent::WellspringDrawn { restored: 20, .. })),
        "a new week"
    );
}

#[test]
fn a_relic_is_lifted_off_the_map() {
    let artifact = ArtifactId::new("crown");
    let (mut w, hero) = world_with(MapObject::Relic {
        artifact: artifact.clone(),
    });
    let events = visit(&mut w, hero);
    assert!(events.contains(&AdventureEvent::RelicFound {
        hero,
        tile: Tile::new(1, 0),
        artifact
    }));
    assert!(!w.objects.contains_key(&Tile::new(1, 0)));
}

#[test]
fn a_trading_post_is_announced() {
    let (mut w, hero) = world_with(MapObject::TradingPost);
    let events = visit(&mut w, hero);
    assert!(events.contains(&AdventureEvent::TradingPostVisited {
        hero,
        tile: Tile::new(1, 0)
    }));
    assert_eq!(
        w.objects.get(&Tile::new(1, 0)),
        Some(&MapObject::TradingPost)
    );
}
