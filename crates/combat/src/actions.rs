//! Player choices: listing, validating and applying them.
//!
//! Attacks: a melee blow draws one counter-attack per target per round (any number against
//! `Vigilant` targets) unless the attacker is `Unanswerable`. Shots are never answered.
//! `Cleave` melee attacks also strike an enemy standing on the hex directly beyond the target;
//! that stack does not retaliate. Counter-attacks never cleave. `Ranged` creatures may shoot
//! while an enemy is adjacent (at half damage) and fight in melee at full damage.
//!
//! Casting is the hero's action: it does not use up the active stack's turn.

use crate::event::{AttackKind, BattleEvent};
use crate::state::{Battle, Ending, StackId};
use realm_core::{Ability, Hex, MachineKind, SpellId};
use serde::{Deserialize, Serialize};

/// What a spell is aimed at; must match the spell's [`realm_core::SpellTarget`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastTarget {
    /// For `Ally` and `Enemy` spells.
    Stack(StackId),
    /// For `Hex` spells: that hex and its six neighbours.
    Hex(Hex),
    /// For `AllAllies` and `AllEnemies` spells.
    All,
}

/// A command for the active stack, or for its side's hero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Move the front hex here.
    Move(Hex),
    /// Move the front hex to `from` (which may be where it already is) and strike `target`.
    Attack {
        target: StackId,
        from: Hex,
    },
    Shoot {
        target: StackId,
    },
    /// Act again at the end of the round; once per round.
    Wait,
    /// End the turn with extra defense until the round ends.
    Defend,
    Cast {
        spell: SpellId,
        target: CastTarget,
    },
    /// The side's hero flees: the battle is lost but the hero survives.
    Retreat,
    /// In a siege, move the front hex to `from` and strike a wall segment or the gate
    /// (an index into [`crate::Siege::segments`]). Attackers only.
    Batter {
        segment: usize,
        from: Hex,
    },
}

/// Why an action was refused. A refused action changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionError {
    BattleOver,
    Unreachable,
    /// The target is missing, dead or not an enemy.
    BadTarget,
    NotAdjacent,
    CannotShoot,
    AlreadyWaited,
    /// This side has no hero to cast or retreat.
    NoHero,
    UnknownSpell,
    AlreadyCast,
    NotEnoughFocus,
    /// The spell cannot be aimed there, or would affect nothing.
    BadSpellTarget,
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ActionError::BattleOver => "the battle is over",
            ActionError::Unreachable => "that hex cannot be reached",
            ActionError::BadTarget => "not a valid target",
            ActionError::NotAdjacent => "the target is not adjacent from there",
            ActionError::CannotShoot => "this stack cannot shoot",
            ActionError::AlreadyWaited => "this stack has already waited",
            ActionError::NoHero => "there is no hero on this side",
            ActionError::UnknownSpell => "the hero does not know that spell",
            ActionError::AlreadyCast => "the hero has already cast this round",
            ActionError::NotEnoughFocus => "not enough focus",
            ActionError::BadSpellTarget => "the spell cannot be used on that",
        })
    }
}

impl std::error::Error for ActionError {}

impl Battle {
    /// Every action [`Battle::apply`] would accept now, in a fixed order.
    pub fn legal_actions(&self) -> Vec<Action> {
        let Some(stack) = self.active_stack() else {
            return Vec::new();
        };
        let reachable = self.reachable(stack.id);
        let mut actions: Vec<Action> = reachable.iter().copied().map(Action::Move).collect();
        for enemy in self.living(stack.side.opponent()) {
            for &from in std::iter::once(&stack.position).chain(&reachable) {
                if stack.adjacent_from(from, enemy) {
                    actions.push(Action::Attack {
                        target: enemy.id,
                        from,
                    });
                }
            }
            if stack.can_shoot() {
                actions.push(Action::Shoot { target: enemy.id });
            }
        }
        actions.extend(self.legal_batters(stack, &reachable));
        if !stack.waited {
            actions.push(Action::Wait);
        }
        actions.push(Action::Defend);
        actions.extend(self.legal_casts(stack.side));
        if self.heroes[stack.side.index()].is_some() {
            actions.push(Action::Retreat);
        }
        actions
    }

