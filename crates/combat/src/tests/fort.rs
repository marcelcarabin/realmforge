//! Sieges of fortified towns.

use super::*;
use crate::field::to_offset;
use std::collections::{HashSet, VecDeque};

fn battle(seed: u64, bonus: i32, defender: &UnitStats) -> Battle {
    let attacker = unit("attacker");
    Battle::new(
        side(&[(&attacker, 10)], None),
        side(&[(defender, 10)], None),
        &lookup(&[&attacker, defender]),
        seed,
    )
    .expect("setup")
    .with_fort(bonus)
}

#[test]
fn the_fort_protects_the_defender_only() {
    let guard = unit("guard");
    let open = battle(3, 0, &guard);
    let walled = battle(3, 5, &guard);
    let range = |b: &Battle, from: usize, to: usize| {
        b.damage_range(&b.stacks()[from], &b.stacks()[to], false)
    };
    assert!(range(&walled, 0, 1).1 < range(&open, 0, 1).1);
    assert_eq!(range(&walled, 1, 0), range(&open, 1, 0));
    assert_eq!(walled.fort_bonus(Side::Defender), 5);
    assert_eq!(walled.fort_bonus(Side::Attacker), 0);
}

#[test]
fn walls_are_obstacles_and_an_open_field_has_none() {
    let guard = unit("guard");
    assert!(battle(3, 0, &guard).walls().is_empty());
    let walled = battle(3, 2, &guard);
    assert!(!walled.walls().is_empty());
    assert!(walled
        .walls()
        .iter()
        .all(|w| walled.obstacles().contains(w)));
}

/// However the other obstacles fall, even two-hex creatures can get from one end of a
/// fortified field to the other.
#[test]
fn no_layout_seals_the_walls() {
    let big = with("giant", &[Ability::Large]);
    for seed in 0..300 {
        let battle = battle(seed, 2, &big);
        let defender = &battle.stacks()[1];
        let mut seen = HashSet::from([defender.position]);
        let mut queue = VecDeque::from([defender.position]);
        while let Some(at) = queue.pop_front() {
            for next in at.neighbors() {
                if battle.terrain_allows(defender, next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        assert!(
            seen.iter().any(|&h| to_offset(h).0 <= 2),
            "seed {seed}: the giant is walled in"
        );
    }
}

#[test]
fn a_fortified_battle_still_finishes() {
    let guard = unit("guard");
    for seed in 0..40 {
        let mut b = battle(seed, 2, &guard);
        let mut steps = 0;
        while b.outcome().is_none() {
            let action = choose_action(&b);
            b.apply(action).expect("legal");
            steps += 1;
            assert!(steps < 5000);
        }
    }
}
