//! The New Game water choice: none, normal or islands; and the underground switched off.
use realm_adventure::*;
use realm_core::*;

fn pool() -> Vec<UnitId> {
    (0..6).map(|i| UnitId::new(format!("test.u{i}"))).collect()
}

fn water_tiles(g: &GeneratedMap) -> usize {
    let map = &g.map;
    (0..map.height as i32)
        .flat_map(|y| (0..map.width as i32).map(move |x| Tile::new(x, y)))
        .filter(|&t| map.terrain(t) == Some(Terrain::Water))
        .count()
}

fn make(size: u32, players: u8, seed: u64, water: Water, underground: bool) -> GeneratedMap {
    let params = MapParams { width: size, height: size, players, seed };
    generate_custom(params, water, underground, &pool(), &[]).expect("generate")
}

#[test]
fn a_dry_map_has_no_water_and_no_boats() {
    for seed in 0..6 {
        let g = make(36, 2, seed, Water::None, false);
        assert_eq!(water_tiles(&g), 0, "seed {seed}");
        assert!(!g.objects.values().any(|o| matches!(o, MapObject::Boat)), "seed {seed}");
    }
}

#[test]
fn island_maps_hold_more_water_than_normal_ones() {
    let (mut normal, mut islands) = (0, 0);
    for seed in 0..6 {
        normal += water_tiles(&make(72, 2, seed, Water::Normal, false));
        islands += water_tiles(&make(72, 2, seed, Water::Islands, false));
    }
    assert!(islands > normal * 3 / 2, "{islands} vs {normal}");
}

#[test]
fn every_water_choice_generates_at_every_size() {
    for water in Water::ALL {
        for (size, players) in [(36, 4), (72, 3), (108, 2)] {
            make(size, players, 11, water, size > 36);
        }
    }
}

#[test]
fn the_underground_can_be_left_out() {
    let g = make(72, 2, 3, Water::Normal, false);
    assert!(!g.objects.values().any(|o| matches!(o, MapObject::Deepway { .. })));
    assert_eq!(g.map.height, 72);
}