    /// Performs an action for the active stack and returns what happened, including any
    /// automatic steps up to the next decision.
    pub fn apply(&mut self, action: Action) -> Result<Vec<BattleEvent>, ActionError> {
        let id = self.active.ok_or(ActionError::BattleOver)?;
        let stack = &self.stacks[id.0];
        let side = stack.side;
        let mut events = Vec::new();
        match action {
            Action::Move(to) => {
                if !self.reachable(id).contains(&to) {
                    return Err(ActionError::Unreachable);
                }
                self.move_stack(id, to, &mut events);
                self.end_turn(id, &mut events);
            }
            Action::Attack { target, from } => {
                let victim = self.enemy_of(id, target)?;
                if from != stack.position && !self.reachable(id).contains(&from) {
                    return Err(ActionError::Unreachable);
                }
                if !stack.adjacent_from(from, victim) {
                    return Err(ActionError::NotAdjacent);
                }
                if from != stack.position {
                    self.move_stack(id, from, &mut events);
                }
                self.melee(id, target, &mut events);
                self.end_attack(id, &mut events);
            }
            Action::Shoot { target } => {
                let victim = self.enemy_of(id, target)?;
                if !stack.can_shoot() {
                    return Err(ActionError::CannotShoot);
                }
                let half = self.shot_is_weakened(stack, victim);
                // A quiver wagon keeps every shooter on its side supplied.
                if !self.has_machine(side, MachineKind::QuiverWagon) {
                    self.stacks[id.0].shots_left -= 1;
                }
                self.strike(id, target, AttackKind::Shot, half, &mut events);
                self.end_attack(id, &mut events);
            }
            Action::Batter { segment, from } => {
                self.batter(id, segment, from, &mut events)?;
                // Like any other blow: high morale may grant another action.
                self.end_turn(id, &mut events);
            }
            Action::Wait => {
                if stack.waited {
                    return Err(ActionError::AlreadyWaited);
                }
                self.stacks[id.0].waited = true;
                self.waiting.push_back(id);
                events.push(BattleEvent::Waited { stack: id });
                self.advance_turn(&mut events);
            }
            Action::Defend => {
                self.stacks[id.0].defending = true;
                events.push(BattleEvent::Defended { stack: id });
                self.end_turn(id, &mut events);
            }
            Action::Cast { spell, target } => {
                self.cast(side, &spell, target, &mut events)?;
                self.check_elimination(side.opponent(), &mut events);
                // An area spell can destroy the caster's own active stack.
                if self.outcome.is_none() && !self.stacks[id.0].alive() {
                    self.advance_turn(&mut events);
                }
            }
            Action::Retreat => {
                if self.heroes[side.index()].is_none() {
                    return Err(ActionError::NoHero);
                }
                events.push(BattleEvent::Retreated { side });
                self.finish(side.opponent(), Ending::Retreated, &mut events);
            }
        }
        Ok(events)
    }

    fn enemy_of(
        &self,
        actor: StackId,
        target: StackId,
    ) -> Result<&crate::state::BattleStack, ActionError> {
        let side = self.stacks[actor.0].side;
        self.stack(target)
            .filter(|t| t.alive() && t.side != side)
            .ok_or(ActionError::BadTarget)
    }

    pub(crate) fn move_stack(&mut self, id: StackId, to: Hex, events: &mut Vec<BattleEvent>) {
        let path = self.path_to(&self.stacks[id.0], to);
        self.stacks[id.0].position = to;
        events.push(BattleEvent::Moved { stack: id, path });
    }

    fn melee(&mut self, id: StackId, target: StackId, events: &mut Vec<BattleEvent>) {
        let behind = self.cleave_victim(id, target);
        self.strike(id, target, AttackKind::Melee, false, events);
        if let Some(other) = behind {
            self.strike(id, other, AttackKind::Cleave, false, events);
        }
        let defender = &self.stacks[target.0];
        let answers =
            defender.can_retaliate() && !self.stacks[id.0].stats.has(Ability::Unanswerable);
        if answers {
            self.stacks[target.0].retaliated = true;
            self.strike(target, id, AttackKind::Retaliation, false, events);
        }
    }

    /// The enemy beyond the target, seen along the first pair of touching hexes (front first).
    pub(crate) fn cleave_victim(&self, id: StackId, target: StackId) -> Option<StackId> {
        self.cleave_victim_of(&self.stacks[id.0], &self.stacks[target.0])
    }

    /// [`Battle::cleave_victim`] for an attacker standing wherever `attacker` says.
    pub(crate) fn cleave_victim_of(
        &self,
        attacker: &crate::state::BattleStack,
        target: &crate::state::BattleStack,
    ) -> Option<StackId> {
        if !attacker.stats.has(Ability::Cleave) {
            return None;
        }
        let (near, far) = attacker
            .footprint()
            .flat_map(|a| target.footprint().map(move |b| (a, b)))
            .find(|(a, b)| a.distance(*b) == 1)?;
        let beyond = Hex::new(2 * far.q - near.q, 2 * far.r - near.r);
        self.stack_at(beyond)
            .filter(|s| s.id != target.id && s.side != attacker.side)
            .map(|s| s.id)
    }

    pub(crate) fn strike(
        &mut self,
        attacker: StackId,
        target: StackId,
        kind: AttackKind,
        half: bool,
        events: &mut Vec<BattleEvent>,
    ) {
        let mut damage = self.roll_damage(attacker.0, target.0, half);
        if kind == AttackKind::Shot {
            let percent = self.volley_percent(self.stacks[attacker.0].side);
            damage = crate::damage::with_percent(damage, percent);
        }
        if self.lucky(attacker) {
            damage = damage.saturating_mul(2);
            events.push(BattleEvent::LuckyStrike { stack: attacker });
        }
        events.push(BattleEvent::Attacked {
            attacker,
            target,
            kind,
        });
        self.hurt(target, damage, events);
    }

    pub(crate) fn hurt(&mut self, id: StackId, damage: u64, events: &mut Vec<BattleEvent>) {
        let stack = &mut self.stacks[id.0];
        let killed = stack.take_damage(damage);
        events.push(BattleEvent::Damaged {
            stack: id,
            damage,
            killed,
        });
        if !stack.alive() {
            events.push(BattleEvent::Died { stack: id });
        }
    }

    fn end_attack(&mut self, actor: StackId, events: &mut Vec<BattleEvent>) {
        // A single blow cannot wipe out both sides: retaliation needs a living defender.
        self.check_elimination(self.stacks[actor.0].side, events);
        if self.outcome.is_none() {
            self.end_turn(actor, events);
        }
    }
}
