//! Mills, creature caves, hermits, charm fonts and signposts: where the generator lays them
//! and what visiting them does.

mod common;

use realm_adventure::*;
use realm_core::*;

const AT: Tile = Tile { x: 1, y: 0 };

/// A bare world with heroes 0 and 1 of player 0, hero 2 of player 1, and `object` at [`AT`].
fn world_with(object: MapObject) -> World {
    let mut w = common::world(20, 20);
    w.objects.insert(AT, object);
    for (id, owner, at) in [
        (0, 0, common::t(0, 0)),
        (1, 0, common::t(0, 1)),
        (2, 1, common::t(2, 1)),
    ] {
        let mut hero = common::hero(id, owner, at);
        hero.movement = 50_000;
        assert!(w.add_hero(hero));
    }
    w
}

/// Walks hero `id` (making its owner the current player) onto the site, then puts it back.
fn visit(w: &mut World, id: u32) -> Vec<AdventureEvent> {
    let from = common::pos(w, id);
    w.current_player = w.hero(HeroId(id)).unwrap().owner;
    let events = common::walk(w, id, AT);
    w.hero_mut(HeroId(id)).unwrap().position = from;
    events
}

fn purse(w: &World, player: u8) -> Resources {
    w.player(PlayerId(player)).unwrap().resources
}

#[test]
fn a_watermill_pays_each_player_once_a_week() {
    let mut w = world_with(MapObject::Watermill {
        visited: Vec::new(),
    });
    let paid = Resources {
        gold: WATERMILL_GOLD,
        timber: WATERMILL_TIMBER,
        ..Resources::default()
    };
    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::MillCollected {
        hero: HeroId(0),
        tile: AT,
        yielded: paid
    }));
    assert_eq!(purse(&w, 0), paid);

    // A second hero of the same player finds the sacks gone; a rival does not.
    let events = visit(&mut w, 1);
    assert!(events.contains(&AdventureEvent::MillIdle {
        hero: HeroId(1),
        tile: AT
    }));
    assert_eq!(purse(&w, 0), paid);
    visit(&mut w, 2);
    assert_eq!(purse(&w, 1), paid);

    w.refresh_sites(|_| 0);
    visit(&mut w, 1);
    assert_eq!(purse(&w, 0), paid + paid);
}

#[test]
fn a_windmill_pays_a_rare_resource_fixed_by_its_seed_and_the_week() {
    let rare = [
        ResourceKind::Aether,
        ResourceKind::Glimmer,
        ResourceKind::Brimsalt,
    ];
    let mut kinds = std::collections::HashSet::new();
    for seed in 0..40 {
        let (kind, amount) = windmill_yield(seed, 1);
        assert!(rare.contains(&kind), "{kind:?}");
        assert!(WINDMILL_AMOUNTS.contains(&amount), "{amount}");
        assert_eq!(windmill_yield(seed, 1), (kind, amount), "same every time");
        kinds.insert(kind);
    }
    assert_eq!(kinds.len(), 3, "different mills grind different things");
    assert!(
        (1..20).any(|week| windmill_yield(7, week) != windmill_yield(7, 1)),
        "the weeks differ"
    );

    let mut w = world_with(MapObject::Windmill {
        seed: 5,
        visited: Vec::new(),
    });
    let (kind, amount) = windmill_yield(5, 1);
    visit(&mut w, 0);
    assert_eq!(purse(&w, 0).get(kind), amount);
    let events = visit(&mut w, 0);
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::MillIdle { .. })));
    assert_eq!(purse(&w, 0).get(kind), amount);
}

fn cave(guards: u32, available: u32, owner: Option<PlayerId>) -> MapObject {
    MapObject::Cave {
        unit: UnitId::new("u"),
        guards,
        available,
        owner,
    }
}

#[test]
fn a_guarded_cave_must_be_fought_for() {
    let mut w = world_with(cave(5, 0, None));
    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::BattleRequested {
        attacker: HeroId(0),
        tile: AT,
        foe: Foe::Guard
    }));
    assert!(!events
        .iter()
        .any(|e| matches!(e, AdventureEvent::Moved { to, .. } if *to == AT)));
    assert_eq!(w.objects[&AT], cave(5, 0, None), "nothing changes yet");
    assert_eq!(
        w.objects[&AT].neutral(),
        Some((&UnitId::new("u"), 5)),
        "its keepers fight like any guard"
    );
}

#[test]
fn a_guarded_cave_holds_no_ground_around_it() {
    let mut w = world_with(cave(5, 0, None));
    // (2, 0) is right beside the cave: walking there starts nothing.
    let events = common::walk(&mut w, 0, common::t(2, 0));
    assert!(!events
        .iter()
        .any(|e| matches!(e, AdventureEvent::BattleRequested { .. })));
}

