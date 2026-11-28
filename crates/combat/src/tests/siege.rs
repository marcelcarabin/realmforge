//! Sieges: walls, gate, towers, moat and catapult.

use super::*;
use crate::field::to_offset;

/// A siege with no other obstacles. Ids number the attacker's stacks first.
fn siege(level: u8, attackers: &[(&UnitStats, u32)], defenders: &[(&UnitStats, u32)]) -> Battle {
    duel(attackers, defenders).with_siege(level)
}

fn segment(battle: &Battle, col: i32, row: i32) -> usize {
    battle.siege().unwrap().segment_at(at(col, row)).expect("a segment there")
}

fn hp(battle: &Battle, segment: usize) -> u32 {
    battle.siege().unwrap().segments()[segment].hp
}

/// Every active stack defends until the next round has begun; returns what happened.
fn end_round(battle: &mut Battle) -> Vec<BattleEvent> {
    let round = battle.round();
    let mut events = Vec::new();
    while battle.round() == round && battle.outcome().is_none() {
        events.extend(battle.apply(Action::Defend).unwrap());
    }
    events
}

#[test]
fn levels_add_towers_and_a_moat() {
    let a = unit("a");
    let one = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let s = one.siege().unwrap();
    assert_eq!(s.segments().len(), 11);
    assert!(s.towers().is_empty() && s.moat().is_empty());
    assert_eq!(s.segments().iter().filter(|x| x.kind == SegmentKind::Gate).count(), 1);
    let gate = &s.segments()[s.gate().unwrap()];
    assert!(gate.max_hp > s.segments()[0].max_hp, "the gate is the stoutest part");

    let two = siege(2, &[(&a, 5)], &[(&a, 5)]);
    assert_eq!(two.siege().unwrap().towers().len(), 1);
    assert!(two.siege().unwrap().towers()[0].keep);

    let three = siege(3, &[(&a, 5)], &[(&a, 5)]);
    let s = three.siege().unwrap();
    assert_eq!(s.towers().len(), 3);
    assert_eq!(s.segments().len(), 9, "corner towers replace two wall segments");
    assert_eq!(s.moat().len(), 10, "a causeway leads to the gate");
    assert!(!s.moat().contains(&at(WALL_COLUMN - 1, GATE_ROW)));

    assert!(duel(&[(&a, 5)], &[(&a, 5)]).with_siege(0).siege().is_none());
}

#[test]
fn a_siege_replaces_the_fort_wall_but_keeps_its_bonus() {
    let a = unit("a");
    let b = duel(&[(&a, 5)], &[(&a, 5)]).with_fort(2).with_siege(1);
    assert!(b.walls().is_empty());
    assert_eq!(b.fort_bonus(Side::Defender), 2);
    assert!(b.obstacles().iter().all(|&h| to_offset(h).0 < WALL_COLUMN - 2));
}

#[test]
fn only_defenders_pass_a_standing_gate() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let gate = at(WALL_COLUMN, GATE_ROW);
    place(&mut b, 0, WALL_COLUMN - 1, GATE_ROW);
    place(&mut b, 1, WALL_COLUMN + 1, GATE_ROW);
    assert!(!b.reachable(StackId(0)).contains(&gate));
    assert!(b.reachable(StackId(1)).contains(&gate));
    // Nobody walks through the wall itself.
    assert!(!b.reachable(StackId(1)).contains(&at(WALL_COLUMN, GATE_ROW + 1)));
    // Once the gate is down, anyone may cross its rubble.
    let g = b.siege().unwrap().gate().unwrap();
    b.siege.as_mut().unwrap().segments[g].hp = 0;
    assert!(b.reachable(StackId(0)).contains(&gate));
}

