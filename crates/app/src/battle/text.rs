//! The battle screen's words: log lines, damage estimates and casualty lists.

use realm_combat::{
    Action, Answer, AttackKind, Battle, BattleEvent, BuffKind, NoAnswer, Side, StackId, Weakened,
};
use realm_core::{MachineKind, SpellId};

/// What each side is called, indexed by [`Side::index`].
#[derive(Clone, Debug, Default)]
pub struct Names {
    pub sides: [String; 2],
}

impl Names {
    pub fn side(&self, side: Side) -> &str {
        &self.sides[side.index()]
    }
}

/// "Cinderling (Red)".
pub fn stack_label(battle: &Battle, id: StackId, names: &Names) -> String {
    battle.stack(id).map_or_else(
        || "Someone".to_owned(),
        |s| format!("{} ({})", s.stats.name, names.side(s.side)),
    )
}

/// The name of a spell either hero knows.
pub fn spell_name(battle: &Battle, side: Side, id: &SpellId) -> String {
    battle
        .spells(side)
        .iter()
        .find(|s| &s.id == id)
        .map_or_else(|| id.to_string(), |s| s.name.clone())
}

/// One log line for an event.
pub fn describe(event: &BattleEvent, battle: &Battle, names: &Names) -> String {
    let who = |id: &StackId| stack_label(battle, *id, names);
    match event {
        BattleEvent::RoundStarted { round } => format!("Round {round} begins"),
        BattleEvent::Moved { stack, .. } => format!("{} moves", who(stack)),
        BattleEvent::Attacked {
            attacker,
            target,
            kind,
        } => {
            let verb = match kind {
                AttackKind::Melee => "attacks",
                AttackKind::Shot => "shoots at",
                AttackKind::Retaliation => "strikes back at",
                AttackKind::Cleave => "also cuts into",
            };
            format!("{} {verb} {}", who(attacker), who(target))
        }
        BattleEvent::Damaged {
            stack,
            damage,
            killed: 0,
        } => format!("{} takes {damage} damage", who(stack)),
        BattleEvent::Damaged {
            stack,
            damage,
            killed,
        } => format!("{} takes {damage} damage, {killed} slain", who(stack)),
        BattleEvent::Died { stack } => format!("{} is wiped out", who(stack)),
        BattleEvent::Regenerated { stack, amount } => {
            format!("{} regrows {amount} health", who(stack))
        }
        BattleEvent::SpellCast { side, spell } => format!(
            "{} casts {}",
            names.side(*side),
            spell_name(battle, *side, spell)
        ),
        BattleEvent::Healed {
            stack,
            amount,
            revived,
        } => format!("{} recovers {amount} health, {revived} rise", who(stack)),
        BattleEvent::BuffApplied {
            stack,
            kind,
            amount,
            rounds,
        } => format!(
            "{}: {amount:+} {} for {rounds} rounds",
            who(stack),
            buff_word(*kind)
        ),
        BattleEvent::BuffExpired { stack, kind } => {
            format!("{}: {} change wears off", who(stack), buff_word(*kind))
        }
        BattleEvent::Stunned { stack } => format!("{} is stunned", who(stack)),
        BattleEvent::SpellResisted { stack } => format!("{} wards off the spell", who(stack)),
        BattleEvent::TurnSkipped { stack } => format!("{} loses its turn", who(stack)),
        BattleEvent::Waited { stack } => format!("{} waits", who(stack)),
        BattleEvent::Defended { stack } => format!("{} takes a defensive stance", who(stack)),
        BattleEvent::Retreated { side } => format!("{} retreats", names.side(*side)),
        BattleEvent::Spirited { stack } => {
            format!("{} is spirited and acts again", who(stack))
        }
        BattleEvent::Shaken { stack } => format!("{} is shaken and loses its turn", who(stack)),
        BattleEvent::LuckyStrike { stack } => {
            format!("Lucky strike! {} hits for double damage", who(stack))
        }
        BattleEvent::MachineWorked { stack } => {
            let work = match battle.stack(*stack).and_then(|s| s.machine) {
                Some(MachineKind::Thornbow) => "looses a bolt",
                Some(MachineKind::MendersTent) => "tends the wounded",
                _ => "is at work",
            };
            format!("{} {work}", who(stack))
        }
        BattleEvent::CatapultFired { damage: 0, .. } => "The catapult misses the wall".to_owned(),
        BattleEvent::CatapultFired { damage, .. } => {
            format!("The catapult's stone strikes the wall ({damage} damage)")
        }
        BattleEvent::Battered { stack, damage, .. } => {
            format!("{} batters the wall ({damage} damage)", who(stack))
        }
        BattleEvent::Breached { segment } => {
            let gate = battle
                .siege()
                .and_then(|s| s.segments().get(*segment))
                .is_some_and(|s| s.kind == realm_combat::SegmentKind::Gate);
            if gate { "The gate is broken down!" } else { "The wall is breached!" }.to_owned()
        }
        BattleEvent::TowerShot { target, .. } => format!("An arrow tower shoots at {}", who(target)),
        BattleEvent::BattleEnded { winner, .. } => {
            format!("The battle goes to {}", names.side(*winner))
        }
    }
}

