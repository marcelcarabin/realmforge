//! The battle computer player: greedy, one action ahead, no randomness.
//!
//! A blow is scored as expected creatures killed (fractions included) times the victim's tier.
//! In order of preference the AI:
//! 1. casts a spell if it scores more than the active stack's best attack: damage counts the
//!    creatures killed (damage to its own side counts against it), healing the creatures
//!    restored, and a stun the best blow the target could otherwise strike;
//! 2. shoots the best-scoring target;
//! 3. makes the best-scoring melee attack in reach, preferring the more valuable target and
//!    then the spot touching fewer other enemies;
//! 4. walks towards the nearest place from which it could attack, else defends.
//!
//! Sieges change steps 3 and 4: see `siege::ai`.
//!
//! It never waits, retreats, or uses buff spells.

use crate::actions::Action;
use crate::field::{all_hexes, index, CELLS};
use crate::siege;
use crate::spells::spell_power;
use crate::state::{Battle, BattleStack, Side};
use realm_core::{Ability, Hex, SpellEffect};
use std::cmp::Reverse;
use std::collections::VecDeque;

/// Fixed-point factor for fractional kills.
const SCALE: i128 = 1000;

/// Chooses an action for the active stack; always one of [`Battle::legal_actions`].
/// Returns `Defend` if the battle is already over (and `apply` will then refuse it).
pub fn choose_action(battle: &Battle) -> Action {
    let Some(stack) = battle.active_stack() else {
        return Action::Defend;
    };
    let attack = best_shot(battle, stack).or_else(|| best_melee(battle, stack));
    let attack_score = attack.as_ref().map_or(0, |(score, _)| *score);
    if let Some((score, cast)) = best_cast(battle, stack.side) {
        if score > attack_score {
            return cast;
        }
    }
    match attack {
        Some((_, action)) => action,
        None => siege::ai::plan(battle, stack).unwrap_or_else(|| advance(battle, stack)),
    }
}

/// Expected kills times tier, times [`SCALE`], for `damage` against `target`.
fn score(target: &BattleStack, damage: u64) -> i128 {
    let dealt = i128::from(damage).min(i128::from(target.total_hp()));
    // Whole kills use the real wound state; the remainder counts as a fraction of one.
    let whole = target.kills_from(damage);
    let hp = i128::from(target.stats.hit_points);
    let fraction = (dealt * SCALE / hp).max(i128::from(whole) * SCALE);
    fraction.min(i128::from(target.count) * SCALE) * i128::from(target.stats.tier.max(1))
}

/// How much a target matters regardless of this particular blow.
fn threat(target: &BattleStack) -> i128 {
    i128::from(target.total_hp()) * i128::from(target.stats.tier.max(1))
}

fn expected_blow(battle: &Battle, from: &BattleStack, to: &BattleStack, shot: bool) -> u64 {
    let (low, high) = battle.damage_range(from, to, shot);
    low / 2 + high / 2 + (low % 2 + high % 2) / 2
}

fn best_shot(battle: &Battle, stack: &BattleStack) -> Option<(i128, Action)> {
    if !stack.can_shoot() {
        return None;
    }
    battle
        .living(stack.side.opponent())
        .map(|t| {
            let value = score(t, expected_blow(battle, stack, t, true));
            (value, threat(t), Reverse(t.id))
        })
        .max()
        .map(|(value, _, Reverse(target))| (value, Action::Shoot { target }))
}

fn best_melee(battle: &Battle, stack: &BattleStack) -> Option<(i128, Action)> {
    let mut spots = vec![stack.position];
    spots.extend(battle.reachable(stack.id));
    spots.retain(|&h| siege::ai::may_stand(battle, stack, h));
    let mut best = None;
    for target in battle.living(stack.side.opponent()) {
        let value = score(target, expected_blow(battle, stack, target, false));
        // `spots` is nearest first, so ties go to the shortest walk.
        for (order, &from) in spots.iter().enumerate() {
            if !stack.adjacent_from(from, target) {
                continue;
            }
            let exposure = battle
                .living(stack.side.opponent())
                .filter(|e| e.id != target.id && stack.adjacent_from(from, e))
                .count();
            let key = (
                value,
                threat(target),
                Reverse(exposure),
                Reverse(order),
                Reverse(target.id),
            );
            if best.as_ref().is_none_or(|(k, _)| key > *k) {
                let action = Action::Attack {
                    target: target.id,
                    from,
                };
                best = Some((key, action));
            }
        }
    }
    best.map(|(key, action)| (key.0, action))
}

