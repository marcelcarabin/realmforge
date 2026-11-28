//! Turn order, rounds and the end of battle.
//!
//! At the start of each round stacks are ordered by speed, fastest first. Among equal speeds
//! the sides alternate, attacker first, each side's stacks in army-slot order. Speed changes
//! during a round affect movement at once but order only from the next round. A stack that
//! waits acts again after everyone else, waiters keeping the order in which they waited.
//!
//! `Regenerate` heals a quarter of the creature's maximum hit points (rounded up) of the top
//! creature, once per round, when the stack's turn starts. It stops working after
//! [`REGENERATION_ROUNDS`] rounds, so that regenerators cannot outheal each other forever:
//! from then on every blow makes lasting progress.

use crate::event::BattleEvent;
use crate::state::{
    Battle, BattleOutcome, Ending, Side, StackId, REGENERATION_ROUNDS, ROUND_LIMIT,
};
use realm_core::{Ability, Army, Stack};

impl Battle {
    /// Makes the next stack active, opening new rounds as needed.
    pub(crate) fn advance_turn(&mut self, events: &mut Vec<BattleEvent>) {
        self.active = None;
        while self.outcome.is_none() {
            let Some(id) = self.queue.pop_front().or_else(|| self.waiting.pop_front()) else {
                if self.round > 0 {
                    self.run_machines(events);
                }
                if self.outcome.is_none() {
                    self.start_round(events);
                }
                continue;
            };
            let stack = &mut self.stacks[id.0];
            if !stack.alive() {
                continue;
            }
            if stack.stats.has(Ability::Regenerate)
                && !stack.regenerated
                && self.round <= REGENERATION_ROUNDS
            {
                stack.regenerated = true;
                let full = stack.stats.hit_points;
                let quarter = full / 4 + i32::from(full % 4 != 0);
                let amount = quarter.min(full - stack.top_hp);
                if amount > 0 {
                    stack.top_hp += amount;
                    events.push(BattleEvent::Regenerated { stack: id, amount });
                }
            }
            if stack.stunned {
                stack.stunned = false;
                events.push(BattleEvent::TurnSkipped { stack: id });
                continue;
            }
            if self.shaken(id) {
                events.push(BattleEvent::Shaken { stack: id });
                continue;
            }
            self.active = Some(id);
            return;
        }
    }

    /// Ends the active stack's turn after it moved, struck or defended: high morale may give
    /// it another action at once.
    pub(crate) fn end_turn(&mut self, id: StackId, events: &mut Vec<BattleEvent>) {
        if self.outcome.is_none() && self.spirited(id) {
            self.queue.push_front(id);
            events.push(BattleEvent::Spirited { stack: id });
        }
        self.advance_turn(events);
    }

    fn start_round(&mut self, events: &mut Vec<BattleEvent>) {
        if self.round >= ROUND_LIMIT {
            self.finish(Side::Defender, Ending::RoundLimit, events);
            return;
        }
        if self.round >= 1 {
            self.siege_volley(events);
            if self.outcome.is_some() {
                return;
            }
        }
        self.round += 1;
        events.push(BattleEvent::RoundStarted { round: self.round });
        let first_round = self.round == 1;
        for stack in &mut self.stacks {
            stack.defending = false;
            stack.waited = false;
            stack.retaliated = false;
            stack.regenerated = false;
            stack.morale_checked = false;
            if first_round {
                continue;
            }
            for buff in &mut stack.buffs {
                buff.rounds_left = buff.rounds_left.saturating_sub(1);
                if buff.rounds_left == 0 && stack.count > 0 {
                    events.push(BattleEvent::BuffExpired {
                        stack: stack.id,
                        kind: buff.kind,
                    });
                }
            }
            stack.buffs.retain(|b| b.rounds_left > 0);
        }
        for hero in self.heroes.iter_mut().flatten() {
            hero.has_cast = false;
        }
        self.queue = self.turn_order().into();
        self.waiting.clear();
    }

    /// Living stacks in acting order for a new round.
    fn turn_order(&self) -> Vec<StackId> {
        let mut keyed: Vec<_> = self
            .stacks
            .iter()
            .filter(|s| s.alive() && !s.is_machine())
            .map(|s| {
                // Position among same-side, same-speed stacks; ids follow slot order.
                let rank = self
                    .living(s.side)
                    .filter(|o| o.speed() == s.speed() && o.id < s.id)
                    .count();
                ((-i64::from(s.speed()), rank, s.side.index()), s.id)
            })
            .collect();
        keyed.sort();
        keyed.into_iter().map(|(_, id)| id).collect()
    }

    /// Ends the battle if a side has been wiped out. `if_both` wins should neither survive.
    pub(crate) fn check_elimination(&mut self, if_both: Side, events: &mut Vec<BattleEvent>) {
        // War machines cannot hold the field alone.
        let attacker = self.creatures(Side::Attacker).next().is_some();
        let defender = self.creatures(Side::Defender).next().is_some();
        let winner = match (attacker, defender) {
            (true, true) => return,
            (true, false) => Side::Attacker,
            (false, true) => Side::Defender,
            (false, false) => if_both,
        };
        self.finish(winner, Ending::Eliminated, events);
    }

    pub(crate) fn finish(&mut self, winner: Side, ending: Ending, events: &mut Vec<BattleEvent>) {
        let mut survivors = [Army::default(), Army::default()];
        let mut machines_left = [Vec::new(), Vec::new()];
        let mut experience = 0u64;
        for s in &self.stacks {
            if let Some(kind) = s.machine {
                if s.alive() {
                    machines_left[s.side.index()].push(kind);
                }
                continue;
            }
            if s.alive() {
                survivors[s.side.index()].slots[s.slot] = Some(Stack {
                    unit: s.stats.id.clone(),
                    count: s.count,
                });
            }
            if s.side != winner {
                let dead = u64::from(s.initial_count - s.count);
                let hp = u64::from(s.stats.hit_points.unsigned_abs());
                experience = experience.saturating_add(dead.saturating_mul(hp));
            }
        }
        let outcome = BattleOutcome {
            winner,
            ending,
            survivors,
            experience,
            machines_left,
            focus_left: [self.focus(Side::Attacker), self.focus(Side::Defender)],
        };
        self.active = None;
        self.queue.clear();
        self.waiting.clear();
        self.outcome = Some(outcome);
        events.push(BattleEvent::BattleEnded { winner, ending });
    }
}
