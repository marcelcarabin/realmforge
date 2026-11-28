//! The attack preview against real resolution.

use super::morale::rigged;
use super::*;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Damage and kills of each blow of `kind`.
fn hits(events: &[BattleEvent], kind: AttackKind) -> Vec<(u64, u32)> {
    let mut struck = None;
    let mut out = Vec::new();
    for e in events {
        match e {
            BattleEvent::Attacked { target, kind: k, .. } if *k == kind => struck = Some(*target),
            BattleEvent::Attacked { .. } => struck = None,
            BattleEvent::Damaged { stack, damage, killed } if Some(*stack) == struck => {
                out.push((*damage, *killed));
                struck = None;
            }
            _ => {}
        }
    }
    out
}

type Span = (u64, u64);

/// Plays `action` on copies of `battle` re-seeded `seeds` times and checks every blow against
/// the preview. Returns the lowest and highest damage seen for the blow and for the answer.
fn check(battle: &Battle, action: Action, seeds: u64) -> (Span, Option<Span>) {
    let attacker = battle.active().unwrap();
    let (target, from, kind) = match action {
        Action::Attack { target, from } => (target, Some(from), AttackKind::Melee),
        Action::Shoot { target } => (target, None, AttackKind::Shot),
        _ => unreachable!(),
    };
    let preview = battle.preview_attack(attacker, target, from).unwrap();
    let mut seen = (u64::MAX, 0);
    let mut answered = None::<Span>;
    for seed in 0..seeds {
        let mut b = battle.clone();
        b.rng = ChaCha8Rng::seed_from_u64(seed);
        let events = b.apply(action.clone()).unwrap();
        let blow = hits(&events, kind);
        assert_eq!(blow.len(), 1, "{events:?}");
        let (damage, killed) = blow[0];
        assert!((preview.damage.0..=preview.damage.1).contains(&damage), "{damage} {preview:?}");
        assert!((preview.kills.0..=preview.kills.1).contains(&killed), "{killed} {preview:?}");
        seen = (seen.0.min(damage), seen.1.max(damage));
        let answer = hits(&events, AttackKind::Retaliation);
        match preview.answer {
            Answer::Certain { damage: range } => {
                assert_eq!(answer.len(), 1, "{events:?}");
                assert!((range.0..=range.1).contains(&answer[0].0), "{answer:?} {preview:?}");
            }
            Answer::IfItSurvives { damage: range } => {
                assert!(answer.len() <= 1);
                if let Some(&(d, _)) = answer.first() {
                    assert!((range.0..=range.1).contains(&d), "{d} {preview:?}");
                }
            }
            Answer::Never(_) => assert!(answer.is_empty(), "{events:?}"),
        }
        if let Some(&(d, _)) = answer.first() {
            let (lo, hi) = answered.unwrap_or((u64::MAX, 0));
            answered = Some((lo.min(d), hi.max(d)));
        }
    }
    (seen, answered)
}

/// Attacker (stack 0) and defender side by side mid-field, attacker to move.
fn clash(a: &UnitStats, an: u32, d: &UnitStats, dn: u32) -> Battle {
    let mut a = a.clone();
    a.speed += 1;
    let mut b = duel(&[(&a, an)], &[(d, dn)]);
    place(&mut b, 0, 6, 5);
    place(&mut b, 1, 7, 5);
    b
}

fn in_place(b: &Battle) -> Action {
    Action::Attack {
        target: StackId(1),
        from: b.stacks[0].position,
    }
}

fn preview_here(b: &Battle) -> Preview {
    b.preview_attack(StackId(0), StackId(1), Some(b.stacks[0].position))
        .unwrap()
}

/// Passes turns until stack 0 is to act.
fn to_first(b: &mut Battle) {
    while active(b) != 0 {
        b.apply(Action::Defend).unwrap();
    }
}

#[test]
fn the_preview_spans_exactly_the_damage_rolled() {
    let mut a = unit("a");
    a.attack = 9;
    let mut d = unit("d");
    // One creature each, too tough to fall: every die shows up in the blow and the answer.
    d.hit_points = 100;
    let b = clash(&a, 1, &d, 1);
    let preview = preview_here(&b);
    let (seen, answered) = check(&b, in_place(&b), 300);
    assert_eq!(seen, preview.damage);
    let Answer::Certain { damage } = preview.answer else {
        panic!("{preview:?}")
    };
    assert_eq!(answered, Some(damage));
    assert_eq!(preview.weakened, None);
}

