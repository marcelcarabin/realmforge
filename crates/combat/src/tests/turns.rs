use super::*;

fn speedy(id: &str, speed: i32) -> UnitStats {
    let mut s = unit(id);
    s.speed = speed;
    s
}

#[test]
fn faster_first_and_ties_alternate_sides() {
    let slow = speedy("slow", 3);
    let fast = speedy("fast", 8);
    let mut battle = duel(
        &[(&slow, 1), (&slow, 1), (&fast, 1)],
        &[(&slow, 1), (&slow, 1)],
    );
    let mut order = Vec::new();
    for _ in 0..5 {
        order.push(active(&battle));
        battle.apply(Action::Defend).unwrap();
    }
    assert_eq!(order, [2, 0, 3, 1, 4]);
    assert_eq!(battle.round(), 2);
}

#[test]
fn waiting_moves_to_the_end_of_the_round_once() {
    let (a, b, c) = (speedy("a", 9), speedy("b", 6), speedy("c", 3));
    let mut battle = duel(&[(&a, 1), (&c, 1)], &[(&b, 1)]);
    battle.apply(Action::Wait).unwrap(); // a
    assert_eq!(active(&battle), 2);
    battle.apply(Action::Wait).unwrap(); // b
    assert_eq!(active(&battle), 1);
    battle.apply(Action::Defend).unwrap(); // c
    assert_eq!(active(&battle), 0);
    assert!(!battle.legal_actions().contains(&Action::Wait));
    assert_eq!(battle.apply(Action::Wait), Err(ActionError::AlreadyWaited));
    battle.apply(Action::Defend).unwrap();
    assert_eq!(active(&battle), 2);
    battle.apply(Action::Defend).unwrap();
    assert_eq!((battle.round(), active(&battle)), (2, 0));
    assert!(battle.legal_actions().contains(&Action::Wait));
}

#[test]
fn defending_lowers_damage_until_the_round_ends() {
    let a = unit("a");
    let mut battle = duel(&[(&a, 100)], &[(&a, 100)]);
    battle.apply(Action::Defend).unwrap();
    let range = |b: &Battle| b.damage_range(&b.stacks[1], &b.stacks[0], false);
    assert_eq!(range(&battle), (188, 376)); // gap -2: 94% of 200..400
    battle.apply(Action::Defend).unwrap();
    assert!(!battle.stacks[0].defending);
    assert_eq!(range(&battle), (200, 400));
}

#[test]
fn regenerate_heals_a_quarter_creature_once_per_round() {
    let troll = with("t", &[Ability::Regenerate]);
    let a = speedy("a", 9);
    let mut battle = duel(&[(&a, 1)], &[(&troll, 3)]);
    battle.stacks[1].top_hp = 2;
    let events = battle.apply(Action::Defend).unwrap();
    assert!(events.contains(&BattleEvent::Regenerated {
        stack: StackId(1),
        amount: 3
    }));
    assert_eq!(battle.stacks[1].top_hp, 5);
    // Waiting brings the same turn back without a second heal.
    let events = battle.apply(Action::Wait).unwrap();
    assert!(!events
        .iter()
        .any(|e| matches!(e, BattleEvent::Regenerated { .. })));
    assert_eq!(battle.stacks[1].top_hp, 5);
}

#[test]
fn round_limit_gives_the_defender_the_field() {
    let a = unit("a");
    let mut battle = duel(&[(&a, 1)], &[(&a, 1)]);
    while battle.outcome().is_none() {
        battle.apply(Action::Defend).unwrap();
    }
    let outcome = battle.outcome().unwrap();
    assert_eq!(
        (outcome.winner, outcome.ending),
        (Side::Defender, Ending::RoundLimit)
    );
    assert_eq!(battle.round(), ROUND_LIMIT);
    assert_eq!(battle.apply(Action::Defend), Err(ActionError::BattleOver));
    assert!(battle.legal_actions().is_empty());
}

#[test]
fn retreat_needs_a_hero_and_loses_the_battle() {
    let a = unit("a");
    let mut neutral = duel(&[(&a, 1)], &[(&a, 1)]);
    assert_eq!(neutral.apply(Action::Retreat), Err(ActionError::NoHero));

    let mut battle = with_heroes(&[(&a, 4)], caster(0, 9, vec![]), &[(&a, 2)], None);
    assert!(battle.legal_actions().contains(&Action::Retreat));
    let events = battle.apply(Action::Retreat).unwrap();
    assert!(events.contains(&BattleEvent::Retreated {
        side: Side::Attacker
    }));
    let outcome = battle.outcome().unwrap();
    assert_eq!(
        (outcome.winner, outcome.ending),
        (Side::Defender, Ending::Retreated)
    );
    assert_eq!(outcome.survivors[0].stacks().next().unwrap().count, 4);
    assert_eq!(outcome.focus_left, [Some(9), None]);
    assert_eq!(outcome.experience, 0);
    assert_eq!(battle.active(), None);
}

#[test]
fn regeneration_stops_in_long_battles() {
    let troll = with("t", &[Ability::Regenerate]);
    let mut battle = duel(&[(&troll, 1)], &[(&troll, 1)]);
    while battle.round() < REGENERATION_ROUNDS {
        battle.apply(Action::Defend).unwrap();
    }
    battle.stacks[1].top_hp = 1;
    battle.apply(Action::Defend).unwrap();
    assert_eq!(battle.stacks[1].top_hp, 4, "still heals in the last round");
    battle.stacks[0].top_hp = 1;
    battle.apply(Action::Defend).unwrap();
    assert_eq!(battle.round(), REGENERATION_ROUNDS + 1);
    assert_eq!(battle.stacks[0].top_hp, 1);
}
