use super::*;

/// A mixed roster covering every ability.
fn roster() -> Vec<UnitStats> {
    use Ability::*;
    let make = |id: &str, tier: u8, hp, speed, abilities: &[Ability]| {
        let mut s = with(id, abilities);
        s.tier = tier;
        s.hit_points = hp;
        s.speed = speed;
        s.attack = 4 + i32::from(tier);
        s.defense = 3 + i32::from(tier);
        s.damage_min = i32::from(tier);
        s.damage_max = i32::from(tier) * 3;
        s
    };
    vec![
        make("grunt", 1, 8, 4, &[]),
        make("slinger", 2, 11, 4, &[Ranged]),
        make("wisp", 3, 17, 7, &[Flying, Unanswerable]),
        make("brute", 4, 40, 3, &[Large, Vigilant]),
        make("reaver", 5, 55, 5, &[Cleave]),
        make("mender", 6, 90, 5, &[Large, Regenerate]),
        make("elder", 7, 160, 8, &[Large, Flying, Spellproof]),
        make("sniper", 5, 35, 6, &[Ranged]),
    ]
}

fn random_battle(seed: u64) -> Battle {
    use rand::{Rng, SeedableRng};
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed ^ 0x5eed);
    let roster = roster();
    let mut pick_army = || {
        let n = rng.gen_range(1..=6);
        (0..n)
            .map(|_| {
                let u = rng.gen_range(0..roster.len());
                (u, rng.gen_range(1..=40 / u32::from(roster[u].tier)))
            })
            .collect::<Vec<_>>()
    };
    let (a, d) = (pick_army(), pick_army());
    let refs = |army: &[(usize, u32)]| {
        army.iter()
            .map(|&(u, n)| (&roster[u], n))
            .collect::<Vec<_>>()
    };
    let hero = || {
        caster(
            3,
            40,
            vec![
                spell(
                    "bolt",
                    SpellTarget::Enemy,
                    SpellEffect::Damage {
                        base: 12,
                        per_arcana: 6,
                    },
                ),
                spell(
                    "blast",
                    SpellTarget::Hex,
                    SpellEffect::Damage {
                        base: 10,
                        per_arcana: 4,
                    },
                ),
            ],
        )
    };
    let all: Vec<&UnitStats> = roster.iter().collect();
    Battle::new(
        side(&refs(&a), hero()),
        side(&refs(&d), seed.is_multiple_of(2).then(|| hero().unwrap())),
        &lookup(&all),
        seed,
    )
    .unwrap()
}

fn play(mut battle: Battle) -> (Battle, Vec<Action>, Vec<BattleEvent>) {
    let (mut actions, mut events) = (Vec::new(), Vec::new());
    while battle.outcome().is_none() {
        let action = choose_action(&battle);
        assert_eq!(action, choose_action(&battle), "AI must be deterministic");
        assert!(
            battle.legal_actions().contains(&action),
            "illegal {action:?}"
        );
        events.extend(battle.apply(action.clone()).expect("AI action accepted"));
        actions.push(action);
        assert!(actions.len() < 20_000, "runaway battle");
    }
    (battle, actions, events)
}

#[test]
fn ai_battles_always_end_by_elimination_within_the_round_limit() {
    for seed in 0..300 {
        let (battle, _, _) = play(random_battle(seed));
        let outcome = battle.outcome().unwrap();
        assert_eq!(
            outcome.ending,
            Ending::Eliminated,
            "seed {seed}, round {}",
            battle.round()
        );
        assert!(battle.round() < ROUND_LIMIT, "seed {seed}");
        let winner = outcome.winner;
        assert!(!outcome.survivors[winner.index()].is_empty());
        assert!(outcome.survivors[winner.opponent().index()].is_empty());
    }
}

#[test]
fn stacks_never_overlap_each_other_or_obstacles() {
    for seed in 0..25 {
        let mut battle = random_battle(seed);
        while battle.outcome().is_none() {
            battle.apply(choose_action(&battle)).unwrap();
            let mut taken = battle.obstacles().to_vec();
            for s in battle.stacks().iter().filter(|s| s.alive()) {
                for hex in s.footprint() {
                    assert!(
                        field::in_bounds(hex) && !taken.contains(&hex),
                        "seed {seed}"
                    );
                    taken.push(hex);
                }
            }
        }
    }
}

#[test]
fn replaying_the_same_actions_gives_the_same_battle() {
    for seed in [1, 42, 1234] {
        let (first, actions, events) = play(random_battle(seed));
        let mut replay = random_battle(seed);
        let mut replayed = Vec::new();
        for action in actions {
            replayed.extend(replay.apply(action).unwrap());
        }
        assert_eq!(events, replayed);
        assert_eq!(first.outcome(), replay.outcome());
    }
}

#[test]
fn every_legal_action_is_accepted() {
    for seed in 0..6 {
        let mut battle = random_battle(seed);
        for _ in 0..12 {
            if battle.outcome().is_some() {
                break;
            }
            for action in battle.legal_actions() {
                let result = battle.clone().apply(action.clone());
                assert!(result.is_ok(), "{action:?}: {result:?}");
            }
            battle.apply(choose_action(&battle)).unwrap();
        }
    }
}