#[test]
fn walls_seal_the_attacker_out_until_breached() {
    let a = unit("a");
    let b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let attacker = &b.stacks()[0];
    let mut seen = std::collections::HashSet::from([attacker.position]);
    let mut queue = std::collections::VecDeque::from([attacker.position]);
    while let Some(here) = queue.pop_front() {
        for next in here.neighbors() {
            if b.terrain_allows(attacker, next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    assert!(seen.iter().all(|&h| to_offset(h).0 < WALL_COLUMN));
}

#[test]
fn battering_damages_and_breaches_a_wall() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let wall = segment(&b, WALL_COLUMN, 4);
    let start = hp(&b, wall);
    let from = at(WALL_COLUMN - 1, 4);
    place(&mut b, 0, WALL_COLUMN - 3, 4);
    assert_eq!(active(&b), 0);
    let action = Action::Batter { segment: wall, from };
    assert!(b.legal_actions().contains(&action));
    let events = b.apply(action).unwrap();
    assert_eq!(b.stacks()[0].position, from);
    assert!(events.contains(&BattleEvent::Battered { stack: StackId(0), segment: wall, damage: 1 }));
    assert_eq!(hp(&b, wall), start - 1);
    // Defenders cannot batter their own wall.
    assert_eq!(active(&b), 1);
    assert_eq!(
        b.apply(Action::Batter { segment: wall, from: b.stacks()[1].position }),
        Err(ActionError::BadTarget)
    );
    b.siege.as_mut().unwrap().segments[wall].hp = 1;
    b.apply(Action::Defend).unwrap();
    end_round(&mut b);
    // Catapult may have finished it already; batter it down if not.
    if b.siege().unwrap().segments()[wall].standing() {
        let events = b.apply(Action::Batter { segment: wall, from }).unwrap();
        assert!(events.contains(&BattleEvent::Breached { segment: wall }));
    }
    assert!(!b.siege().unwrap().segments()[wall].standing());
    assert!(!b.legal_actions().iter().any(|x| matches!(x, Action::Batter { segment, .. } if *segment == wall)));
}

#[test]
fn a_mighty_stack_hits_masonry_harder() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 100)], &[(&a, 5)]);
    let wall = segment(&b, WALL_COLUMN, 4);
    place(&mut b, 0, WALL_COLUMN - 1, 4);
    let events = b.apply(Action::Batter { segment: wall, from: at(WALL_COLUMN - 1, 4) }).unwrap();
    assert!(events.contains(&BattleEvent::Battered { stack: StackId(0), segment: wall, damage: 3 }));
}

#[test]
fn the_catapult_wears_down_the_wall_and_spares_the_gate() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let gate = b.siege().unwrap().gate().unwrap();
    let mut fired = 0;
    let mut damage = 0;
    for _ in 0..6 {
        for e in end_round(&mut b) {
            if let BattleEvent::CatapultFired { segment, damage: d } = e {
                assert_ne!(segment, gate);
                fired += 1;
                damage += d;
            }
        }
    }
    assert_eq!(fired, 6, "one stone per round");
    assert!(damage > 0);
    let s = b.siege().unwrap();
    let lost: u32 = s.segments().iter().map(|x| x.max_hp - x.hp).sum();
    assert_eq!(lost, damage);
    assert_eq!(s.segments()[gate].hp, s.segments()[gate].max_hp);
}

#[test]
fn sieges_replay_identically() {
    let a = unit("a");
    let run = || {
        let mut b = siege(3, &[(&a, 5)], &[(&a, 5)]);
        (0..5).flat_map(|_| end_round(&mut b)).collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

#[test]
fn towers_shoot_the_most_dangerous_attacker() {
    let small = unit("small");
    let mut big = unit("big");
    big.tier = 5;
    big.hit_points = 200;
    let mut b = siege(3, &[(&small, 50), (&big, 5)], &[(&small, 200)]);
    let before = b.stacks()[1].total_hp();
    let events = end_round(&mut b);
    let shots: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::TowerShot { tower, target } => Some((*tower, *target)),
            _ => None,
        })
        .collect();
    assert_eq!(shots.len(), 3);
    assert!(shots.iter().all(|&(_, t)| t == StackId(1)));
    let lost = before - b.stacks()[1].total_hp();
    // A keep and two corner towers, each a share of the garrison's 2000 hit points.
    let share = |t: u64| 2000 * t / 1000;
    let least = share(KEEP_SHOT.0) + 2 * share(CORNER_SHOT.0);
    let most = share(KEEP_SHOT.1) + 2 * share(CORNER_SHOT.1);
    assert!((least..=most).contains(&(lost as u64)), "lost {lost}");
    assert_eq!(b.stacks()[0].total_hp(), 500, "the others are spared");
}

#[test]
fn towers_can_win_the_battle() {
    let a = unit("a");
    let mut b = siege(3, &[(&a, 1)], &[(&a, 40)]);
    end_round(&mut b);
    let outcome = b.outcome().expect("over");
    assert_eq!(outcome.winner, Side::Defender);
}

#[test]
fn towers_hit_harder_for_a_bigger_garrison() {
    let a = unit("a");
    let keep = |count| siege(2, &[(&a, 5)], &[(&a, count)]).siege().unwrap().towers()[0].damage;
    let (small, large) = (keep(10), keep(100));
    assert!(large.0 > small.0 && large.1 > small.1, "{small:?} {large:?}");
    assert!(keep(1).0 >= 1, "a shot always does some damage");
}

#[test]
fn level_one_has_no_towers_firing() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    let events = end_round(&mut b);
    assert!(!events.iter().any(|e| matches!(e, BattleEvent::TowerShot { .. })));
}

