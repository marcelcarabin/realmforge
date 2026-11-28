//! Where a stack can go.

use crate::field::{all_hexes, in_bounds, index, CELLS};
use crate::state::{Battle, BattleStack, StackId};
use realm_core::{Ability, Hex};
use std::collections::VecDeque;

impl Battle {
    /// True if `stack` could stand with its front at `front`: on the field, clear of
    /// obstacles and of other living stacks.
    pub(crate) fn can_stand(&self, stack: &BattleStack, front: Hex) -> bool {
        self.terrain_allows(stack, front)
            && stack
                .footprint_at(front)
                .all(|h| self.stack_at(h).is_none_or(|o| o.id == stack.id))
    }

    /// Like `can_stand`, ignoring other stacks.
    pub(crate) fn terrain_allows(&self, stack: &BattleStack, front: Hex) -> bool {
        stack
            .footprint_at(front)
            .all(|h| in_bounds(h) && !self.obstacles.contains(&h) && self.siege_allows(stack.side, h))
    }

    /// Front hexes the stack can move to this turn, nearest first; excludes where it is.
    pub fn reachable(&self, id: StackId) -> Vec<Hex> {
        let Some(stack) = self.stack(id).filter(|s| s.alive()) else {
            return Vec::new();
        };
        let range = stack.speed().unsigned_abs();
        if stack.stats.has(Ability::Flying) {
            let mut hexes: Vec<Hex> = all_hexes()
                .filter(|&h| h != stack.position && stack.position.distance(h) <= range)
                .filter(|&h| self.can_stand(stack, h))
                .collect();
            hexes.sort_by_key(|&h| (stack.position.distance(h), h));
            return hexes;
        }
        self.walk(stack).order
    }

    /// The hexes passed through to reach `to`, both ends included. `to` must be reachable.
    pub(crate) fn path_to(&self, stack: &BattleStack, to: Hex) -> Vec<Hex> {
        if stack.stats.has(Ability::Flying) || to == stack.position {
            return vec![stack.position, to];
        }
        let walk = self.walk(stack);
        let mut path = vec![to];
        let mut at = to;
        while let Some(previous) = walk.came_from[index(at)] {
            path.push(previous);
            at = previous;
        }
        path.reverse();
        path
    }

    /// Breadth-first search limited to the stack's speed.
    fn walk(&self, stack: &BattleStack) -> Walk {
        let range = stack.speed().unsigned_abs();
        let mut came_from = [None; CELLS];
        let mut steps = [None; CELLS];
        let mut order = Vec::new();
        let mut frontier = VecDeque::from([stack.position]);
        steps[index(stack.position)] = Some(0u32);
        while let Some(at) = frontier.pop_front() {
            let Some(done) = steps[index(at)].filter(|&d| d < range) else {
                continue;
            };
            // Wading into a moat ends the move.
            if at != stack.position && self.in_moat(stack, at) {
                continue;
            }
            for next in at.neighbors() {
                if !self.can_stand(stack, next) || steps[index(next)].is_some() {
                    continue;
                }
                steps[index(next)] = Some(done + 1);
                came_from[index(next)] = Some(at);
                order.push(next);
                frontier.push_back(next);
            }
        }
        Walk { came_from, order }
    }
}

struct Walk {
    came_from: [Option<Hex>; CELLS],
    order: Vec<Hex>,
}