#[test]
fn a_cleared_cave_belongs_to_the_victor_and_stocks_a_week_of_creatures() {
    let mut w = world_with(cave(5, 0, None));
    assert!(w.clear_cave(AT, PlayerId(0), 3));
    assert_eq!(w.objects[&AT], cave(0, 3, Some(PlayerId(0))));
    assert_eq!(w.objects[&AT].neutral(), None);
    assert!(!w.clear_cave(AT, PlayerId(1), 3), "nothing left to clear");

    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::LairVisited {
        hero: HeroId(0),
        tile: AT,
        unit: UnitId::new("u"),
        claimed: false
    }));
    // A rival walking in takes the flag.
    let events = visit(&mut w, 2);
    assert!(events
        .iter()
        .any(|e| matches!(e, AdventureEvent::LairVisited { claimed: true, .. })));
    assert_eq!(w.objects[&AT], cave(0, 3, Some(PlayerId(1))));
}

#[test]
fn a_caves_offer_is_renewed_each_week_without_piling_up() {
    let mut w = world_with(cave(0, 1, Some(PlayerId(0))));
    w.refresh_sites(|_| 4);
    w.refresh_sites(|_| 4);
    assert_eq!(w.objects[&AT], cave(0, 4, Some(PlayerId(0))));

    let mut w = world_with(cave(5, 0, None));
    w.refresh_sites(|_| 4);
    assert_eq!(w.objects[&AT], cave(5, 0, None), "its keepers do not breed");
}

#[test]
fn a_hermit_teaches_each_hero_one_new_skill_once() {
    let mut w = world_with(MapObject::Hermit { taught: Vec::new() });
    let events = visit(&mut w, 0);
    let Some(AdventureEvent::HermitLesson {
        lesson: Lesson::Skill(kind),
        ..
    }) = events
        .iter()
        .find(|e| matches!(e, AdventureEvent::HermitLesson { .. }))
    else {
        panic!("a skill lesson: {events:?}");
    };
    let hero = w.hero(HeroId(0)).unwrap();
    assert_eq!(hero.skill_rank(*kind), 1);
    assert_eq!(hero.skills.len(), 1);

    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::HermitAlreadyTaught {
        hero: HeroId(0),
        tile: AT
    }));
    assert_eq!(w.hero(HeroId(0)).unwrap().skills.len(), 1);
    // Another hero still gets a lesson.
    visit(&mut w, 1);
    assert_eq!(w.hero(HeroId(1)).unwrap().skills.len(), 1);
}

#[test]
fn a_hermit_never_teaches_a_skill_the_hero_knows() {
    for x in 0..30 {
        let mut w = world_with(MapObject::Hermit { taught: Vec::new() });
        let known: Vec<SkillKind> = SkillKind::ALL.into_iter().take(MAX_SKILLS - 1).collect();
        w.hero_mut(HeroId(0)).unwrap().id = HeroId(100 + x);
        for &k in &known {
            w.hero_mut(HeroId(100 + x)).unwrap().learn(k);
        }
        visit(&mut w, 100 + x);
        let hero = w.hero(HeroId(100 + x)).unwrap();
        assert_eq!(hero.skills.len(), MAX_SKILLS);
        assert!(known.iter().all(|&k| hero.skill_rank(k) == 1));
    }
}

#[test]
fn a_hero_with_no_room_for_skills_gains_two_in_an_attribute_instead() {
    let mut w = world_with(MapObject::Hermit { taught: Vec::new() });
    for k in SkillKind::ALL.into_iter().take(MAX_SKILLS) {
        w.hero_mut(HeroId(0)).unwrap().learn(k);
    }
    let before = w.hero(HeroId(0)).unwrap().clone();
    let events = visit(&mut w, 0);
    let hero = w.hero(HeroId(0)).unwrap();
    assert_eq!(hero.skills, before.skills);
    let (a, b) = (hero.attributes, before.attributes);
    let rise = (a.might - b.might) + (a.ward - b.ward) + (a.arcana - b.arcana) + (a.lore - b.lore);
    assert_eq!(rise, HERMIT_ATTRIBUTE_GAIN);
    assert!(events.iter().any(|e| matches!(
        e,
        AdventureEvent::HermitLesson {
            lesson: Lesson::Attribute(_),
            ..
        }
    )));
}

#[test]
fn a_charm_font_blesses_a_hero_once_a_week_until_a_battle_spends_it() {
    let mut w = world_with(MapObject::CharmFont { drunk: Vec::new() });
    assert_eq!(w.fortune(HeroId(0)), 0);
    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::FontDrunk {
        hero: HeroId(0),
        tile: AT
    }));
    assert_eq!(w.fortune(HeroId(0)), FONT_LUCK);
    w.spend_fortune(HeroId(0));
    assert_eq!(w.fortune(HeroId(0)), 0);

    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::FontStill {
        hero: HeroId(0),
        tile: AT
    }));
    assert_eq!(w.fortune(HeroId(0)), 0);
    visit(&mut w, 1);
    assert_eq!(w.fortune(HeroId(1)), FONT_LUCK, "each hero has its own sip");

    w.refresh_sites(|_| 0);
    visit(&mut w, 0);
    visit(&mut w, 0);
    assert_eq!(w.fortune(HeroId(0)), FONT_LUCK, "it never stacks");
}