/// The most profitable damage, healing or stun spell, if any does more good than harm.
fn best_cast(battle: &Battle, side: Side) -> Option<(i128, Action)> {
    let arcana = battle.heroes[side.index()].as_ref()?.attributes.arcana;
    let mut best: Option<(i128, i32, Action)> = None;
    for spell in battle.spells(side) {
        if battle.castable(side, &spell.id).is_err() {
            continue;
        }
        for target in battle.spell_aims(spell) {
            let victims = battle.spell_victims(side, spell, target);
            let value = match spell.effect {
                SpellEffect::Damage { base, per_arcana } => {
                    let power = spell_power(base, per_arcana, arcana);
                    cast_value(battle, side, &victims, power)
                }
                SpellEffect::Heal { base, per_arcana } => {
                    let power = spell_power(base, per_arcana, arcana);
                    victims
                        .iter()
                        .filter_map(|&id| battle.stack(id))
                        .map(|v| heal_value(v, power))
                        .sum()
                }
                SpellEffect::Stun => victims
                    .iter()
                    .filter_map(|&id| battle.stack(id))
                    .map(|v| stun_value(battle, v))
                    .sum(),
                _ => 0,
            };
            // Equal results go to the cheaper spell.
            let better = best
                .as_ref()
                .is_none_or(|(v, cost, _)| value > *v || (value == *v && spell.focus_cost < *cost));
            if value > 0 && better {
                let action = Action::Cast {
                    spell: spell.id.clone(),
                    target,
                };
                best = Some((value, spell.focus_cost, action));
            }
        }
    }
    best.map(|(value, _, action)| (value, action))
}

/// Creatures a heal would restore (fractions included) times their tier.
fn heal_value(target: &BattleStack, power: u64) -> i128 {
    let hp = i128::from(target.stats.hit_points);
    let missing = i128::from(target.initial_count) * hp - i128::from(target.total_hp());
    i128::from(power).min(missing) * SCALE / hp * i128::from(target.stats.tier.max(1))
}

/// What stunning `target` saves: its best melee blow against the other side.
fn stun_value(battle: &Battle, target: &BattleStack) -> i128 {
    if target.stunned {
        return 0;
    }
    battle
        .living(target.side.opponent())
        .map(|t| score(t, expected_blow(battle, target, t, false)))
        .max()
        .unwrap_or(0)
}

fn cast_value(battle: &Battle, side: Side, victims: &[crate::state::StackId], power: u64) -> i128 {
    victims
        .iter()
        .filter_map(|&id| battle.stack(id))
        .map(|v| {
            let value = score(v, power);
            if v.side == side {
                -value
            } else {
                value
            }
        })
        .sum()
}

/// Moves along the shortest route towards a hex from which an enemy could be struck.
fn advance(battle: &Battle, stack: &BattleStack) -> Action {
    let touches_enemy = |h: Hex| {
        battle
            .living(stack.side.opponent())
            .any(|e| stack.adjacent_from(h, e))
    };
    let mut goals: Vec<Hex> = all_hexes()
        .filter(|&h| battle.can_stand(stack, h) && touches_enemy(h))
        .collect();
    if goals.is_empty() {
        // Every attack spot is taken: close in anyway.
        goals = all_hexes()
            .filter(|&h| battle.terrain_allows(stack, h) && touches_enemy(h))
            .collect();
    }
    advance_to(battle, stack, &goals)
}

/// Moves along the shortest route towards the nearest of `goals`, else defends.
pub(crate) fn advance_to(battle: &Battle, stack: &BattleStack, goals: &[Hex]) -> Action {
    let flying = stack.stats.has(Ability::Flying);
    let routes = (!flying).then(|| walking_distances(battle, stack, goals));
    let remaining = |h: Hex| match &routes {
        Some(field) => field[index(h)],
        None => goals.iter().map(|g| g.distance(h)).min(),
    };
    let here = remaining(stack.position);
    battle
        .reachable(stack.id)
        .into_iter()
        .filter_map(|h| remaining(h).map(|d| (d, stack.position.distance(h), h)))
        .min()
        .filter(|&(d, _, _)| here.is_none_or(|now| d < now))
        .map_or(Action::Defend, |(_, _, h)| Action::Move(h))
}

/// Steps from each hex to the nearest goal around obstacles. Other stacks are ignored, since
/// they move.
pub(crate) fn walking_distances(battle: &Battle, stack: &BattleStack, goals: &[Hex]) -> [Option<u32>; CELLS] {
    let mut distance = [None; CELLS];
    let mut frontier = VecDeque::new();
    for &goal in goals {
        distance[index(goal)] = Some(0);
        frontier.push_back((goal, 0));
    }
    while let Some((at, steps)) = frontier.pop_front() {
        for next in at.neighbors() {
            if battle.terrain_allows(stack, next) && distance[index(next)].is_none() {
                distance[index(next)] = Some(steps + 1);
                frontier.push_back((next, steps + 1));
            }
        }
    }
    distance
}