/// The word for what a buff changes.
pub fn buff_word(kind: BuffKind) -> &'static str {
    match kind {
        BuffKind::Attack => "attack",
        BuffKind::Defense => "defense",
        BuffKind::Speed => "speed",
    }
}

fn span<T: PartialEq + std::fmt::Display>((low, high): (T, T)) -> String {
    if low == high {
        low.to_string()
    } else {
        format!("{low}\u{2013}{high}")
    }
}

/// One line of the attack preview; `warning` marks bad news for the attacker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TipLine {
    pub text: String,
    pub warning: bool,
}

fn good(text: impl Into<String>) -> TipLine {
    TipLine { text: text.into(), warning: false }
}

fn bad(text: impl Into<String>) -> TipLine {
    TipLine { text: text.into(), warning: true }
}

/// What an attack or shot by the active stack is expected to do, one line per fact: damage
/// and kills, whether the target strikes back, why a shot is halved, who else is cut.
pub fn estimate(battle: &Battle, action: &Action) -> Option<Vec<TipLine>> {
    let (target, from) = match action {
        Action::Attack { target, from } => (*target, Some(*from)),
        Action::Shoot { target } => (*target, None),
        _ => return None,
    };
    let p = battle.preview_attack(battle.active()?, target, from)?;
    let kills = if p.kills == (0, 0) {
        "kills none".to_owned()
    } else {
        format!("kills {}", span(p.kills))
    };
    let mut lines = vec![good(format!("Deals {}, {kills}", span(p.damage)))];
    lines.push(match p.answer {
        Answer::Certain { damage } => bad(format!("Will strike back for {}", span(damage))),
        Answer::IfItSurvives { damage } => {
            bad(format!("Strikes back for {} if any survive", span(damage)))
        }
        Answer::Never(NoAnswer::Destroyed) => good("Cannot strike back: none will survive"),
        Answer::Never(NoAnswer::Spent) => good("Cannot strike back: already did this round"),
        Answer::Never(_) => good("Cannot strike back"),
    });
    if let Some(why) = p.weakened {
        lines.push(bad(match why {
            Weakened::Distance => "Half damage: beyond long range",
            Weakened::Pressed => "Half damage: an enemy is beside the shooter",
            Weakened::Wall => "Half damage: the wall is in the way",
        }));
    }
    if let Some(other) = p.cleaves.and_then(|id| battle.stack(id)) {
        lines.push(good(format!("Also cuts into the {} behind", other.stats.name)));
    }
    Some(lines)
}

/// One stack's losses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    pub name: String,
    pub lost: u32,
    pub started: u32,
}

