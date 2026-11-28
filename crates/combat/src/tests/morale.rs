use super::*;

/// A hero-less, obstacle-free battle whose sides get `morale`, `luck` and `machines`.
pub(crate) fn rigged(
    attackers: &[(&UnitStats, u32)],
    attacker: (i32, i32, &[MachineKind]),
    defenders: &[(&UnitStats, u32)],
    defender: (i32, i32, &[MachineKind]),
    seed: u64,
) -> Battle {
    let all: Vec<&UnitStats> = attackers.iter().chain(defenders).map(|p| p.0).collect();
    let dress = |stacks: &[(&UnitStats, u32)],
                 (morale, luck, machines): (i32, i32, &[MachineKind])| {
        SideSetup {
            morale,
            luck,
            machines: machines.to_vec(),
            ..side(stacks, None)
        }
    };
    let mut battle = Battle::new(
        dress(attackers, attacker),
        dress(defenders, defender),
        &lookup(&all),
        seed,
    )
    .expect("valid setup");
    battle.obstacles.clear();
    battle
}

/// Both sides defend until the round limit; returns every event.
fn defend_to_the_end(battle: &mut Battle) -> Vec<BattleEvent> {
    let mut events = Vec::new();
    while battle.outcome().is_none() {
        events.extend(battle.apply(Action::Defend).unwrap());
    }
    events
}

fn count(events: &[BattleEvent], wanted: fn(&BattleEvent) -> bool) -> usize {
    events.iter().filter(|e| wanted(e)).count()
}

const NONE: (i32, i32, &[MachineKind]) = (0, 0, &[]);

#[test]
fn morale_and_luck_are_clamped_onto_every_creature_stack() {
    let a = unit("a");
    let battle = rigged(
        &[(&a, 1), (&a, 2)],
        (5, 9, &[]),
        &[(&a, 1)],
        (-7, -2, &[]),
        1,
    );
    let stacks = battle.stacks();
    assert_eq!((stacks[0].morale, stacks[0].luck), (3, 3));
    assert_eq!((stacks[1].morale, stacks[1].luck), (3, 3));
    assert_eq!((stacks[2].morale, stacks[2].luck), (-3, 0));
}

#[test]
fn high_morale_grants_extra_actions_about_morale_in_24_times() {
    let a = unit("a");
    let run = |seed| {
        let mut battle = rigged(&[(&a, 1)], (3, 0, &[]), &[(&a, 1)], NONE, seed);
        defend_to_the_end(&mut battle)
    };
    let events = run(5);
    // The same seed gives the same battle.
    assert_eq!(events, run(5));
    let surges = count(&events, |e| matches!(e, BattleEvent::Spirited { .. }));
    // 200 rounds at 3 in 24: about 25.
    assert!((12..=40).contains(&surges), "{surges} surges");
    // Only the attacker has morale, and each surge is followed by its own extra defence.
    for (i, e) in events.iter().enumerate() {
        if let BattleEvent::Spirited { stack } = e {
            assert_eq!(*stack, StackId(0));
            assert!(matches!(
                events[i - 1],
                BattleEvent::Defended { stack: StackId(0) }
            ));
        }
    }
    let defends = count(&events, |e| {
        matches!(e, BattleEvent::Defended { stack: StackId(0) })
    });
    assert_eq!(defends, 200 + surges);
}

#[test]
fn a_spirited_stack_acts_again_before_anyone_else() {
    let a = unit("a");
    let mut seed = 0;
    let mut battle = loop {
        seed += 1;
        let mut b = rigged(&[(&a, 1)], (3, 0, &[]), &[(&a, 1)], NONE, seed);
        let events = b.apply(Action::Defend).unwrap();
        if events.contains(&BattleEvent::Spirited { stack: StackId(0) }) {
            break b;
        }
    };
    assert_eq!(active(&battle), 0);
    assert_eq!(battle.round(), 1);
    // Morale is tried once a round: the extra action cannot chain.
    let events = battle.apply(Action::Defend).unwrap();
    assert!(!events
        .iter()
        .any(|e| matches!(e, BattleEvent::Spirited { .. })));
    assert_eq!(active(&battle), 1);
}

#[test]
fn low_morale_loses_turns_about_morale_in_24_times() {
    let a = unit("a");
    let run = |seed| {
        let mut battle = rigged(&[(&a, 1)], NONE, &[(&a, 1)], (-3, 0, &[]), seed);
        defend_to_the_end(&mut battle)
    };
    let events = run(9);
    assert_eq!(events, run(9));
    let shaken = count(&events, |e| {
        matches!(e, BattleEvent::Shaken { stack: StackId(1) })
    });
    assert!((12..=40).contains(&shaken), "{shaken} lost turns");
    let defends = count(&events, |e| {
        matches!(e, BattleEvent::Defended { stack: StackId(1) })
    });
    assert_eq!(defends + shaken, 200);
}

#[test]
fn luck_doubles_about_luck_in_24_blows() {
    let mut hitter = unit("hitter");
    hitter.hit_points = 1_000_000;
    hitter.damage_min = 3;
    hitter.damage_max = 3;
    let mut wall = unit("wall");
    wall.hit_points = 1_000_000;
    wall.damage_min = 0;
    wall.damage_max = 0;
    let run = |seed| {
        let mut battle = rigged(&[(&hitter, 1)], (0, 3, &[]), &[(&wall, 1)], NONE, seed);
        place(&mut battle, 0, 6, 4);
        place(&mut battle, 1, 7, 4);
        let mut events = Vec::new();
        for _ in 0..240 {
            if active(&battle) == 0 {
                let target = StackId(1);
                let from = battle.stacks()[0].position;
                events.extend(battle.apply(Action::Attack { target, from }).unwrap());
            } else {
                events.extend(battle.apply(Action::Defend).unwrap());
            }
        }
        events
    };
    let events = run(11);
    assert_eq!(events, run(11));
    let mut lucky = 0;
    let mut plain = 0;
    for (i, e) in events.iter().enumerate() {
        if let BattleEvent::Attacked {
            attacker: StackId(0),
            ..
        } = e
        {
            let BattleEvent::Damaged { damage, .. } = events[i + 1] else {
                panic!("no damage")
            };
            let was_lucky =
                i > 0 && events[i - 1] == BattleEvent::LuckyStrike { stack: StackId(0) };
            if was_lucky {
                assert_eq!(damage, 6);
                lucky += 1;
            } else {
                assert_eq!(damage, 3);
                plain += 1;
            }
        }
    }
    // About 120 blows at 3 in 24: about 15 lucky ones.
    assert_eq!(lucky + plain, 120);
    assert!((5..=30).contains(&lucky), "{lucky} lucky blows");
    // The unlucky side never rolls luck.
    assert!(!events.contains(&BattleEvent::LuckyStrike { stack: StackId(1) }));
}
