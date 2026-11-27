//! The planned-move preview.

use realm_adventure::Map;
use realm_core::Tile;

/// For each step of a path from `from`: whether a hero with `movement` points gets there today.
pub fn today_steps(map: &Map, from: Tile, tiles: &[Tile], movement: i32) -> Vec<bool> {
    let (mut at, mut left, mut reachable) = (from, movement, true);
    tiles
        .iter()
        .map(|&next| {
            match map.step_cost(at, next) {
                Some(cost) if reachable && cost <= left => left -= cost,
                _ => reachable = false,
            }
            at = next;
            reachable
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_adventure::Terrain;

    fn row(n: i32) -> Vec<Tile> {
        (1..=n).map(|x| Tile::new(x, 0)).collect()
    }

    #[test]
    fn steps_are_reachable_until_movement_runs_out() {
        let map = Map::filled(8, 2, Terrain::Grass);
        assert_eq!(today_steps(&map, Tile::new(0, 0), &row(4), 250), [true, true, false, false]);
        assert_eq!(today_steps(&map, Tile::new(0, 0), &row(2), 200), [true, true]);
        assert_eq!(today_steps(&map, Tile::new(0, 0), &row(2), 0), [false, false]);
    }

    #[test]
    fn once_unaffordable_later_cheap_steps_stay_unreachable() {
        let mut map = Map::filled(8, 2, Terrain::Grass);
        map.set_terrain(Tile::new(2, 0), Terrain::Swamp);
        map.set_road(Tile::new(3, 0), true);
        assert_eq!(today_steps(&map, Tile::new(0, 0), &row(3), 180), [true, false, false]);
    }

    #[test]
    fn a_portal_jump_in_the_list_ends_todays_walk() {
        let map = Map::filled(8, 2, Terrain::Grass);
        let tiles = [Tile::new(1, 0), Tile::new(6, 1)];
        assert_eq!(today_steps(&map, Tile::new(0, 0), &tiles, 900), [true, false]);
    }
}
