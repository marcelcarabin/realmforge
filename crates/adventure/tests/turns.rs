mod common;
use common::*;
use realm_adventure::*;
use realm_core::*;

fn no_towns(_: TownId) -> Option<PlayerId> {
    None
}

fn three_players() -> World {
    let mut w = World::new(
        Map::filled(40, 40, Terrain::Grass),
        Default::default(),
        vec![player(0), player(1), player(2)],
    );
    assert!(w.add_hero(hero(1, 0, t(0, 0))));
    assert!(w.add_hero(hero(2, 1, t(20, 20))));
    assert!(w.add_hero(hero(3, 2, t(39, 39))));
    w
}

#[test]
fn turns_rotate_and_week_rolls_over() {
    let mut w = three_players();
    assert_eq!(w.current_player, PlayerId(0));
    w.end_turn(no_towns);
    assert_eq!((w.current_player, w.date.day), (PlayerId(1), 1));
    w.end_turn(no_towns);
    let events = w.end_turn(no_towns);
    assert_eq!((w.current_player, w.date.day), (PlayerId(0), 2));
    assert!(events.contains(&AdventureEvent::DayStarted {
        date: Date { day: 2 }
    }));
    let mut weeks = 0;
    for _ in 0..18 {
        weeks += w
            .end_turn(no_towns)
            .iter()
            .filter(|e| matches!(e, AdventureEvent::WeekStarted { week: 2 }))
            .count();
    }
    assert_eq!((w.date.day, w.date.week(), weeks), (8, 2, 1));
}

#[test]
fn movement_resets_at_turn_start_with_level_bonus() {
    let mut w = three_players();
    w.heroes[1].movement = 3;
    w.heroes[1].level = 4;
    w.end_turn(no_towns);
    assert_eq!(movement(&w, 2), 1500 + 3 * 20);
    assert_eq!(
        daily_movement(&Hero {
            level: 99,
            ..hero(9, 0, t(1, 1))
        }),
        1700
    );
}

#[test]
fn mines_pay_owners_once_per_day() {
    let mut w = three_players();
    w.objects.insert(
        t(5, 5),
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: Some(PlayerId(1)),
        },
    );
    w.objects.insert(
        t(6, 9),
        MapObject::Mine {
            kind: ResourceKind::Timber,
            owner: Some(PlayerId(1)),
        },
    );
    w.objects.insert(
        t(9, 9),
        MapObject::Mine {
            kind: ResourceKind::Aether,
            owner: None,
        },
    );
    w.end_turn(no_towns);
    w.end_turn(no_towns);
    assert_eq!(w.players[1].resources, Resources::default());
    let events = w.end_turn(no_towns);
    let income = Resources {
        gold: daily_income(ResourceKind::Gold),
        timber: daily_income(ResourceKind::Timber),
        ..Default::default()
    };
    assert_eq!(w.players[1].resources, income);
    assert!(events.contains(&AdventureEvent::Income {
        player: PlayerId(1),
        resources: income
    }));
    assert_eq!(w.players[0].resources, Resources::default());
}

#[test]
fn players_without_heroes_or_towns_are_defeated_and_skipped() {
    let mut w = three_players();
    w.objects.insert(
        t(5, 5),
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: Some(PlayerId(1)),
        },
    );
    w.remove_hero(HeroId(2));
    w.remove_hero(HeroId(3));
    w.objects.insert(t(30, 5), MapObject::Town(TownId(0)));
    let owner = |id: TownId| (id == TownId(0)).then_some(PlayerId(2));
    let events = w.end_turn(owner);
    assert!(events.contains(&AdventureEvent::PlayerDefeated {
        player: PlayerId(1)
    }));
    assert!(w.players[1].defeated && !w.players[2].defeated);
    assert_eq!(w.current_player, PlayerId(2));
    assert_eq!(
        w.objects[&t(5, 5)],
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: None
        }
    );
    w.end_turn(owner);
    assert_eq!((w.current_player, w.date.day), (PlayerId(0), 2));
}

#[test]
fn fog_reveals_around_heroes_and_owned_towns() {
    let mut w = world(40, 40);
    assert!(!w.visible(PlayerId(0), t(10, 10)));
    assert!(w.add_hero(hero(1, 0, t(10, 10))));
    assert!(w.visible(PlayerId(0), t(15, 10)));
    assert!(!w.visible(PlayerId(0), t(16, 10)));
    assert!(!w.visible(PlayerId(0), t(15, 15)));
    assert!(!w.visible(PlayerId(1), t(10, 10)));
    walk(&mut w, 1, t(12, 10));
    assert!(w.visible(PlayerId(0), t(17, 10)));
    assert!(w.visible(PlayerId(0), t(5, 10)), "stays explored");
    w.objects.insert(t(30, 30), MapObject::Town(TownId(4)));
    w.reveal_towns(|_| Some(PlayerId(1)));
    assert!(w.visible(PlayerId(1), t(37, 30)));
    assert!(!w.visible(PlayerId(1), t(38, 30)));
    assert!(!w.visible(PlayerId(0), t(30, 30)));
    assert!(!w.visible(PlayerId(0), t(-1, 0)));
}

#[test]
fn world_round_trips_through_serde() {
    let mut w = three_players();
    w.objects.insert(
        t(1, 0),
        MapObject::Shrine {
            attribute: AttributeKind::Might,
            amount: 1,
        },
    );
    w.objects.insert(t(7, 7), MapObject::Chest { gold: 3 });
    walk(&mut w, 1, t(1, 0));
    let json = serde_json::to_string(&w).unwrap();
    let back: World = serde_json::from_str(&json).unwrap();
    assert_eq!(back, w);
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
}
