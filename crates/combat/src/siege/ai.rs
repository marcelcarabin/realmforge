//! How the battle AI fights a siege.
//!
//! Defenders hold the wall: they shoot, strike whatever they can reach from on or behind
//! the wall line, and otherwise close up behind it towards the nearest attacker. Walking
//! attackers with no way in batter the weakest segment they can reach (the one the catapult
//! is working on, as a rule) or walk up to the wall; once there is a breach they go through.

use crate::actions::Action;
use crate::ai::{advance_to, walking_distances};
use crate::field::{all_hexes, index, to_offset};
use crate::siege::{touches, Siege, GATE_ROW};
use crate::state::{Battle, BattleStack, Side};
use realm_core::{Ability, Hex};

/// False where the AI should not put `stack`: outside the walls, for a defender in a siege.
pub(crate) fn may_stand(battle: &Battle, stack: &BattleStack, front: Hex) -> bool {
    battle.siege.is_none() || stack.side == Side::Attacker || Siege::inside(front)
}

/// What `stack` does in a siege when it has nothing to attack; `None` means the usual
/// advance on the enemy.
pub(crate) fn plan(battle: &Battle, stack: &BattleStack) -> Option<Action> {
    let siege = battle.siege()?;
    match stack.side {
        Side::Defender => Some(hold(battle, stack)),
        Side::Attacker if stack.stats.has(Ability::Flying) || has_route(battle, stack) => None,
        Side::Attacker => Some(storm(battle, stack, siege)),
    }
}

/// Moves closer to the nearest attacker without leaving the walls, else defends.
fn hold(battle: &Battle, stack: &BattleStack) -> Action {
    let enemies: Vec<Hex> = battle
        .living(Side::Attacker)
        .flat_map(|e| e.footprint())
        .collect();
    let gap = |front: Hex| {
        stack
            .footprint_at(front)
            .flat_map(|h| enemies.iter().map(move |e| h.distance(*e)))
            .min()
            .unwrap_or(u32::MAX)
    };
    let here = gap(stack.position);
    battle
        .reachable(stack.id)
        .into_iter()
        .filter(|&h| Siege::inside(h))
        .map(|h| (gap(h), stack.position.distance(h), h))
        .min()
        .filter(|&(d, _, _)| d < here)
        .map_or(Action::Defend, |(_, _, h)| Action::Move(h))
}

/// True if the stack could walk to some enemy, ignoring other stacks.
fn has_route(battle: &Battle, stack: &BattleStack) -> bool {
    let goals: Vec<Hex> = all_hexes()
        .filter(|&h| {
            battle.terrain_allows(stack, h)
                && battle
                    .living(stack.side.opponent())
                    .any(|e| stack.adjacent_from(h, e))
        })
        .collect();
    walking_distances(battle, stack, &goals)[index(stack.position)].is_some()
}

/// Batters the weakest segment in reach, or walks up to the wall.
fn storm(battle: &Battle, stack: &BattleStack, siege: &Siege) -> Action {
    let mut spots = vec![stack.position];
    spots.extend(battle.reachable(stack.id));
    let mut best = None;
    for (i, segment) in siege.segments().iter().enumerate() {
        if !segment.standing() {
            continue;
        }
        let row_gap = (to_offset(segment.hex).1 - GATE_ROW).abs();
        if let Some(order) = spots.iter().position(|&f| touches(stack, f, segment.hex)) {
            let key = (segment.hp, row_gap, order, i);
            if best.as_ref().is_none_or(|(k, _)| key < *k) {
                best = Some((
                    key,
                    Action::Batter {
                        segment: i,
                        from: spots[order],
                    },
                ));
            }
        }
    }
    if let Some((_, action)) = best {
        return action;
    }
    let goals: Vec<Hex> = all_hexes()
        .filter(|&h| !Siege::inside(h) && battle.can_stand(stack, h))
        .filter(|&h| {
            siege
                .segments()
                .iter()
                .any(|s| s.standing() && touches(stack, h, s.hex))
        })
        .collect();
    advance_to(battle, stack, &goals)
}
