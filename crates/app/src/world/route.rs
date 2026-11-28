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

/// For each step of a path from `from`: the day it is walked on, 0 being today. A hero starts
/// with `movement` points and gets `daily` more each morning. A jump between tiles that are
/// not neighbours (a portal) costs nothing.
pub fn step_days(map: &Map, from: Tile, tiles: &[Tile], movement: i32, daily: i32) -> Vec<u32> {
    let (mut at, mut left, mut day) = (from, movement, 0);
    tiles
        .iter()
        .map(|&next| {
            let cost = map.step_cost(at, next).unwrap_or(0);
            if cost > left {
                day += 1;
                left = daily.max(cost);
            }
            left -= cost;
            at = next;
            day
        })
        .collect()
}

/// What a planned walk costs: today, and in days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Movement spent today.
    pub today: i32,
    /// Movement left at the end of today's part of the walk.
    pub left: i32,
    /// Days the whole walk takes, today counting as one.
    pub days: u32,
}

pub fn summary(map: &Map, from: Tile, tiles: &[Tile], movement: i32, daily: i32) -> Summary {
    let days = step_days(map, from, tiles, movement, daily);
    let mut today = 0;
    let mut at = from;
    for (&next, &day) in tiles.iter().zip(&days) {
        if day > 0 {
            break;
        }
        today += map.step_cost(at, next).unwrap_or(0);
        at = next;
    }
    Summary { today, left: movement - today, days: days.last().map_or(1, |d| d + 1) }
}

/// The label on the destination flag: "-600 · 900 left", or "3 days".
pub fn label(s: Summary) -> String {
    if s.days <= 1 {
        format!("-{} \u{b7} {} left", s.today, s.left)
    } else {
        format!("{} days", s.days)
    }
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

    #[test]
    fn a_long_walk_is_split_into_days() {
        let map = Map::filled(16, 2, Terrain::Grass);
        assert_eq!(step_days(&map, Tile::new(0, 0), &row(7), 250, 300), [0, 0, 1, 1, 1, 2, 2]);
        let s = summary(&map, Tile::new(0, 0), &row(7), 250, 300);
        assert_eq!(s, Summary { today: 200, left: 50, days: 3 });
        assert_eq!(label(s), "3 days");
        let s = summary(&map, Tile::new(0, 0), &row(2), 900, 1500);
        assert_eq!(label(s), "-200 \u{b7} 700 left");
    }

    #[test]
    fn a_spent_hero_starts_tomorrow() {
        let map = Map::filled(8, 2, Terrain::Grass);
        assert_eq!(step_days(&map, Tile::new(0, 0), &row(2), 0, 1500), [1, 1]);
        assert_eq!(summary(&map, Tile::new(0, 0), &row(2), 0, 1500).days, 2);
    }
}