#[test]
fn the_moat_ends_movement_and_lowers_defense() {
    let a = unit("a");
    let mut b = siege(3, &[(&a, 5)], &[(&a, 5)]);
    let moat = b.siege().unwrap().moat().to_vec();
    for (col, row) in [(WALL_COLUMN - 3, 2), (WALL_COLUMN - 1, 2), (WALL_COLUMN - 2, 7)] {
        place(&mut b, 0, col, row);
        let stack = b.stacks()[0].clone();
        let reach = b.reachable(StackId(0));
        assert!(reach.iter().any(|h| moat.contains(h)));
        for to in reach {
            let path = b.path_to(&stack, to);
            assert!(
                path[1..path.len() - 1].iter().all(|h| !moat.contains(h)),
                "walked on through the moat to {to:?}"
            );
        }
    }
    place(&mut b, 0, WALL_COLUMN - 3, 2);
    let dry = b.damage_range(&b.stacks()[1], &b.stacks()[0], false);
    place(&mut b, 0, WALL_COLUMN - 1, 2);
    assert_eq!(b.moat_penalty(&b.stacks()[0]), MOAT_DEFENSE_PENALTY);
    let wet = b.damage_range(&b.stacks()[1], &b.stacks()[0], false);
    assert!(wet.1 > dry.1);
    // Level 1 has no moat.
    let mut b = siege(1, &[(&a, 5)], &[(&a, 5)]);
    place(&mut b, 0, WALL_COLUMN - 1, 2);
    assert_eq!(b.moat_penalty(&b.stacks()[0]), 0);
}

#[test]
fn shots_across_an_intact_wall_are_halved() {
    let archer = with("archer", &[Ability::Ranged]);
    let a = unit("a");
    let mut b = siege(1, &[(&archer, 10)], &[(&a, 10)]);
    place(&mut b, 0, 4, 4);
    place(&mut b, 1, WALL_COLUMN + 2, 4);
    let walled = b.damage_range(&b.stacks()[0], &b.stacks()[1], true);
    for s in &mut b.siege.as_mut().unwrap().segments {
        s.hp = 0;
    }
    let open = b.damage_range(&b.stacks()[0], &b.stacks()[1], true);
    assert!(walled.1 * 2 <= open.1 + 1 && walled.1 < open.1);
    // Defenders shooting out are not hindered.
    let mut b = siege(1, &[(&a, 10)], &[(&archer, 10)]);
    place(&mut b, 0, 4, 4);
    place(&mut b, 1, WALL_COLUMN + 2, 4);
    let out = b.damage_range(&b.stacks()[1], &b.stacks()[0], true);
    let mut field = duel(&[(&a, 10)], &[(&archer, 10)]);
    place(&mut field, 0, 4, 4);
    place(&mut field, 1, WALL_COLUMN + 2, 4);
    assert_eq!(out, field.damage_range(&field.stacks()[1], &field.stacks()[0], true));
}

#[test]
fn ai_attackers_batter_and_defenders_hold_the_wall() {
    let a = unit("a");
    let mut b = siege(1, &[(&a, 10)], &[(&a, 10)]);
    place(&mut b, 0, WALL_COLUMN - 1, 4);
    assert!(matches!(choose_action(&b), Action::Batter { .. }));
    b.apply(choose_action(&b)).unwrap();
    // The defender stays on or behind the wall line.
    let action = choose_action(&b);
    match action {
        Action::Move(h) => assert!(to_offset(h).0 >= WALL_COLUMN),
        Action::Defend => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn ai_sieges_finish_with_legal_moves() {
    let archer = with("archer", &[Ability::Ranged]);
    let flyer = with("flyer", &[Ability::Flying]);
    let giant = with("giant", &[Ability::Large]);
    let a = unit("a");
    for level in 1..=3 {
        for seed in 0..12u64 {
            let attackers = [(&a, 12 + seed as u32), (&giant, 3), (&archer, 6), (&flyer, 2)];
            let defenders = [(&a, 8), (&archer, 4 + seed as u32 % 3), (&giant, 1)];
            let all = [&a, &archer, &flyer, &giant];
            let mut b = Battle::new(side(&attackers, None), side(&defenders, None), &lookup(&all), seed)
                .unwrap()
                .with_fort(2)
                .with_siege(level);
            let mut steps = 0;
            while b.outcome().is_none() {
                let action = choose_action(&b);
                assert!(b.legal_actions().contains(&action), "illegal {action:?}");
                if let Some(stack) = b.active().and_then(|id| b.stack(id)) {
                    if stack.side == Side::Defender {
                        if let Action::Move(h) | Action::Attack { from: h, .. } = action {
                            assert!(to_offset(h).0 >= WALL_COLUMN, "defender left the walls");
                        }
                    }
                }
                b.apply(action).unwrap();
                steps += 1;
                assert!(steps < 5000, "level {level} seed {seed} stalls");
            }
        }
    }
}

#[test]
fn every_legal_siege_action_is_accepted() {
    let a = unit("a");
    let giant = with("giant", &[Ability::Large]);
    let mut b = siege(3, &[(&a, 10), (&giant, 2)], &[(&a, 10)]);
    place(&mut b, 0, WALL_COLUMN - 2, 4);
    for _ in 0..30 {
        if b.outcome().is_some() {
            break;
        }
        for action in b.legal_actions() {
            assert!(b.clone().apply(action.clone()).is_ok(), "{action:?} refused");
        }
        b.apply(choose_action(&b)).unwrap();
    }
}