#[test]
fn heroes_buffs_defence_and_forts_are_counted() {
    let a = unit("a");
    let hero = |might, ward| {
        Some(HeroSetup {
            attributes: Attributes {
                might,
                ward,
                ..Attributes::default()
            },
            ..HeroSetup::default()
        })
    };
    let mut b = with_heroes(&[(&a, 7)], hero(3, 0), &[(&a, 30)], hero(0, 1)).with_fort(2);
    b.obstacles.clear();
    to_first(&mut b);
    place(&mut b, 0, 6, 5);
    place(&mut b, 1, 7, 5);
    b.stacks[1].defending = true;
    b.stacks[0].buffs.push(Buff {
        spell: SpellId::new("x"),
        kind: BuffKind::Attack,
        amount: 4,
        rounds_left: 2,
    });
    let preview = preview_here(&b);
    assert_eq!(
        preview.damage,
        b.damage_range(&b.stacks[0], &b.stacks[1], false)
    );
    check(&b, in_place(&b), 120);
}

#[test]
fn striking_from_another_hex_matches_the_walk_and_blow() {
    let a = unit("a");
    let mut b = clash(&a, 12, &a, 9);
    place(&mut b, 0, 3, 5);
    let attack = b
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Attack { from, .. } if *from != b.stacks[0].position))
        .expect("an attack after a walk");
    check(&b, attack, 120);
}

#[test]
fn big_stacks_and_lethal_blows() {
    let a = unit("a");
    // Sampled dice for stacks above a hundred.
    let b = clash(&a, 450, &a, 400);
    check(&b, in_place(&b), 60);
    // Sure to be wiped out: no answer.
    let b = clash(&a, 50, &a, 2);
    let p = preview_here(&b);
    assert_eq!(p.answer, Answer::Never(NoAnswer::Destroyed));
    assert_eq!(p.kills, (2, 2));
    check(&b, in_place(&b), 30);
    // Might be wiped out.
    let b = clash(&a, 4, &a, 1);
    let p = preview_here(&b);
    assert!(matches!(p.answer, Answer::IfItSurvives { .. }), "{p:?}");
    check(&b, in_place(&b), 100);
}

#[test]
fn retaliation_rules_are_followed() {
    let a = unit("a");
    let lord = with("lord", &[Ability::Unanswerable]);
    let watch = with("watch", &[Ability::Vigilant]);
    let b = clash(&lord, 5, &a, 20);
    assert_eq!(preview_here(&b).answer, Answer::Never(NoAnswer::Unanswerable));
    check(&b, in_place(&b), 20);

    for (target, spent) in [(&a, true), (&watch, false)] {
        let mut b = clash(&a, 5, target, 20);
        b.stacks[1].retaliated = true;
        assert_eq!(b.stacks[1].can_retaliate(), !spent);
        let p = preview_here(&b);
        assert_eq!(p.answer == Answer::Never(NoAnswer::Spent), spent, "{p:?}");
        check(&b, in_place(&b), 20);
    }
}

#[test]
fn cleaving_names_the_stack_behind() {
    let axe = with("axe", &[Ability::Cleave]);
    let a = unit("a");
    let mut b = duel(&[(&axe, 5)], &[(&a, 5), (&a, 5)]);
    to_first(&mut b);
    place(&mut b, 0, 6, 5);
    place(&mut b, 1, 7, 5);
    place(&mut b, 2, 8, 5);
    let p = preview_here(&b);
    assert_eq!(p.cleaves, Some(StackId(2)));
    assert_eq!(p.cleaves, b.cleave_victim(StackId(0), StackId(1)));
}

