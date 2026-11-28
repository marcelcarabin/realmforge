//! Hero skills that act inside a battle: Volley Drill, Warding and Siegecraft.

use super::*;

fn skilled(kind: SkillKind, rank: u8, spells: Vec<SpellDef>) -> Option<HeroSetup> {
    Some(HeroSetup { focus: 100_000, spells, skills: vec![Skill { kind, rank }], ..Default::default() })
}

/// Damage of the attacker's first shot, from a fixed seed.
fn shot_damage(hero: Option<HeroSetup>, distance: i32) -> u64 {
    let (archer, target) = (with("archer", &[Ability::Ranged]), unit("target"));
    let mut battle = with_heroes(&[(&archer, 10)], hero, &[(&target, 50)], None);
    place(&mut battle, 0, 0, 5);
    place(&mut battle, 1, distance, 5);
    let events = battle.apply(Action::Shoot { target: StackId(1) }).unwrap();
    events
        .iter()
        .find_map(|e| match e {
            BattleEvent::Damaged { stack: StackId(1), damage, .. } => Some(*damage),
            _ => None,
        })
        .expect("the shot lands")
}

#[test]
fn volley_drill_adds_shot_damage_by_rank() {
    let plain = shot_damage(None, 5);
    let ranks: Vec<u64> = (1..=3).map(|r| shot_damage(skilled(SkillKind::Volley, r, vec![]), 5)).collect();
    // Same seed, same rolls: only the skill differs.
    assert_eq!(ranks[0], plain * 110 / 100);
    assert_eq!(ranks[1], plain * 120 / 100);
    assert_eq!(ranks[2], plain * 135 / 100);
}

#[test]
fn a_volley_master_ignores_long_range() {
    let far = shot_damage(None, 14);
    let near = shot_damage(None, 5);
    assert!(far < near, "long range halves a plain shot");
    let adept = shot_damage(skilled(SkillKind::Volley, 2, vec![]), 14);
    assert_eq!(adept, far * 120 / 100, "an Adept is still halved at long range");
    let master = shot_damage(skilled(SkillKind::Volley, 3, vec![]), 14);
    assert_eq!(master, near * 135 / 100);
}