#[test]
fn a_signpost_shows_its_line() {
    let mut w = world_with(MapObject::Signpost { line: 2 });
    let events = visit(&mut w, 0);
    assert!(events.contains(&AdventureEvent::SignRead {
        hero: HeroId(0),
        tile: AT,
        line: 2
    }));
    assert!(!signpost_text(2).is_empty());
    let mut all: Vec<&str> = (0..SIGNPOST_LINES).map(signpost_text).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), usize::from(SIGNPOST_LINES), "all different");
    assert!(all.iter().all(|l| !l.contains('\n') && l.len() <= 70));
    assert_eq!(signpost_text(SIGNPOST_LINES), signpost_text(0), "wraps");
}

#[test]
fn defeated_players_lose_their_caves() {
    let mut w = world_with(cave(0, 2, Some(PlayerId(1))));
    w.remove_hero(HeroId(2));
    w.update_defeats(|_| None);
    assert_eq!(w.objects[&AT], cave(0, 2, None));
}

#[test]
fn landmarks_and_blessings_survive_a_save_and_old_worlds_load() {
    let mut w = world_with(MapObject::CharmFont { drunk: Vec::new() });
    visit(&mut w, 0);
    let json = serde_json::to_string(&w).unwrap();
    let back: World = serde_json::from_str(&json).unwrap();
    assert_eq!(back, w);

    let plain = common::world(10, 10);
    let json = serde_json::to_string(&plain)
        .unwrap()
        .replace(",\"fortunate\":[]", "");
    assert!(!json.contains("fortunate"));
    assert_eq!(serde_json::from_str::<World>(&json).unwrap(), plain);
}

fn units() -> Vec<UnitId> {
    (0..14).map(|i| UnitId::new(format!("test.u{i}"))).collect()
}

fn gen(size: u32, players: u8, seed: u64) -> GeneratedMap {
    let params = MapParams {
        width: size,
        height: size,
        players,
        seed,
    };
    generate(params, &units()).expect("generate")
}

/// A landmark's name, how to tell it, and the tiles per one of its kind.
type Kind = (&'static str, fn(&MapObject) -> bool, usize);

#[test]
fn roomy_maps_have_every_landmark_and_only_a_few_of_each() {
    for (size, players) in [(36, 2), (72, 2), (72, 4), (108, 2), (144, 3)] {
        for seed in 1..6 {
            let g = gen(size, players, seed);
            let area = (size * size) as usize;
            let kinds: [Kind; 6] = [
                (
                    "watermill",
                    |o| matches!(o, MapObject::Watermill { .. }),
                    3000,
                ),
                (
                    "windmill",
                    |o| matches!(o, MapObject::Windmill { .. }),
                    3000,
                ),
                ("cave", |o| matches!(o, MapObject::Cave { .. }), 2600),
                ("hermit", |o| matches!(o, MapObject::Hermit { .. }), 3000),
                ("font", |o| matches!(o, MapObject::CharmFont { .. }), 3500),
                ("signpost", |o| matches!(o, MapObject::Signpost { .. }), 900),
            ];
            for (name, is, per) in kinds {
                let found = g.objects.values().filter(|o| is(o)).count();
                let what = format!("{name} on {size}, {players} players, seed {seed}");
                assert!(found >= 1, "{what}");
                assert!(found <= (area / per).max(1), "{what}: {found}");
            }
        }
    }
}

#[test]
fn caves_start_guarded_unowned_and_house_middling_creatures() {
    let pool = units();
    for seed in 1..12 {
        let g = gen(72, 2, seed);
        for object in g.objects.values() {
            if let MapObject::Cave {
                unit,
                guards,
                available,
                owner,
            } = object
            {
                let rank = pool.iter().position(|u| u == unit).unwrap();
                assert!((pool.len() * 2 / 7..pool.len() * 5 / 7).contains(&rank));
                assert!(*guards >= 2);
                assert_eq!((*available, *owner), (0, None));
            }
        }
    }
}

#[test]
fn landmarks_are_the_same_for_the_same_seed_even_on_crowded_maps() {
    for seed in 0..10 {
        assert_eq!(gen(36, 8, seed).objects, gen(36, 8, seed).objects);
    }
}

#[test]
fn landmarks_all_stand_under_the_open_sky() {
    for seed in 1..6 {
        let params = MapParams {
            width: 72,
            height: 72,
            players: 2,
            seed,
        };
        let g = generate_with_underground(params, &units(), &[]).expect("generate");
        assert_eq!(g.map.layers(), 2);
        let mut found = 0;
        for (&at, object) in &g.objects {
            let landmark = matches!(
                object,
                MapObject::Watermill { .. }
                    | MapObject::Windmill { .. }
                    | MapObject::Cave { .. }
                    | MapObject::Hermit { .. }
                    | MapObject::CharmFont { .. }
                    | MapObject::Signpost { .. }
            );
            if landmark {
                found += 1;
                assert_eq!(
                    g.map.layer_of(at),
                    SURFACE,
                    "{object:?} at {at:?}, seed {seed}"
                );
            }
        }
        assert!(found >= 6, "seed {seed}: {found}");
    }
}
