mod common;
use common::*;
use realm_adventure::*;
use realm_core::*;

#[test]
fn movement_is_consumed_step_by_step_and_stops_when_spent() {
    let mut w = world(30, 1);
    assert!(w.add_hero(Hero {
        movement: 350,
        ..hero(1, 0, t(0, 0))
    }));
    let events = walk(&mut w, 1, t(10, 0));
    assert_eq!(pos(&w, 1), t(3, 0));
    assert_eq!(movement(&w, 1), 50);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, AdventureEvent::Moved { .. }))
            .count(),
        3
    );
    assert_eq!(
        events.last(),
        Some(&AdventureEvent::OutOfMovement { hero: HeroId(1) })
    );
}

#[test]
fn pile_and_chest_are_collected_and_stop_the_walk() {
    let mut w = world(10, 1);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(
        t(2, 0),
        MapObject::Pile {
            kind: ResourceKind::Stone,
            amount: 4,
        },
    );
    w.objects.insert(t(4, 0), MapObject::Chest { gold: 700 });
    // A path laid across the pile stops on it.
    let long = Path {
        tiles: (1..=6).map(|x| t(x, 0)).collect(),
        total_cost: 600,
    };
    let events = w.move_hero(HeroId(1), &long);
    assert_eq!(pos(&w, 1), t(2, 0));
    assert_eq!(movement(&w, 1), 1300);
    assert!(events.contains(&AdventureEvent::PileCollected {
        player: PlayerId(0),
        kind: ResourceKind::Stone,
        amount: 4
    }));
    walk(&mut w, 1, t(4, 0));
    assert!(w.objects.is_empty());
    assert_eq!(w.players[0].resources.stone, 4);
    assert_eq!(w.players[0].resources.gold, 700);
}

#[test]
fn mine_is_flagged_and_shrine_applies_once_per_hero() {
    let mut w = world(10, 2);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(
        t(1, 0),
        MapObject::Mine {
            kind: ResourceKind::Timber,
            owner: None,
        },
    );
    w.objects.insert(
        t(3, 0),
        MapObject::Shrine {
            attribute: AttributeKind::Arcana,
            amount: 2,
        },
    );
    walk(&mut w, 1, t(1, 0));
    assert_eq!(
        w.objects[&t(1, 0)],
        MapObject::Mine {
            kind: ResourceKind::Timber,
            owner: Some(PlayerId(0))
        }
    );
    walk(&mut w, 1, t(3, 0));
    assert_eq!(w.hero(HeroId(1)).unwrap().attributes.arcana, 2);
    walk(&mut w, 1, t(4, 0));
    let again = walk(&mut w, 1, t(3, 0));
    assert_eq!(w.hero(HeroId(1)).unwrap().attributes.arcana, 2);
    assert!(again.contains(&AdventureEvent::ShrineAlreadyVisited {
        hero: HeroId(1),
        tile: t(3, 0)
    }));
}

#[test]
fn guard_zone_requests_battle_and_removal_opens_the_way() {
    let mut w = world(10, 1);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(
        t(4, 0),
        MapObject::Guard {
            unit: UnitId::new("u"),
            count: 3,
        },
    );
    let events = walk(&mut w, 1, t(4, 0));
    assert_eq!(pos(&w, 1), t(3, 0));
    let battle = AdventureEvent::BattleRequested {
        attacker: HeroId(1),
        tile: t(4, 0),
        foe: Foe::Guard,
    };
    assert_eq!(events.last(), Some(&battle));
    // Attacking from inside the zone does not move the hero.
    assert_eq!(walk(&mut w, 1, t(4, 0)).last(), Some(&battle));
    assert_eq!(pos(&w, 1), t(3, 0));
    assert!(w.remove_guard(t(4, 0)));
    walk(&mut w, 1, t(6, 0));
    assert_eq!(pos(&w, 1), t(6, 0));
}

#[test]
fn guarded_treasure_is_not_collected_before_the_battle() {
    let mut w = world(10, 2);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(t(3, 0), MapObject::Chest { gold: 5 });
    w.objects.insert(
        t(4, 1),
        MapObject::Guard {
            unit: UnitId::new("u"),
            count: 3,
        },
    );
    let events = walk(&mut w, 1, t(3, 0));
    assert!(matches!(
        events.last(),
        Some(AdventureEvent::BattleRequested {
            foe: Foe::Guard,
            ..
        })
    ));
    assert_eq!(pos(&w, 1), t(2, 0));
    assert_eq!(w.players[0].resources.gold, 0);
    w.remove_guard(t(4, 1));
    walk(&mut w, 1, t(3, 0));
    assert_eq!(w.players[0].resources.gold, 5);
}

#[test]
fn enemy_hero_means_battle_friendly_hero_blocks() {
    let mut w = world(10, 1);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    assert!(w.add_hero(hero(2, 1, t(3, 0))));
    let events = walk(&mut w, 1, t(3, 0));
    assert_eq!(pos(&w, 1), t(2, 0));
    assert_eq!(movement(&w, 1), 1200);
    assert_eq!(
        events.last(),
        Some(&AdventureEvent::BattleRequested {
            attacker: HeroId(1),
            tile: t(3, 0),
            foe: Foe::Hero(HeroId(2))
        })
    );
    assert!(w.remove_hero(HeroId(2)).is_some());
    assert!(w.add_hero(hero(3, 0, t(3, 0))));
    let events = walk(&mut w, 1, t(3, 0));
    assert_eq!(
        events,
        vec![AdventureEvent::Blocked {
            hero: HeroId(1),
            tile: t(3, 0)
        }]
    );
}

#[test]
fn town_entry_and_portal_travel() {
    let mut w = world(20, 3);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    w.objects.insert(t(2, 0), MapObject::Town(TownId(9)));
    w.objects
        .insert(t(4, 0), MapObject::Portal { to: t(15, 2) });
    w.objects
        .insert(t(15, 2), MapObject::Portal { to: t(4, 0) });
    let events = walk(&mut w, 1, t(2, 0));
    assert_eq!(
        events.last(),
        Some(&AdventureEvent::EnterTown {
            hero: HeroId(1),
            town: TownId(9)
        })
    );
    let events = walk(&mut w, 1, t(4, 0));
    assert_eq!(pos(&w, 1), t(15, 2));
    assert!(events.contains(&AdventureEvent::Teleported {
        hero: HeroId(1),
        from: t(4, 0),
        to: t(15, 2)
    }));
    assert!(w.visible(PlayerId(0), t(19, 2)));
}

#[test]
fn illegal_moves_are_rejected() {
    let mut w = world(10, 1);
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    assert!(w.add_hero(hero(2, 1, t(8, 0))));
    let jump = Path {
        tiles: vec![t(5, 0)],
        total_cost: 0,
    };
    assert_eq!(
        w.move_hero(HeroId(1), &jump),
        vec![AdventureEvent::Blocked {
            hero: HeroId(1),
            tile: t(5, 0)
        }]
    );
    let step = Path {
        tiles: vec![t(7, 0)],
        total_cost: 100,
    };
    assert!(
        w.move_hero(HeroId(2), &step).is_empty(),
        "not this player's turn"
    );
    assert_eq!(pos(&w, 2), t(8, 0));
    assert!(!w.add_hero(hero(1, 0, t(5, 0))), "duplicate id");
    assert!(!w.add_hero(hero(3, 0, t(8, 0))), "occupied");
    assert!(!w.add_hero(hero(3, 0, t(99, 0))), "off map");
}