#[test]
fn volley_drill_does_not_touch_melee() {
    let a = unit("a");
    let blow = |hero| {
        let mut battle = with_heroes(&[(&a, 10)], hero, &[(&a, 50)], None);
        place(&mut battle, 0, 4, 5);
        place(&mut battle, 1, 5, 5);
        let events = battle.apply(Action::Attack { target: StackId(1), from: at(4, 5) }).unwrap();
        events
            .iter()
            .find_map(|e| match e {
                BattleEvent::Damaged { stack: StackId(1), damage, .. } => Some(*damage),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(blow(None), blow(skilled(SkillKind::Volley, 3, vec![])));
}

/// How many of `casts` bolts fail on a defender whose hero has Warding at `rank`.
fn resisted(rank: u8, casts: usize) -> usize {
    let a = unit("a");
    let bolt = spell("bolt", SpellTarget::Enemy, SpellEffect::Damage { base: 1, per_arcana: 0 });
    let warden = if rank == 0 { None } else { skilled(SkillKind::Warding, rank, vec![]) };
    let mut battle = with_heroes(&[(&a, 10)], skilled(SkillKind::Swordcraft, 1, vec![bolt]), &[(&a, 500)], warden);
    let mut failed = 0;
    for _ in 0..casts {
        let events = battle.apply(Action::Cast { spell: SpellId::new("bolt"), target: CastTarget::Stack(StackId(1)) }).unwrap();
        failed += events.iter().filter(|e| matches!(e, BattleEvent::SpellResisted { .. })).count();
        // Both stacks pass the round so the hero may cast again.
        while battle.heroes[0].as_ref().is_some_and(|h| h.has_cast) && battle.outcome().is_none() {
            battle.apply(Action::Defend).unwrap();
        }
    }
    failed
}

#[test]
fn warding_makes_enemy_spells_fail_more_often_by_rank() {
    assert_eq!(resisted(0, 60), 0);
    let counts: Vec<usize> = (1..=3).map(|r| resisted(r, 150)).collect();
    // 15%, 25%, 40% of 150 casts, give or take.
    assert!((10..=40).contains(&counts[0]), "{counts:?}");
    assert!((22..=55).contains(&counts[1]), "{counts:?}");
    assert!((42..=80).contains(&counts[2]), "{counts:?}");
    assert!(counts[0] < counts[2]);
}

#[test]
fn warding_does_not_stop_friendly_spells() {
    let a = unit("a");
    let haste = spell("haste", SpellTarget::Ally, SpellEffect::BuffSpeed { amount: 2, rounds: 2 });
    let mut battle = with_heroes(&[(&a, 10)], skilled(SkillKind::Warding, 3, vec![haste]), &[(&a, 10)], None);
    for _ in 0..20 {
        let events = battle.apply(Action::Cast { spell: SpellId::new("haste"), target: CastTarget::Stack(StackId(0)) }).unwrap();
        assert!(!events.iter().any(|e| matches!(e, BattleEvent::SpellResisted { .. })));
        battle.apply(Action::Defend).unwrap();
        battle.apply(Action::Defend).unwrap();
    }
}

#[test]
fn spells_cast_are_logged_per_side() {
    let a = unit("a");
    let bolt = spell("bolt", SpellTarget::Enemy, SpellEffect::Damage { base: 1, per_arcana: 0 });
    let mut battle = with_heroes(&[(&a, 10)], skilled(SkillKind::Insight, 1, vec![bolt]), &[(&a, 50)], None);
    battle.apply(Action::Cast { spell: SpellId::new("bolt"), target: CastTarget::Stack(StackId(1)) }).unwrap();
    assert_eq!(battle.spells_cast(Side::Attacker), &[SpellId::new("bolt")]);
    assert!(battle.spells_cast(Side::Defender).is_empty());
}

/// Wall damage the catapult does over `rounds` rounds, and stones thrown.
fn catapult(rank: u8, rounds: usize) -> (u32, usize, usize) {
    let a = unit("a");
    let hero = if rank == 0 { None } else { skilled(SkillKind::Siegecraft, rank, vec![]) };
    let mut battle = with_heroes(&[(&a, 50)], hero, &[(&a, 50)], None).with_siege(1);
    let (mut damage, mut stones, mut misses) = (0, 0, 0);
    for _ in 0..rounds {
        let round = battle.round();
        while battle.round() == round && battle.outcome().is_none() {
            for e in battle.apply(Action::Defend).unwrap() {
                if let BattleEvent::CatapultFired { damage: d, .. } = e {
                    damage += d;
                    stones += 1;
                    misses += usize::from(d == 0);
                }
            }
        }
    }
    (damage, stones, misses)
}

#[test]
fn siegecraft_aims_truer_and_a_master_throws_twice() {
    let (plain, plain_stones, _) = catapult(0, 8);
    assert_eq!(plain_stones, 8);
    let (_, adept_stones, _) = catapult(2, 8);
    assert_eq!(adept_stones, 8, "an Adept still throws once a round");
    let (master, master_stones, master_misses) = catapult(3, 8);
    assert!(master_stones > 8, "a Master throws a second stone each round while walls stand");
    assert_eq!(master_misses, 0, "a Master never misses");
    assert!(master > plain, "{master} vs {plain}");
}

#[test]
fn siegecraft_adept_creatures_batter_harder() {
    let a = unit("a");
    let blow = |rank: u8| {
        let hero = if rank == 0 { None } else { skilled(SkillKind::Siegecraft, rank, vec![]) };
        let mut b = with_heroes(&[(&a, 5)], hero, &[(&a, 5)], None).with_siege(1);
        let wall = b.siege().unwrap().segment_at(at(WALL_COLUMN, 4)).unwrap();
        place(&mut b, 0, WALL_COLUMN - 1, 4);
        let events = b.apply(Action::Batter { segment: wall, from: at(WALL_COLUMN - 1, 4) }).unwrap();
        events
            .iter()
            .find_map(|e| match e {
                BattleEvent::Battered { damage, .. } => Some(*damage),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(blow(1), blow(0));
    assert_eq!(blow(2), blow(0) + 1);
}
