//! Plays battle events back one at a time.
//!
//! The rules apply a whole action at once, so the screen draws from its own [`StackView`]s,
//! which only change when the event that changes them is played.

use super::layout::HexLayout;
use super::particles::BURST_SECONDS;
use macroquad::math::Vec2;
use realm_combat::{Battle, BattleEvent, Side, StackId};
use realm_core::{Hex, SpellId};
use std::collections::VecDeque;

/// A stack as currently shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackView {
    pub position: Hex,
    /// Hit points of all shown creatures together.
    pub hp: i64,
    /// Hit points of one unwounded creature.
    pub unit_hp: i64,
    /// False once the death has been played.
    pub visible: bool,
}

impl StackView {
    /// Creatures shown.
    pub fn count(&self) -> i64 {
        (self.hp + self.unit_hp - 1) / self.unit_hp.max(1)
    }
}

/// The event on screen right now.
#[derive(Clone, Debug)]
pub struct Playing {
    pub event: BattleEvent,
    age: f32,
    duration: f32,
}

impl Playing {
    /// 0 at the start of the event, 1 at its end.
    pub fn progress(&self) -> f32 {
        if self.duration > 0.0 {
            (self.age / self.duration).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// What a floating label is about, for colouring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Harm,
    Help,
    Info,
}

/// A label drifting up from a hex.
#[derive(Clone, Debug)]
pub struct Floating {
    pub at: Hex,
    pub text: String,
    pub tone: Tone,
    pub age: f32,
}

/// How long a floating label lasts, in seconds.
pub const FLOAT_SECONDS: f32 = 1.2;

/// A spell's effect shown on one stack it landed on.
#[derive(Clone, Debug, PartialEq)]
pub struct Burst {
    /// The hex of the stack.
    pub at: Hex,
    /// The caster's side and the spell, to look up how it appears.
    pub side: Side,
    pub spell: SpellId,
    /// Varies from one burst to the next, so that their particles differ.
    pub seed: u32,
    age: f32,
}

impl Burst {
    /// 0 when the effect lands, 1 when it has faded.
    pub fn progress(&self) -> f32 {
        (self.age / BURST_SECONDS).clamp(0.0, 1.0)
    }
}

/// The playback queue.
#[derive(Debug, Default)]
pub struct Animator {
    views: Vec<StackView>,
    /// Hit points shown for each segment of a siege wall, and where each stands.
    segments: Vec<u32>,
    segment_hexes: Vec<Hex>,
    queue: VecDeque<BattleEvent>,
    current: Option<Playing>,
    floats: Vec<Floating>,
    /// The spell being cast: its effects that follow land on their stacks as bursts.
    casting: Option<(Side, SpellId)>,
    bursts: Vec<Burst>,
    /// How many bursts have been made, for their seeds.
    made: u32,
}

/// Seconds each event stays on screen.
fn duration(event: &BattleEvent) -> f32 {
    match event {
        BattleEvent::Moved { path, .. } => {
            let hexes: u32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
            (0.1 * hexes as f32).clamp(0.25, 0.8)
        }
        BattleEvent::Died { .. } => 0.5,
        BattleEvent::SpellCast { .. } => 0.45,
        BattleEvent::Retreated { .. } => 0.4,
        BattleEvent::Attacked { .. } => 0.3,
        // Long enough for the label to be read before the next step moves things on.
        BattleEvent::Spirited { .. } | BattleEvent::Shaken { .. } => 0.45,
        BattleEvent::LuckyStrike { .. } | BattleEvent::SpellResisted { .. } => 0.3,
        BattleEvent::MachineWorked { .. } => 0.2,
        BattleEvent::Damaged { .. } => 0.3,
        BattleEvent::RoundStarted { .. }
        | BattleEvent::Healed { .. }
        | BattleEvent::Regenerated { .. }
        | BattleEvent::BuffApplied { .. }
        | BattleEvent::Stunned { .. }
        | BattleEvent::TurnSkipped { .. } => 0.15,
        BattleEvent::BuffExpired { .. }
        | BattleEvent::Waited { .. }
        | BattleEvent::Defended { .. } => 0.1,
        BattleEvent::CatapultFired { .. } => 0.75,
        BattleEvent::TowerShot { .. } => 0.4,
        BattleEvent::Battered { .. } => 0.3,
        BattleEvent::Breached { .. } => 0.35,
        BattleEvent::BattleEnded { .. } => 0.0,
    }
}

fn wall_snapshot(battle: &Battle) -> Vec<u32> {
    battle
        .siege()
        .map(|s| s.segments().iter().map(|x| x.hp).collect())
        .unwrap_or_default()
}

fn snapshot(battle: &Battle) -> Vec<StackView> {
    battle
        .stacks()
        .iter()
        .map(|s| StackView {
            position: s.position,
            hp: s.total_hp(),
            unit_hp: i64::from(s.stats.hit_points),
            visible: s.alive(),
        })
        .collect()
}

impl Animator {
    pub fn new(battle: &Battle) -> Self {
        Self {
            views: snapshot(battle),
            segments: wall_snapshot(battle),
            segment_hexes: battle
                .siege()
                .map(|s| s.segments().iter().map(|x| x.hex).collect())
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Queues the events of one action.
    pub fn push(&mut self, events: Vec<BattleEvent>) {
        self.queue.extend(events);
    }

    /// True when everything queued has been shown.
    pub fn idle(&self) -> bool {
        self.current.is_none() && self.queue.is_empty()
    }

    /// Hit points shown for a siege wall segment.
    pub fn segment_hp(&self, segment: usize) -> Option<u32> {
        self.segments.get(segment).copied()
    }

    pub fn view(&self, id: StackId) -> Option<&StackView> {
        self.views.get(id.0)
    }

    pub fn floats(&self) -> &[Floating] {
        &self.floats
    }

    pub fn current(&self) -> Option<&Playing> {
        self.current.as_ref()
    }

    /// Moves playback on by `seconds`, returning the events that started meanwhile. Once idle,
    /// the views are matched to the battle.
    pub fn update(&mut self, seconds: f32, battle: &Battle) -> Vec<BattleEvent> {
        for float in &mut self.floats {
            float.age += seconds;
        }
        self.floats.retain(|f| f.age < FLOAT_SECONDS);
        for burst in &mut self.bursts {
            burst.age += seconds;
        }
        self.bursts.retain(|b| b.age < BURST_SECONDS);
        let started = self.advance(seconds);
        if self.idle() {
            self.views = snapshot(battle);
            self.segments = wall_snapshot(battle);
        }
        started
    }

    fn advance(&mut self, seconds: f32) -> Vec<BattleEvent> {
        let mut started = Vec::new();
        let mut left = seconds;
        loop {
            if self.current.is_none() {
                let Some(event) = self.queue.pop_front() else {
                    break;
                };
                self.begin(&event);
                started.push(event.clone());
                self.current = Some(Playing {
                    age: 0.0,
                    duration: duration(&event),
                    event,
                });
            }
            let Some(playing) = self.current.as_mut() else {
                break;
            };
            let remaining = playing.duration - playing.age;
            if left < remaining {
                playing.age += left;
                break;
            }
            left -= remaining;
            if let Some(done) = self.current.take() {
                self.end(&done.event);
            }
        }
        started
    }

    /// Turns the effects of a spell being cast into bursts on the stacks they land on. Any other
    /// event ends the cast, except a death, which can come between the effects of one spell.
    fn cast(&mut self, event: &BattleEvent) {
        if let BattleEvent::SpellCast { side, spell } = event {
            self.casting = Some((*side, spell.clone()));
            return;
        }
        let lands_on = match *event {
            BattleEvent::Damaged { stack, .. }
            | BattleEvent::Healed { stack, .. }
            | BattleEvent::BuffApplied { stack, .. }
            | BattleEvent::Stunned { stack }
            | BattleEvent::SpellResisted { stack } => Some(stack),
            _ => None,
        };
        match (lands_on, self.casting.clone()) {
            (Some(stack), Some((side, spell))) => self.burst(stack, side, spell),
            (Some(_), None) => {}
            (None, _) if matches!(event, BattleEvent::Died { .. }) => {}
            (None, _) => self.casting = None,
        }
    }

    fn burst(&mut self, stack: StackId, side: Side, spell: SpellId) {
        if let Some(view) = self.views.get(stack.0) {
            self.bursts.push(Burst {
                at: view.position,
                side,
                spell,
                seed: self.made,
                age: 0.0,
            });
            self.made += 1;
        }
    }

    /// The spell effects on screen.
    pub fn bursts(&self) -> &[Burst] {
        &self.bursts
    }

    /// Changes that show as soon as an event starts.
    fn begin(&mut self, event: &BattleEvent) {
        self.cast(event);
        match *event {
            BattleEvent::Battered { segment, damage, .. } => self.knock(segment, damage),
            BattleEvent::Breached { segment } => self.wall_float(segment, "Breach!".into(), Tone::Info),
            BattleEvent::Damaged {
                stack,
                damage,
                killed,
            } => {
                let hurt = i64::try_from(damage).unwrap_or(i64::MAX);
                if let Some(view) = self.views.get_mut(stack.0) {
                    view.hp = view.hp.saturating_sub(hurt).max(0);
                }
                let text = if killed > 0 {
                    format!("-{damage} ({killed} slain)")
                } else {
                    format!("-{damage}")
                };
                self.float(stack, text, Tone::Harm);
            }
            BattleEvent::Healed {
                stack,
                amount,
                revived,
            } => {
                if let Some(view) = self.views.get_mut(stack.0) {
                    view.hp += i64::try_from(amount).unwrap_or(0);
                }
                let text = if revived > 0 {
                    format!("+{amount} ({revived} rise)")
                } else {
                    format!("+{amount}")
                };
                self.float(stack, text, Tone::Help);
            }
            BattleEvent::Regenerated { stack, amount } => {
                if let Some(view) = self.views.get_mut(stack.0) {
                    view.hp += i64::from(amount);
                }
                self.float(stack, format!("+{amount}"), Tone::Help);
            }
            BattleEvent::BuffApplied {
                stack,
                kind,
                amount,
                ..
            } => {
                let tone = if amount < 0 { Tone::Harm } else { Tone::Help };
                self.float(stack, format!("{amount:+} {kind:?}"), tone);
            }
            BattleEvent::Stunned { stack } => self.float(stack, "Stunned".into(), Tone::Harm),
            BattleEvent::SpellResisted { stack } => self.float(stack, "Warded!".into(), Tone::Help),
            BattleEvent::TurnSkipped { stack } => {
                self.float(stack, "Loses its turn".into(), Tone::Info)
            }
            BattleEvent::Waited { stack } => self.float(stack, "Waits".into(), Tone::Info),
            BattleEvent::Defended { stack } => self.float(stack, "Defends".into(), Tone::Info),
            BattleEvent::Spirited { stack } => self.float(stack, "Spirited!".into(), Tone::Help),
            BattleEvent::Shaken { stack } => self.float(stack, "Shaken".into(), Tone::Harm),
            BattleEvent::LuckyStrike { stack } => {
                self.float(stack, "Lucky strike!".into(), Tone::Help)
            }
            _ => {}
        }
    }

    /// Takes hit points off a shown wall segment.
    fn knock(&mut self, segment: usize, damage: u32) {
        if let Some(hp) = self.segments.get_mut(segment) {
            *hp = hp.saturating_sub(damage);
        }
        let text = if damage > 0 { format!("-{damage} wall") } else { "Miss".into() };
        self.wall_float(segment, text, Tone::Harm);
    }

    fn wall_float(&mut self, segment: usize, text: String, tone: Tone) {
        if let Some(&at) = self.segment_hexes.get(segment) {
            self.floats.push(Floating { at, text, tone, age: 0.0 });
        }
    }

    /// Changes that show once an event is over.
    fn end(&mut self, event: &BattleEvent) {
        match event {
            // The stone lands as the throw ends.
            BattleEvent::CatapultFired { segment, damage } => self.knock(*segment, *damage),
            BattleEvent::Moved { stack, path } => {
                if let (Some(view), Some(&to)) = (self.views.get_mut(stack.0), path.last()) {
                    view.position = to;
                }
            }
            BattleEvent::Died { stack } => {
                if let Some(view) = self.views.get_mut(stack.0) {
                    view.visible = false;
                }
            }
            _ => {}
        }
    }

    fn float(&mut self, stack: StackId, text: String, tone: Tone) {
        if let Some(view) = self.views.get(stack.0) {
            self.floats.push(Floating {
                at: view.position,
                text,
                tone,
                age: 0.0,
            });
        }
    }

    /// Where the front of a stack is drawn, part way along its path while it moves.
    pub fn front_pixel(&self, id: StackId, layout: &HexLayout) -> Option<Vec2> {
        let view = self.view(id)?;
        if let Some(playing) = &self.current {
            if let BattleEvent::Moved { stack, path } = &playing.event {
                if *stack == id && path.len() > 1 {
                    let along = playing.progress() * (path.len() - 1) as f32;
                    let leg = (along as usize).min(path.len() - 2);
                    let from = layout.center(path[leg]);
                    return Some(from.lerp(layout.center(path[leg + 1]), along - leg as f32));
                }
            }
        }
        Some(layout.center(view.position))
    }

    /// How far a stack has sunk into the ground as it dies: 0 while alive, 1 when gone.
    pub fn sinking(&self, id: StackId) -> f32 {
        match &self.current {
            Some(p) if p.event == (BattleEvent::Died { stack: id }) => p.progress(),
            _ => 0.0,
        }
    }

    /// How red a stack shows: 1 as damage lands on it, fading to 0.
    pub fn flash(&self, id: StackId) -> f32 {
        match &self.current {
            Some(p) if matches!(p.event, BattleEvent::Damaged { stack, .. } if stack == id) => {
                1.0 - p.progress()
            }
            _ => 0.0,
        }
    }

    /// Opacity of a stack: below 1 while it fades out.
    pub fn opacity(&self, id: StackId) -> f32 {
        match &self.current {
            Some(p) if p.event == (BattleEvent::Died { stack: id }) => 1.0 - p.progress(),
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::testkit::*;
    use macroquad::math::Rect;
    use realm_combat::{choose_action, Action, AttackKind, Side};
    use realm_core::{Ability, SpellId, SpellTarget};

    fn layout() -> HexLayout {
        HexLayout::fit(Rect::new(0.0, 0.0, 1400.0, 700.0))
    }

    fn skirmish() -> Battle {
        let spells = || {
            vec![
                spell("bolt", SpellTarget::Enemy, 2),
                spell("burst", SpellTarget::Hex, 3),
            ]
        };
        battle(
            &[
                (unit("brute", 5, &[Ability::Cleave]), 12),
                (unit("archer", 4, &[Ability::Ranged]), 9),
                (unit("troll", 4, &[Ability::Regenerate, Ability::Large]), 6),
            ],
            &[
                (unit("hawk", 9, &[Ability::Flying]), 8),
                (unit("guard", 3, &[Ability::Vigilant]), 25),
            ],
            [Some(hero(spells())), Some(hero(spells()))],
        )
    }

    #[test]
    fn a_new_animator_is_idle_and_matches_the_battle() {
        let b = skirmish();
        let animator = Animator::new(&b);
        assert!(animator.idle());
        for s in b.stacks() {
            let view = animator.view(s.id).expect("view");
            assert_eq!(view.position, s.position);
            assert_eq!(view.count(), i64::from(s.count));
            assert!(view.visible);
        }
    }

    #[test]
    fn a_move_glides_from_the_old_hex_to_the_new_one() {
        let mut b = skirmish();
        let mut animator = Animator::new(&b);
        let id = b.active().expect("active");
        let from = b.stack(id).expect("stack").position;
        let to = *b.reachable(id).last().expect("somewhere to go");
        animator.push(b.apply(Action::Move(to)).expect("move"));
        let l = layout();
        assert!(!animator.idle());
        assert_eq!(animator.front_pixel(id, &l), Some(l.center(from)));
        animator.update(0.1, &b);
        let midway = animator.front_pixel(id, &l).expect("pixel");
        assert!(midway.distance(l.center(from)) > 1.0 && midway.distance(l.center(to)) > 1.0);
        animator.update(10.0, &b);
        assert!(animator.idle());
        assert_eq!(animator.front_pixel(id, &l), Some(l.center(to)));
    }

    #[test]
    fn damage_and_death_wait_their_turn() {
        let mut b = battle(
            &[(unit("big", 20, &[Ability::Flying]), 500)],
            &[(unit("small", 1, &[]), 1)],
            [None, None],
        );
        let mut animator = Animator::new(&b);
        let target = StackId(1);
        let attack = b
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Attack { .. }))
            .expect("attack");
        animator.push(b.apply(attack).expect("attack"));
        let shown = |a: &Animator| a.view(target).cloned().expect("view");
        assert_eq!(
            shown(&animator).count(),
            1,
            "not hurt before the blow lands"
        );
        let mut faded = false;
        for _ in 0..600 {
            animator.update(1.0 / 60.0, &b);
            let opacity = animator.opacity(target);
            faded |= shown(&animator).visible && opacity > 0.0 && opacity < 1.0;
        }
        assert!(animator.idle());
        assert!(faded, "the dead stack faded out");
        assert!(!shown(&animator).visible);
        assert_eq!(shown(&animator).count(), 0);
    }

    #[test]
    fn damage_numbers_float_up_and_then_vanish() {
        let b = skirmish();
        let mut animator = Animator::new(&b);
        animator.push(vec![BattleEvent::Damaged {
            stack: StackId(0),
            damage: 23,
            killed: 2,
        }]);
        animator.update(0.05, &b);
        let texts: Vec<&str> = animator.floats().iter().map(|f| f.text.as_str()).collect();
        assert_eq!(texts, ["-23 (2 slain)"]);
        animator.update(10.0, &b);
        assert!(animator.floats().is_empty());
    }

    #[test]
    fn a_struck_stack_flashes_and_the_flash_dies_away() {
        let b = skirmish();
        let mut animator = Animator::new(&b);
        animator.push(vec![BattleEvent::Damaged {
            stack: StackId(0),
            damage: 3,
            killed: 0,
        }]);
        animator.update(0.01, &b);
        let early = animator.flash(StackId(0));
        assert!(early > 0.8);
        assert_eq!(animator.flash(StackId(1)), 0.0);
        animator.update(0.15, &b);
        assert!(animator.flash(StackId(0)) < early);
        animator.update(10.0, &b);
        assert_eq!(animator.flash(StackId(0)), 0.0);
    }

    #[test]
    fn a_spell_leaves_a_burst_on_each_stack_it_lands_on() {
        let b = skirmish();
        let mut animator = Animator::new(&b);
        animator.push(vec![
            BattleEvent::SpellCast {
                side: Side::Attacker,
                spell: SpellId::new("bolt"),
            },
            BattleEvent::Damaged {
                stack: StackId(1),
                damage: 3,
                killed: 0,
            },
        ]);
        animator.update(0.01, &b);
        assert!(animator.bursts().is_empty(), "the cast comes first");
        animator.update(0.46, &b);
        let bursts = animator.bursts();
        assert_eq!(bursts.len(), 1);
        assert_eq!(bursts[0].spell, SpellId::new("bolt"));
        assert_eq!(bursts[0].side, Side::Attacker);
        assert_eq!(Some(bursts[0].at), animator.view(StackId(1)).map(|v| v.position));
        animator.update(10.0, &b);
        assert!(animator.bursts().is_empty());
    }

    #[test]
    fn a_blow_after_a_spell_makes_no_burst() {
        let b = skirmish();
        let mut animator = Animator::new(&b);
        animator.push(vec![
            BattleEvent::SpellCast {
                side: Side::Attacker,
                spell: SpellId::new("bolt"),
            },
            BattleEvent::Attacked {
                attacker: StackId(0),
                target: StackId(1),
                kind: AttackKind::Melee,
            },
            BattleEvent::Damaged {
                stack: StackId(1),
                damage: 3,
                killed: 0,
            },
        ]);
        let mut ever = false;
        while !animator.idle() {
            animator.update(0.05, &b);
            ever |= !animator.bursts().is_empty();
        }
        assert!(!ever, "only spell effects leave bursts");
    }

    #[test]
    fn a_dying_stack_sinks_as_it_fades() {
        let b = skirmish();
        let mut animator = Animator::new(&b);
        assert_eq!(animator.sinking(StackId(1)), 0.0);
        animator.push(vec![BattleEvent::Died { stack: StackId(1) }]);
        animator.update(0.1, &b);
        let early = animator.sinking(StackId(1));
        assert!(early > 0.0 && early < 1.0);
        assert_eq!(animator.sinking(StackId(0)), 0.0);
        animator.update(10.0, &b);
        assert_eq!(animator.sinking(StackId(1)), 0.0);
    }

    #[test]
    fn every_event_is_reported_once_in_order() {
        let mut b = skirmish();
        let mut animator = Animator::new(&b);
        let events = b.apply(choose_action(&b)).expect("step");
        animator.push(events.clone());
        let mut seen = Vec::new();
        while !animator.idle() {
            seen.extend(animator.update(1.0 / 60.0, &b));
        }
        assert_eq!(seen, events);
    }

    #[test]
    fn replaying_events_alone_keeps_up_with_whole_battles() {
        let mut b = skirmish();
        let mut animator = Animator::new(&b);
        let mut steps = 0;
        while b.outcome().is_none() {
            animator.push(b.apply(choose_action(&b)).expect("step"));
            // `advance` never copies from the battle, so only the events can update views.
            animator.advance(1000.0);
            assert!(animator.idle());
            for s in b.stacks() {
                let view = animator.view(s.id).expect("view");
                assert_eq!(view.visible, s.alive(), "step {steps} {:?}", s.id);
                assert_eq!(view.hp, s.total_hp(), "step {steps} {:?}", s.id);
                if s.alive() {
                    assert_eq!(view.position, s.position, "step {steps} {:?}", s.id);
                }
            }
            steps += 1;
            assert!(steps < 5000, "battle never ended");
        }
    }
}
