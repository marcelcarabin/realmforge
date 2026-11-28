use super::morale::rigged;
use super::*;
use MachineKind::*;

const NONE: (i32, i32, &[MachineKind]) = (0, 0, &[]);

fn machine_id(battle: &Battle, side: Side, kind: MachineKind) -> StackId {
    battle
        .stacks()
        .iter()
        .find(|s| s.side == side && s.machine == Some(kind))
        .expect("machine deployed")
        .id
}

/// Plays `Defend` for every stack until the round number changes.
fn finish_round(battle: &mut Battle) -> Vec<BattleEvent> {
    let round = battle.round();
    let mut events = Vec::new();
    while battle.outcome().is_none() && battle.round() == round {
        events.extend(battle.apply(Action::Defend).unwrap());
    }
    events
}

#[test]
fn machines_stand_at_the_back_edge_and_never_take_turns() {
    let a = unit("a");
    let mut battle = rigged(
        &[(&a, 1)],
        (0, 0, &[QuiverWagon, Thornbow, MendersTent, Thornbow]),
        &[(&a, 100)],
        NONE,
        1,
    );
    let machines: Vec<_> = battle.stacks().iter().filter(|s| s.is_machine()).collect();
    // Duplicates are dropped.
    assert_eq!(machines.len(), 3);
    for m in &machines {
        assert_eq!(field::to_offset(m.position).0, 0);
        assert!(m.stats.has(Ability::Spellproof));
    }
    for _ in 0..6 {
        let id = battle.active().unwrap();
        assert!(!battle.stack(id).unwrap().is_machine());
        battle.apply(Action::Defend).unwrap();
    }
}

#[test]
fn the_thornbow_shoots_the_strongest_enemy_each_round() {
    let a = unit("a");
    let mut big = unit("big");
    big.tier = 4;
    let mut battle = rigged(
        &[(&a, 1)],
        (0, 0, &[Thornbow]),
        &[(&a, 5), (&big, 5)],
        NONE,
        3,
    );
    let bow = machine_id(&battle, Side::Attacker, Thornbow);
    let events = finish_round(&mut battle);
    let fired = events
        .iter()
        .position(|e| *e == BattleEvent::MachineWorked { stack: bow });
    let fired = fired.expect("the thornbow worked");
    assert_eq!(
        events[fired + 1],
        BattleEvent::Attacked {
            attacker: bow,
            target: StackId(2),
            kind: AttackKind::Shot
        }
    );
    let BattleEvent::Damaged { stack, damage, .. } = events[fired + 2] else {
        panic!()
    };
    assert_eq!(stack, StackId(2));
    // 10..16 at a gap of +5 (10 attack against 5 defense, the target is defending: +3).
    assert!((10..=19).contains(&damage), "{damage}");
    // It works again the next round.
    let events = finish_round(&mut battle);
    assert!(events.contains(&BattleEvent::MachineWorked { stack: bow }));
}

#[test]
fn the_menders_tent_heals_the_front_wounded_stack() {
    let mut a = unit("a");
    a.hit_points = 60;
    let mut battle = rigged(
        &[(&a, 3), (&a, 3)],
        (0, 0, &[MendersTent]),
        &[(&a, 1)],
        NONE,
        3,
    );
    let tent = machine_id(&battle, Side::Attacker, MendersTent);
    place(&mut battle, 0, 2, 0);
    place(&mut battle, 1, 4, 2);
    battle.stacks[0].top_hp = 10;
    battle.stacks[1].top_hp = 50;
    let events = finish_round(&mut battle);
    // Stack 1 is further forward; it is only 10 short, so it gets 10.
    let at = events
        .iter()
        .position(|e| *e == BattleEvent::MachineWorked { stack: tent });
    let at = at.expect("the tent worked");
    assert_eq!(
        events[at + 1],
        BattleEvent::Healed {
            stack: StackId(1),
            amount: 10,
            revived: 0
        }
    );
    assert_eq!(battle.stacks()[1].top_hp, 60);
    // Next round the other stack's turn comes.
    finish_round(&mut battle);
    assert_eq!(battle.stacks()[0].top_hp, 10 + MENDING);
}

#[test]
fn the_quiver_wagon_keeps_shooters_supplied_while_it_stands() {
    let archer = with("archer", &[Ability::Ranged]);
    let a = unit("a");
    let mut battle = rigged(
        &[(&archer, 1)],
        (0, 0, &[QuiverWagon]),
        &[(&a, 50)],
        NONE,
        3,
    );
    let wagon = machine_id(&battle, Side::Attacker, QuiverWagon);
    let shots = battle.stacks()[0].shots_left;
    battle.apply(Action::Shoot { target: StackId(1) }).unwrap();
    assert_eq!(battle.stacks()[0].shots_left, shots);
    finish_round(&mut battle);
    // Once the wagon burns, shots are counted again.
    let full = battle.stacks()[wagon.0].total_hp();
    battle.hurt(wagon, full as u64, &mut Vec::new());
    battle.apply(Action::Shoot { target: StackId(1) }).unwrap();
    assert_eq!(battle.stacks()[0].shots_left, shots - 1);
}

#[test]
fn machines_never_strike_back_and_cannot_hold_the_field_alone() {
    let a = unit("a");
    let mut battle = rigged(
        &[(&a, 1)],
        NONE,
        &[(&a, 1)],
        (0, 0, &[Thornbow, MendersTent]),
        3,
    );
    let bow = machine_id(&battle, Side::Defender, Thornbow);
    let tent = machine_id(&battle, Side::Defender, MendersTent);
    let bow_hex = battle.stacks()[bow.0].position;
    // Beside the bow, which stands on row 3 of the back column.
    place(&mut battle, 0, 13, 3);
    let from = battle.stacks()[0].position;
    assert!(battle.stacks()[0].position.distance(bow_hex) == 1);
    let events = battle.apply(Action::Attack { target: bow, from }).unwrap();
    assert!(!events.iter().any(|e| matches!(
        e,
        BattleEvent::Attacked {
            kind: AttackKind::Retaliation,
            ..
        }
    )));
    // Destroy the tent and the only creature stack: the attacker wins.
    let full = battle.stacks()[tent.0].total_hp();
    battle.hurt(tent, full as u64, &mut Vec::new());
    let mut events = Vec::new();
    battle.hurt(StackId(1), 1_000, &mut events);
    battle.check_elimination(Side::Attacker, &mut events);
    let outcome = battle.outcome().expect("over");
    assert_eq!(outcome.winner, Side::Attacker);
    assert_eq!(outcome.machines_left, [vec![], vec![Thornbow]]);
    // Machines are not creatures: they never show up among the survivors.
    assert!(outcome.survivors[1].is_empty());
}

#[test]
fn the_battle_ai_plays_through_battles_with_machines_and_morale() {
    let a = unit("a");
    let archer = with("archer", &[Ability::Ranged]);
    let all = [Thornbow, MendersTent, QuiverWagon];
    for seed in 0..5 {
        let mut battle = rigged(
            &[(&a, 20), (&archer, 10)],
            (2, 2, &all),
            &[(&a, 25), (&archer, 10)],
            (-2, 1, &all),
            seed,
        );
        let mut steps = 0;
        while battle.outcome().is_none() {
            let action = choose_action(&battle);
            battle.apply(action).expect("legal");
            steps += 1;
            assert!(steps < 10_000);
        }
    }
}