/// Losses of every stack on a side of a finished battle.
pub fn casualties(battle: &Battle, side: Side) -> Vec<Loss> {
    let Some(outcome) = battle.outcome() else {
        return Vec::new();
    };
    let survivors = &outcome.survivors[side.index()];
    battle
        .stacks()
        .iter()
        .filter(|s| s.side == side)
        .map(|s| {
            let left = if s.is_machine() {
                // Machines are not in the army: standing or wrecked is all there is.
                u32::from(s.alive())
            } else {
                survivors
                    .slots
                    .get(s.slot)
                    .and_then(Option::as_ref)
                    .map_or(0, |x| x.count)
            };
            Loss {
                name: s.stats.name.clone(),
                lost: s.initial_count.saturating_sub(left),
                started: s.initial_count,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::testkit::*;
    use realm_combat::{choose_action, CastTarget};
    use realm_core::SpellTarget;

    fn names() -> Names {
        Names {
            sides: ["Red".into(), "Wild".into()],
        }
    }

    fn setup() -> Battle {
        battle(
            &[(unit("Imp", 6, &[]), 10)],
            &[(unit("Toad", 3, &[]), 4)],
            [Some(hero(vec![spell("Zap", SpellTarget::Enemy, 2)])), None],
        )
    }

    #[test]
    fn log_lines_name_the_stacks_the_numbers_and_the_spell() {
        let b = setup();
        let line = |e| describe(&e, &b, &names());
        assert_eq!(
            line(BattleEvent::Damaged {
                stack: StackId(1),
                damage: 23,
                killed: 2
            }),
            "Toad (Wild) takes 23 damage, 2 slain"
        );
        assert_eq!(
            line(BattleEvent::Damaged {
                stack: StackId(1),
                damage: 3,
                killed: 0
            }),
            "Toad (Wild) takes 3 damage"
        );
        assert_eq!(
            line(BattleEvent::SpellCast {
                side: Side::Attacker,
                spell: SpellId::new("Zap")
            }),
            "Red casts Zap"
        );
        assert_eq!(
            line(BattleEvent::Died { stack: StackId(0) }),
            "Imp (Red) is wiped out"
        );
    }

    #[test]
    fn the_estimate_follows_the_rules_preview() {
        let mut b = battle(
            &[(unit("Imp", 20, &[realm_core::Ability::Flying]), 10)],
            &[(unit("Toad", 3, &[]), 4)],
            [None, None],
        );
        let attack = b
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Attack { .. }))
            .expect("attack");
        let Action::Attack { target, from } = attack else {
            unreachable!()
        };
        let p = b.preview_attack(StackId(0), target, Some(from)).expect("preview");
        let lines = estimate(&b, &attack).expect("estimate");
        let first = &lines[0].text;
        assert!(first.starts_with(&format!("Deals {}\u{2013}{}", p.damage.0, p.damage.1)), "{first}");
        assert!(first.contains("kills"), "{first}");
        let Answer::IfItSurvives { damage } = p.answer else {
            panic!("{:?}", p.answer)
        };
        assert_eq!(lines[1], bad(format!("Strikes back for {} if any survive", span(damage))));
        assert_eq!(estimate(&b, &Action::Defend), None);
        b.apply(attack).expect("attack");
    }

    #[test]
    fn spans_collapse_when_both_ends_agree() {
        assert_eq!(span((3, 3)), "3");
        assert_eq!(span((2u64, 5)), "2\u{2013}5");
    }

    #[test]
    fn casualties_compare_starting_counts_with_survivors() {
        let mut b = setup();
        let cast = Action::Cast {
            spell: SpellId::new("Zap"),
            target: CastTarget::Stack(StackId(1)),
        };
        b.apply(cast).expect("cast");
        while b.outcome().is_none() {
            b.apply(choose_action(&b)).expect("step");
        }
        for (side, started) in [(Side::Attacker, 10), (Side::Defender, 4)] {
            let left = b
                .stacks()
                .iter()
                .find(|s| s.side == side)
                .expect("stack")
                .count;
            let losses = casualties(&b, side);
            assert_eq!(losses.len(), 1);
            assert_eq!(
                (losses[0].started, losses[0].lost),
                (started, started - left)
            );
        }
    }
}