#[test]
fn shots_say_why_they_are_halved() {
    let archer = with("archer", &[Ability::Ranged]);
    let a = unit("a");
    let shoot = Action::Shoot { target: StackId(1) };
    let weak = |b: &Battle| b.preview_attack(StackId(0), StackId(1), None).unwrap().weakened;
    let mut b = duel(&[(&archer, 10)], &[(&a, 10)]);
    to_first(&mut b);
    place(&mut b, 0, 2, 5);
    place(&mut b, 1, 6, 5);
    let p = b.preview_attack(StackId(0), StackId(1), None).unwrap();
    assert_eq!((p.weakened, p.answer), (None, Answer::Never(NoAnswer::Shot)));
    let (seen, _) = check(&b, shoot.clone(), 40);
    assert!(seen.1 > seen.0);
    place(&mut b, 1, 14, 5);
    assert_eq!(weak(&b), Some(Weakened::Distance));
    check(&b, shoot.clone(), 40);
    place(&mut b, 1, 3, 5);
    assert_eq!(weak(&b), Some(Weakened::Pressed));
    check(&b, shoot.clone(), 40);

    let mut b = duel(&[(&archer, 10)], &[(&a, 10)]).with_siege(1);
    to_first(&mut b);
    place(&mut b, 0, 4, 4);
    place(&mut b, 1, WALL_COLUMN + 2, 4);
    assert_eq!(weak(&b), Some(Weakened::Wall));
    check(&b, shoot, 40);
}

#[test]
fn the_moat_weakens_an_attacker_who_steps_in_to_strike() {
    let a = unit("a");
    let mut b = duel(&[(&a, 10)], &[(&a, 10)]).with_siege(3);
    to_first(&mut b);
    // A defender standing outside, struck from the moat or from dry ground.
    let moat = at(WALL_COLUMN - 1, 2);
    assert!(b.siege().unwrap().moat().contains(&moat));
    place(&mut b, 1, WALL_COLUMN - 2, 2);
    place(&mut b, 0, WALL_COLUMN - 4, 2);
    let legal = b.legal_actions();
    let wet_strike = Action::Attack { target: StackId(1), from: moat };
    assert!(legal.contains(&wet_strike), "{legal:?}");
    let dry = legal
        .iter()
        .find_map(|x| match x {
            Action::Attack { from, .. } if !b.siege().unwrap().moat().contains(from) => Some(*from),
            _ => None,
        })
        .expect("a dry hex to strike from");
    let wet = b.preview_attack(StackId(0), StackId(1), Some(moat)).unwrap();
    let dry = b.preview_attack(StackId(0), StackId(1), Some(dry)).unwrap();
    let (Answer::Certain { damage: w }, Answer::Certain { damage: d }) = (wet.answer, dry.answer)
    else {
        panic!("{wet:?} {dry:?}");
    };
    assert!(w.1 > d.1, "{w:?} {d:?}");
    check(&b, wet_strike, 60);
}

#[test]
fn machines_never_answer_and_luck_only_widens_the_answer() {
    let a = unit("a");
    let b = rigged(&[(&a, 5)], (0, 0, &[]), &[(&a, 5)], (0, 0, &[MachineKind::Thornbow]), 3);
    let machine = b.stacks().iter().find(|s| s.is_machine()).unwrap().id;
    let p = b
        .preview_attack(StackId(0), machine, Some(b.stacks[0].position))
        .unwrap();
    assert_eq!(p.answer, Answer::Never(NoAnswer::Machine));
    assert!(!b.stack(machine).unwrap().can_retaliate());
    // Friends are not previewed.
    assert_eq!(b.preview_attack(StackId(0), StackId(0), None), None);
    let lucky = rigged(&[(&a, 5)], (0, 3, &[]), &[(&a, 5)], (0, 0, &[]), 3);
    let plain = rigged(&[(&a, 5)], (0, 0, &[]), &[(&a, 5)], (0, 0, &[]), 3);
    let hex = lucky.stacks[0].position;
    let (l, p) = (
        lucky.preview_attack(StackId(0), StackId(1), Some(hex)).unwrap(),
        plain.preview_attack(StackId(0), StackId(1), Some(hex)).unwrap(),
    );
    // The blow itself is shown without luck.
    assert_eq!((l.damage, l.kills), (p.damage, p.kills));
    // A lucky blow (double damage) may leave fewer to strike back: the weakest answer drops.
    let (Answer::Certain { damage: ld } | Answer::IfItSurvives { damage: ld }) = l.answer else { panic!("{l:?}") };
    let Answer::Certain { damage: pd } = p.answer else { panic!("{p:?}") };
    assert_eq!(ld.1, pd.1);
    assert!(ld.0 <= pd.0, "{ld:?} {pd:?}");
}