#[test]
fn shooters_prefer_the_most_kills_times_tier() {
    let archer = {
        let mut s = with("r", &[Ability::Ranged]);
        s.speed = 9;
        s
    };
    let cheap = unit("cheap");
    let mut dear = unit("dear");
    dear.tier = 5;
    let battle = duel(&[(&archer, 10)], &[(&cheap, 20), (&dear, 20)]);
    assert_eq!(choose_action(&battle), Action::Shoot { target: StackId(2) });
}

#[test]
fn melee_takes_the_most_valuable_target_in_reach_else_advances() {
    let fast = {
        let mut s = unit("f");
        s.speed = 6;
        s
    };
    let cheap = unit("cheap");
    let mut dear = unit("dear");
    dear.tier = 6;
    let mut battle = duel(&[(&fast, 10)], &[(&cheap, 20), (&dear, 20)]);
    let before = battle.stacks[1]
        .position
        .distance(battle.stacks[0].position);
    let Action::Move(to) = choose_action(&battle) else {
        panic!("should advance");
    };
    assert!(to.distance(battle.stacks[1].position) < before);
    place(&mut battle, 0, 5, 5);
    place(&mut battle, 1, 8, 3);
    place(&mut battle, 2, 8, 7);
    assert!(matches!(
        choose_action(&battle),
        Action::Attack {
            target: StackId(2),
            ..
        }
    ));
}

#[test]
fn advance_goes_around_a_wall() {
    let a = unit("a");
    let mut battle = duel(&[(&a, 1)], &[(&a, 1)]);
    place(&mut battle, 0, 5, 5);
    place(&mut battle, 1, 9, 5);
    // A wall with its only gap at the bottom.
    battle.obstacles = (0..10).map(|row| at(7, row)).collect();
    for _ in 0..40 {
        if matches!(choose_action(&battle), Action::Attack { .. }) {
            return;
        }
        let action = if active(&battle) == 0 {
            choose_action(&battle)
        } else {
            Action::Defend
        };
        battle.apply(action).unwrap();
    }
    panic!("never got round the wall");
}

#[test]
fn casts_only_when_the_spell_beats_the_attack() {
    let a = unit("a");
    let bolt = |base| {
        vec![spell(
            "bolt",
            SpellTarget::Enemy,
            SpellEffect::Damage {
                base,
                per_arcana: 0,
            },
        )]
    };
    let strong = with_heroes(&[(&a, 1)], caster(0, 20, bolt(60)), &[(&a, 20)], None);
    assert!(matches!(choose_action(&strong), Action::Cast { .. }));

    let mut weak = with_heroes(&[(&a, 50)], caster(0, 20, bolt(5)), &[(&a, 20)], None);
    place(&mut weak, 0, 6, 5);
    place(&mut weak, 1, 7, 5);
    assert!(matches!(choose_action(&weak), Action::Attack { .. }));
}

#[test]
fn never_blasts_when_its_own_side_would_suffer_more() {
    let a = unit("a");
    let blast = spell(
        "blast",
        SpellTarget::Hex,
        SpellEffect::Damage {
            base: 50,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(&[(&a, 20)], caster(0, 20, vec![blast]), &[(&a, 1)], None);
    place(&mut battle, 0, 6, 5);
    place(&mut battle, 1, 7, 5);
    if let Action::Cast {
        target: CastTarget::Hex(centre),
        ..
    } = choose_action(&battle)
    {
        assert!(battle.stacks[0].position.distance(centre) > 1);
    }
}

#[test]
fn regenerators_that_outheal_each_other_still_finish() {
    let mut troll = with("t", &[Ability::Regenerate]);
    troll.hit_points = 200;
    let (battle, _, _) = play(duel(&[(&troll, 1)], &[(&troll, 1)]));
    assert_eq!(battle.outcome().unwrap().ending, Ending::Eliminated);
}

#[test]
fn heals_a_badly_hurt_stack_when_that_saves_more_than_it_could_kill() {
    let a = unit("a");
    let heal = spell(
        "mend",
        SpellTarget::Ally,
        SpellEffect::Heal {
            base: 100,
            per_arcana: 0,
        },
    );
    let mut battle = with_heroes(&[(&a, 20)], caster(0, 20, vec![heal]), &[(&a, 20)], None);
    assert!(
        !matches!(choose_action(&battle), Action::Cast { .. }),
        "nobody is hurt yet"
    );
    battle.stacks[0].take_damage(150);
    assert!(matches!(
        choose_action(&battle),
        Action::Cast {
            target: CastTarget::Stack(StackId(0)),
            ..
        }
    ));
}

#[test]
fn stuns_a_dangerous_enemy_only_once() {
    let a = unit("a");
    let mut brute = unit("brute");
    brute.speed = 1;
    brute.tier = 6;
    brute.damage_min = 20;
    brute.damage_max = 20;
    let snare = spell("snare", SpellTarget::Enemy, SpellEffect::Stun);
    let mut battle = with_heroes(
        &[(&a, 5)],
        caster(0, 20, vec![snare]),
        &[(&brute, 10)],
        None,
    );
    assert!(matches!(choose_action(&battle), Action::Cast { .. }));
    battle.stacks[1].stunned = true;
    assert!(!matches!(choose_action(&battle), Action::Cast { .. }));
}
