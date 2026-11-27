use super::*;
use SpellEffect::*;
use SpellTarget::*;

fn cast(id: &str, target: CastTarget) -> Action {
    Action::Cast {
        spell: SpellId::new(id),
        target,
    }
}

#[test]
fn casting_costs_focus_scales_with_arcana_and_is_once_per_round() {
    let a = unit("a");
    let bolt = spell(
        "bolt",
        Enemy,
        Damage {
            base: 10,
            per_arcana: 5,
        },
    );
    let mut battle = with_heroes(&[(&a, 10)], caster(3, 12, vec![bolt]), &[(&a, 10)], None);
    let action = cast("bolt", CastTarget::Stack(StackId(1)));
    let events = battle.apply(action.clone()).unwrap();
    assert!(events.contains(&BattleEvent::Damaged {
        stack: StackId(1),
        damage: 25,
        killed: 2
    }));
    assert_eq!(battle.focus(Side::Attacker), Some(7));
    assert_eq!(active(&battle), 0, "casting keeps the turn");
    assert_eq!(battle.apply(action.clone()), Err(ActionError::AlreadyCast));
    assert!(!battle
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    battle.apply(Action::Defend).unwrap();
    battle.apply(Action::Defend).unwrap();
    battle.apply(action.clone()).unwrap();
    assert_eq!(battle.focus(Side::Attacker), Some(2));
    battle.apply(Action::Defend).unwrap();
    battle.apply(Action::Defend).unwrap();
    assert_eq!(battle.apply(action), Err(ActionError::NotEnoughFocus));
}

#[test]
fn spell_errors() {
    let a = unit("a");
    let bolt = spell(
        "bolt",
        Enemy,
        Damage {
            base: 1,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(&[(&a, 1)], caster(0, 99, vec![bolt]), &[(&a, 1)], None);
    assert_eq!(
        battle.apply(cast("nope", CastTarget::All)),
        Err(ActionError::UnknownSpell)
    );
    for target in [
        CastTarget::All,
        CastTarget::Stack(StackId(0)),
        CastTarget::Stack(StackId(9)),
    ] {
        assert_eq!(
            battle.apply(cast("bolt", target)),
            Err(ActionError::BadSpellTarget)
        );
    }
    assert_eq!(battle.focus(Side::Attacker), Some(99));
    battle.apply(Action::Defend).unwrap();
    assert_eq!(
        battle.apply(cast("bolt", CastTarget::All)),
        Err(ActionError::NoHero)
    );
}

#[test]
fn spellproof_cannot_be_targeted_and_area_spells_skip_it() {
    let a = unit("a");
    let proof = with("p", &[Ability::Spellproof]);
    let bolt = spell(
        "bolt",
        Enemy,
        Damage {
            base: 15,
            per_arcana: 0,
        },
    );
    let storm = spell(
        "storm",
        AllEnemies,
        Damage {
            base: 15,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(
        &[(&a, 1)],
        caster(0, 99, vec![bolt, storm]),
        &[(&proof, 5), (&a, 5)],
        None,
    );
    assert!(!battle
        .legal_actions()
        .contains(&cast("bolt", CastTarget::Stack(StackId(1)))));
    assert_eq!(
        battle.apply(cast("bolt", CastTarget::Stack(StackId(1)))),
        Err(ActionError::BadSpellTarget)
    );
    battle.apply(cast("storm", CastTarget::All)).unwrap();
    assert_eq!((battle.stacks[1].count, battle.stacks[2].count), (5, 4));
}

#[test]
fn healing_revives_up_to_the_starting_count() {
    let a = unit("a");
    let mend = spell(
        "mend",
        Ally,
        Heal {
            base: 1000,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(&[(&a, 8)], caster(0, 99, vec![mend]), &[(&a, 1)], None);
    battle.stacks[0].take_damage(35);
    let events = battle
        .apply(cast("mend", CastTarget::Stack(StackId(0))))
        .unwrap();
    assert!(events.contains(&BattleEvent::Healed {
        stack: StackId(0),
        amount: 35,
        revived: 3
    }));
    assert_eq!((battle.stacks[0].count, battle.stacks[0].top_hp), (8, 10));
}

#[test]
fn buffs_last_longer_with_arcana_refresh_and_expire() {
    let a = unit("a");
    let haste = spell(
        "haste",
        Ally,
        BuffSpeed {
            amount: 3,
            rounds: 1,
        },
    );
    let mut battle = with_heroes(&[(&a, 1)], caster(4, 99, vec![haste]), &[(&a, 1)], None);
    battle
        .apply(cast("haste", CastTarget::Stack(StackId(0))))
        .unwrap();
    assert_eq!(battle.stacks[0].speed(), 8);
    assert_eq!(battle.stacks[0].buffs[0].rounds_left, 2);
    let mut expired = Vec::new();
    for _ in 0..4 {
        let events = battle.apply(Action::Defend).unwrap();
        expired.extend(
            events
                .into_iter()
                .filter(|e| matches!(e, BattleEvent::BuffExpired { .. })),
        );
        if battle.round() == 2 {
            assert_eq!(battle.stacks[0].speed(), 8);
        }
    }
    assert_eq!(battle.round(), 3);
    assert_eq!(battle.stacks[0].speed(), 5);
    assert_eq!(expired.len(), 1);
}

#[test]
fn recasting_does_not_stack_and_attack_buffs_raise_damage() {
    let a = unit("a");
    let edge = spell(
        "edge",
        Ally,
        BuffAttack {
            amount: 5,
            rounds: 3,
        },
    );
    let mut battle = with_heroes(&[(&a, 10)], caster(0, 99, vec![edge]), &[(&a, 10)], None);
    for _ in 0..2 {
        battle
            .apply(cast("edge", CastTarget::Stack(StackId(0))))
            .unwrap();
        battle.apply(Action::Defend).unwrap();
        battle.apply(Action::Defend).unwrap();
    }
    assert_eq!(battle.stacks[0].buffs.len(), 1);
    assert_eq!(
        battle.damage_range(&battle.stacks[0], &battle.stacks[1], false),
        (24, 48)
    );
}

#[test]
fn stun_skips_exactly_one_turn() {
    let a = unit("a");
    let daze = spell("daze", Enemy, Stun);
    let mut battle = with_heroes(&[(&a, 1)], caster(0, 99, vec![daze]), &[(&a, 1)], None);
    battle
        .apply(cast("daze", CastTarget::Stack(StackId(1))))
        .unwrap();
    let events = battle.apply(Action::Defend).unwrap();
    assert!(events.contains(&BattleEvent::TurnSkipped { stack: StackId(1) }));
    assert_eq!((battle.round(), active(&battle)), (2, 0));
    battle.apply(Action::Defend).unwrap();
    assert_eq!(active(&battle), 1);
}

#[test]
fn hex_spells_hit_both_sides_and_can_kill_the_active_stack() {
    let a = unit("a");
    let quake = spell(
        "quake",
        Hex,
        Damage {
            base: 100,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(
        &[(&a, 1), (&a, 1)],
        caster(0, 99, vec![quake]),
        &[(&a, 1), (&a, 1)],
        None,
    );
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 2, 8, 5);
    battle
        .apply(cast("quake", CastTarget::Hex(at(7, 5))))
        .unwrap();
    assert!(!battle.stacks[0].alive() && !battle.stacks[2].alive());
    assert_ne!(battle.active(), Some(StackId(0)));
    assert!(battle.outcome().is_none());
}

#[test]
fn if_an_area_spell_destroys_everyone_the_caster_loses() {
    let a = unit("a");
    let quake = spell(
        "quake",
        Hex,
        Damage {
            base: 100,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(&[(&a, 1)], caster(0, 99, vec![quake]), &[(&a, 1)], None);
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 1, 7, 5);
    battle
        .apply(cast("quake", CastTarget::Hex(at(6, 5))))
        .unwrap();
    assert_eq!(battle.outcome().unwrap().winner, Side::Defender);
}
