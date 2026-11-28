use super::*;

/// Both stacks adjacent mid-field, attacker (stack 0) to move.
fn clash(a: &UnitStats, an: u32, d: &UnitStats, dn: u32) -> Battle {
    let mut a = a.clone();
    a.speed += 1;
    let mut battle = duel(&[(&a, an)], &[(d, dn)]);
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 1, 7, 5);
    battle
}

fn strike(battle: &mut Battle) -> Vec<BattleEvent> {
    let from = battle.stacks[active(battle)].position;
    let target = StackId(1 - active(battle));
    battle.apply(Action::Attack { target, from }).unwrap()
}

fn blows(events: &[BattleEvent]) -> Vec<AttackKind> {
    events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Attacked { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

#[test]
fn modifier_is_capped_both_ways() {
    use crate::damage::modifier_percent;
    assert_eq!(modifier_percent(0), 100);
    assert_eq!(modifier_percent(5), 120);
    assert_eq!(modifier_percent(-5), 85);
    assert_eq!(modifier_percent(1000), 220);
    assert_eq!(modifier_percent(i32::MIN), 40);
}

#[test]
fn rolled_damage_stays_in_bounds_and_varies() {
    let a = unit("a");
    for count in [1, 7, 100, 5000] {
        let mut battle = clash(&a, count, &a, 10);
        let (low, high) = battle.damage_range(&battle.stacks[0], &battle.stacks[1], false);
        assert_eq!((low, high), (u64::from(count) * 2, u64::from(count) * 4));
        let rolls: Vec<u64> = (0..200).map(|_| battle.roll_damage(0, 1, false)).collect();
        assert!(rolls.iter().all(|r| (low..=high).contains(r)), "{count}");
        assert!(rolls.iter().any(|r| *r != rolls[0]));
    }
}

#[test]
fn a_specialty_bonus_lifts_only_its_creature() {
    let (a, b) = (unit("a"), unit("b"));
    let boosted = Some(HeroSetup {
        creature_bonus: vec![crate::CreatureBonus { unit: a.id.clone(), attack: 2, defense: 3, speed: 1 }],
        ..Default::default()
    });
    let battle = with_heroes(&[(&a, 10), (&b, 10)], boosted, &[(&a, 10)], None);
    let mine: Vec<_> = battle.stacks.iter().filter(|s| s.side == Side::Attacker).collect();
    assert_eq!((mine[0].stats.attack, mine[0].stats.defense, mine[0].stats.speed), (a.attack + 2, a.defense + 3, a.speed + 1));
    assert_eq!(mine[1].stats, b, "another creature is untouched");
    let theirs = battle.stacks.iter().find(|s| s.side == Side::Defender).unwrap();
    assert_eq!(theirs.stats, a, "the foe's creatures are untouched");
}

#[test]
fn hero_might_and_ward_shift_damage() {
    let a = unit("a");
    let hero = |might, ward| {
        Some(HeroSetup {
            attributes: Attributes {
                might,
                ward,
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let battle = with_heroes(&[(&a, 10)], hero(10, 0), &[(&a, 10)], hero(0, 5));
    let (s0, s1) = (&battle.stacks[0], &battle.stacks[1]);
    assert_eq!(battle.damage_range(s0, s1, false), (24, 48));
    assert_eq!(battle.damage_range(s1, s0, false), (20, 40));
}

#[test]
fn damage_is_at_least_one_and_extreme_stacks_do_not_overflow() {
    let mut weak = unit("w");
    (weak.damage_min, weak.damage_max) = (0, 0);
    let mut battle = clash(&weak, 1, &unit("a"), 1);
    assert_eq!(battle.roll_damage(0, 1, false), 1);
    let mut huge = unit("h");
    (huge.damage_min, huge.damage_max, huge.hit_points) = (i32::MAX, i32::MAX, i32::MAX);
    let mut battle = clash(&huge, u32::MAX, &huge, u32::MAX);
    strike(&mut battle);
    assert!(battle.stacks[1].count < u32::MAX);
}

#[test]
fn casualties_come_off_the_wounded_top_creature_first() {
    let a = unit("a");
    let mut battle = clash(&a, 1, &a, 5);
    let stack = &mut battle.stacks[1];
    assert_eq!(stack.take_damage(4), 0);
    assert_eq!((stack.count, stack.top_hp), (5, 6));
    assert_eq!(stack.take_damage(6), 1);
    assert_eq!((stack.count, stack.top_hp), (4, 10));
    assert_eq!(stack.take_damage(25), 2);
    assert_eq!((stack.count, stack.top_hp), (2, 5));
    assert_eq!(stack.take_damage(999), 2);
    assert_eq!((stack.count, stack.top_hp, stack.total_hp()), (0, 0, 0));
}

#[test]
fn retaliation_is_once_per_round() {
    let a = unit("a");
    let fast = {
        let mut f = unit("f");
        f.speed = 9;
        f
    };
    let mut battle = duel(&[(&fast, 10), (&fast, 10)], &[(&a, 100)]);
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 2, 7, 5);
    place(&mut battle, 1, 8, 5);
    let mut seen = Vec::new();
    for _ in 0..2 {
        let from = battle.stacks[active(&battle)].position;
        let events = battle
            .apply(Action::Attack {
                target: StackId(2),
                from,
            })
            .unwrap();
        seen.push(blows(&events));
    }
    assert_eq!(seen[0], [AttackKind::Melee, AttackKind::Retaliation]);
    assert_eq!(seen[1], [AttackKind::Melee]);
    battle.apply(Action::Defend).unwrap();
    // A new round restores the counter-attack.
    assert!(!battle.stacks[2].retaliated);
}

#[test]
fn vigilant_always_answers_and_unanswerable_is_never_answered() {
    let a = unit("a");
    let vigilant = with("v", &[Ability::Vigilant]);
    let mut battle = clash(&a, 5, &vigilant, 100);
    battle.stacks[1].retaliated = true;
    assert_eq!(
        blows(&strike(&mut battle)),
        [AttackKind::Melee, AttackKind::Retaliation]
    );

    let sneak = with("s", &[Ability::Unanswerable]);
    let mut battle = clash(&sneak, 5, &vigilant, 100);
    assert_eq!(blows(&strike(&mut battle)), [AttackKind::Melee]);
}

#[test]
fn the_dead_do_not_retaliate_and_the_winner_earns_their_hit_points() {
    let a = unit("a");
    let mut battle = clash(&a, 100, &a, 3);
    let events = strike(&mut battle);
    assert_eq!(blows(&events), [AttackKind::Melee]);
    assert!(events.contains(&BattleEvent::Died { stack: StackId(1) }));
    assert_eq!(
        events.last(),
        Some(&BattleEvent::BattleEnded {
            winner: Side::Attacker,
            ending: Ending::Eliminated
        })
    );
    let outcome = battle.outcome().unwrap();
    assert_eq!(outcome.experience, 30);
    assert_eq!(outcome.survivors[0].stacks().next().unwrap().count, 100);
    assert!(outcome.survivors[1].is_empty());
}

#[test]
fn shots_are_halved_far_away_or_when_pressed_and_never_answered() {
    let archer = {
        let mut s = with("r", &[Ability::Ranged]);
        s.speed = 9;
        s.shots = 2;
        s
    };
    let a = unit("a");
    let mut battle = duel(&[(&archer, 10)], &[(&a, 100), (&a, 100)]);
    place(&mut battle, 0, 0, 0);
    place(&mut battle, 1, 10, 0);
    place(&mut battle, 2, 11, 0);
    let range = |b: &Battle, t: usize| b.damage_range(&b.stacks[0], &b.stacks[t], true);
    assert_eq!(range(&battle, 1), (20, 40));
    assert_eq!(range(&battle, 2), (10, 20));
    place(&mut battle, 2, 1, 0);
    assert_eq!(range(&battle, 1), (10, 20));
    // Adjacent and far at once is still only one halving.
    place(&mut battle, 1, 14, 0);
    assert_eq!(range(&battle, 1), (10, 20));

    let events = battle.apply(Action::Shoot { target: StackId(1) }).unwrap();
    assert_eq!(blows(&events), [AttackKind::Shot]);
    assert_eq!(battle.stacks[0].shots_left, 1);
    battle.stacks[0].shots_left = 0;
    while active(&battle) != 0 {
        battle.apply(Action::Defend).unwrap();
    }
    assert_eq!(
        battle.apply(Action::Shoot { target: StackId(1) }),
        Err(ActionError::CannotShoot)
    );
}

#[test]
fn cleave_hits_the_enemy_behind_but_never_a_friend() {
    let cleaver = {
        let mut s = with("c", &[Ability::Cleave]);
        s.speed = 9;
        s
    };
    let a = unit("a");
    let mut battle = duel(&[(&cleaver, 10), (&a, 10)], &[(&a, 100), (&a, 100)]);
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 2, 7, 5);
    place(&mut battle, 3, 8, 5);
    let attack = Action::Attack {
        target: StackId(2),
        from: at(6, 5),
    };
    let events = battle.clone().apply(attack.clone()).unwrap();
    assert_eq!(
        blows(&events),
        [
            AttackKind::Melee,
            AttackKind::Cleave,
            AttackKind::Retaliation
        ]
    );
    assert!(events.iter().any(|e| matches!(
        e,
        BattleEvent::Attacked {
            target: StackId(3),
            kind: AttackKind::Cleave,
            ..
        }
    )));
    place(&mut battle, 3, 14, 10);
    place(&mut battle, 1, 8, 5);
    let events = battle.apply(attack).unwrap();
    assert_eq!(blows(&events), [AttackKind::Melee, AttackKind::Retaliation]);
}

#[test]
fn obstacles_and_bodies_stop_walkers_but_not_flyers() {
    let walker = unit("w");
    let flyer = with("f", &[Ability::Flying]);
    for (stats, flies) in [(&walker, false), (&flyer, true)] {
        let mut battle = duel(&[(stats, 1)], &[(&walker, 1)]);
        place(&mut battle, 0, 5, 5);
        // Ring the mover in with rocks.
        battle.obstacles = at(5, 5).neighbors().to_vec();
        let reach = battle.reachable(StackId(0));
        if flies {
            assert!(reach.contains(&at(8, 5)));
            assert!(reach.iter().all(|h| !battle.obstacles().contains(h)));
            assert!(reach.iter().all(|h| at(5, 5).distance(*h) <= 5));
            let events = battle.apply(Action::Move(at(8, 5))).unwrap();
            assert!(events.contains(&BattleEvent::Moved {
                stack: StackId(0),
                path: vec![at(5, 5), at(8, 5)],
            }));
        } else {
            assert!(reach.is_empty());
            assert_eq!(
                battle.apply(Action::Move(at(8, 5))),
                Err(ActionError::Unreachable)
            );
        }
    }
}

#[test]
fn walk_paths_are_contiguous_and_within_speed() {
    let a = unit("a");
    let mut battle = duel(&[(&a, 1)], &[(&a, 1)]);
    place(&mut battle, 0, 4, 5);
    battle.obstacles = vec![at(5, 5)];
    let goal = at(6, 5);
    let events = battle.apply(Action::Move(goal)).unwrap();
    let Some(BattleEvent::Moved { path, .. }) = events.first() else {
        panic!("no move");
    };
    assert_eq!((path.first(), path.last()), (Some(&at(4, 5)), Some(&goal)));
    assert!(path.len() > 3 && path.len() <= 6);
    assert!(path.windows(2).all(|w| w[0].distance(w[1]) == 1));
    assert!(!path.contains(&at(5, 5)));
}

#[test]
fn large_creatures_need_two_free_hexes() {
    let large = {
        let mut s = with("l", &[Ability::Large]);
        s.speed = 6;
        s
    };
    let a = unit("a");
    let mut battle = duel(&[(&large, 1)], &[(&a, 1)]);
    place(&mut battle, 0, 5, 5);
    battle.obstacles = vec![at(8, 5)];
    let reach = battle.reachable(StackId(0));
    assert!(reach.contains(&at(7, 5)));
    assert!(reach.contains(&at(6, 5)), "may overlap its own old hexes");
    assert!(!reach.contains(&at(8, 5)), "front on rock");
    assert!(!reach.contains(&at(9, 5)), "rear on rock");
    assert!(!reach.contains(&at(0, 5)), "rear off the field");
    battle.apply(Action::Move(at(7, 5))).unwrap();
    assert_eq!(battle.stack_at(at(6, 5)).unwrap().id, StackId(0));
    assert_eq!(battle.stack_at(at(7, 5)).unwrap().id, StackId(0));
    // The walker cannot end on either half.
    assert!(!battle.reachable(StackId(1)).contains(&at(6, 5)));
}

#[test]
fn large_creatures_attack_and_are_attacked_by_either_hex() {
    let large = {
        let mut s = with("l", &[Ability::Large]);
        s.speed = 9;
        s
    };
    let a = unit("a");
    let mut battle = duel(&[(&large, 5)], &[(&a, 50)]);
    place(&mut battle, 0, 7, 5);
    // West of the rear hex only.
    place(&mut battle, 1, 5, 5);
    assert!(battle.legal_actions().contains(&Action::Attack {
        target: StackId(1),
        from: at(7, 5)
    }));
    let events = battle
        .apply(Action::Attack {
            target: StackId(1),
            from: at(7, 5),
        })
        .unwrap();
    assert_eq!(blows(&events), [AttackKind::Melee, AttackKind::Retaliation]);
}

#[test]
fn refused_actions_change_nothing() {
    let a = unit("a");
    let mut battle = duel(&[(&a, 1), (&a, 1)], &[(&a, 1)]);
    let before = format!("{battle:?}");
    let here = battle.stacks[0].position;
    for (action, error) in [
        (Action::Move(here), ActionError::Unreachable),
        (
            Action::Attack {
                target: StackId(2),
                from: here,
            },
            ActionError::NotAdjacent,
        ),
        (
            Action::Attack {
                target: StackId(2),
                from: at(13, 0),
            },
            ActionError::Unreachable,
        ),
        (
            Action::Attack {
                target: StackId(1),
                from: here,
            },
            ActionError::BadTarget,
        ),
        (
            Action::Shoot {
                target: StackId(99),
            },
            ActionError::BadTarget,
        ),
        (
            Action::Shoot { target: StackId(2) },
            ActionError::CannotShoot,
        ),
    ] {
        assert_eq!(battle.apply(action), Err(error));
    }
    assert_eq!(format!("{battle:?}"), before);
}
