use super::*;

#[test]
fn offset_and_axial_round_trip() {
    for hex in field::all_hexes() {
        let (col, row) = field::to_offset(hex);
        assert_eq!(at(col, row), hex);
        assert!(field::in_bounds(hex));
    }
    assert_eq!(field::all_hexes().count(), 165);
    for outside in [
        at(-1, 0),
        at(15, 3),
        at(0, -1),
        at(0, 11),
        Hex::new(i32::MAX, 0),
    ] {
        assert!(!field::in_bounds(outside));
    }
}

#[test]
fn armies_deploy_at_opposite_edges() {
    let small = unit("small");
    let large = with("large", &[Ability::Large]);
    let battle = duel(&[(&small, 3), (&large, 2)], &[(&small, 3), (&large, 2)]);
    let columns: Vec<Vec<i32>> = battle
        .stacks()
        .iter()
        .map(|s| s.footprint().map(|h| field::to_offset(h).0).collect())
        .collect();
    assert_eq!(columns, [vec![0], vec![1, 0], vec![14], vec![13, 14]]);
}

#[test]
fn bad_input_is_rejected() {
    let a = unit("a");
    let units = lookup(&[&a]);
    let build = |attacker, defender| Battle::new(attacker, defender, &units, 1).map(|_| ());
    assert_eq!(
        build(side(&[], None), side(&[(&a, 1)], None)),
        Err(SetupError::EmptyArmy(Side::Attacker))
    );
    assert_eq!(
        build(side(&[(&a, 1)], None), side(&[(&a, 0)], None)),
        Err(SetupError::EmptyArmy(Side::Defender))
    );
    assert_eq!(
        build(side(&[(&a, 1)], None), side(&[(&unit("ghost"), 1)], None)),
        Err(SetupError::UnknownUnit(UnitId::new("ghost")))
    );
}

#[test]
fn obstacles_are_seeded_spaced_and_mid_field() {
    let a = unit("a");
    let units = lookup(&[&a]);
    let build =
        |seed| Battle::new(side(&[(&a, 1)], None), side(&[(&a, 1)], None), &units, seed).unwrap();
    for seed in 0..100 {
        let obstacles = build(seed).obstacles().to_vec();
        assert_eq!(obstacles, build(seed).obstacles());
        assert!((1..=8).contains(&obstacles.len()));
        for (i, o) in obstacles.iter().enumerate() {
            assert!((3..=11).contains(&field::to_offset(*o).0));
            assert!(obstacles[i + 1..].iter().all(|p| p.distance(*o) >= 3));
        }
    }
    assert_ne!(build(1).obstacles(), build(2).obstacles());
}
