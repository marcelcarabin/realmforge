//! Terrain grid and step costs.

use realm_core::Tile;
use serde::{Deserialize, Serialize};

/// Cost of entering a road tile, in movement points.
pub const ROAD_COST: i32 = 50;
/// Cost of sailing onto a water tile aboard a boat, in movement points.
pub const SAIL_COST: i32 = 75;
/// Movement a hero must have left to board a boat or to land from one. Doing either then
/// takes all that is left: the rest of the day goes into it.
pub const BOARD_STEP: i32 = 100;
/// What route planning charges for boarding or landing: about half a day is lost to each.
pub const BOARD_PLAN_COST: i32 = 750;

/// One step of a journey over land and water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TravelStep {
    /// The price route planning puts on it.
    pub cost: i32,
    /// Boarding or landing: it takes whatever movement is left.
    pub ends_day: bool,
}

impl TravelStep {
    /// Movement a hero must have left to take the step.
    pub fn needed(self) -> i32 {
        if self.ends_day {
            BOARD_STEP
        } else {
            self.cost
        }
    }

    /// Movement left of `movement` after taking the step, which must be affordable.
    pub fn left_after(self, movement: i32) -> i32 {
        if self.ends_day {
            0
        } else {
            movement - self.cost
        }
    }
}

/// Ground type of a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Terrain {
    Grass,
    Forest,
    Hills,
    Sand,
    Snow,
    Swamp,
    Water,
    Mountain,
}

impl Terrain {
    /// Movement points to enter this terrain off-road; `None` if impassable.
    pub fn movement_cost(self) -> Option<i32> {
        match self {
            Terrain::Grass => Some(100),
            Terrain::Hills => Some(130),
            Terrain::Sand => Some(135),
            Terrain::Forest => Some(140),
            Terrain::Snow => Some(145),
            Terrain::Swamp => Some(165),
            Terrain::Water | Terrain::Mountain => None,
        }
    }
}

/// A rectangular terrain grid with a road flag per tile. Row-major.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<Terrain>,
    pub roads: Vec<bool>,
}

impl Map {
    /// A road-less map of a single terrain.
    pub fn filled(width: u32, height: u32, terrain: Terrain) -> Self {
        let len = width as usize * height as usize;
        Self {
            width,
            height,
            tiles: vec![terrain; len],
            roads: vec![false; len],
        }
    }

    /// Row-major index of a tile, if it is on the map.
    pub fn index(&self, at: Tile) -> Option<usize> {
        let x = u32::try_from(at.x).ok().filter(|&x| x < self.width)?;
        let y = u32::try_from(at.y).ok().filter(|&y| y < self.height)?;
        Some(y as usize * self.width as usize + x as usize)
    }

    pub fn contains(&self, at: Tile) -> bool {
        self.index(at).is_some()
    }

    pub fn terrain(&self, at: Tile) -> Option<Terrain> {
        self.tiles.get(self.index(at)?).copied()
    }

    /// Does nothing off the map.
    pub fn set_terrain(&mut self, at: Tile, terrain: Terrain) {
        if let Some(slot) = self.index(at).and_then(|i| self.tiles.get_mut(i)) {
            *slot = terrain;
        }
    }

    pub fn has_road(&self, at: Tile) -> bool {
        self.index(at)
            .and_then(|i| self.roads.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// Does nothing off the map.
    pub fn set_road(&mut self, at: Tile, road: bool) {
        if let Some(slot) = self.index(at).and_then(|i| self.roads.get_mut(i)) {
            *slot = road;
        }
    }

    /// True for on-map land.
    pub fn passable(&self, at: Tile) -> bool {
        self.terrain(at).and_then(Terrain::movement_cost).is_some()
    }

    pub fn is_water(&self, at: Tile) -> bool {
        self.terrain(at) == Some(Terrain::Water)
    }

    /// One 8-direction step of a journey: walking, sailing, boarding (land to water) or
    /// landing (water to land). Whether a boat is there to board is not the map's business.
    /// `None` if the tiles are not neighbours or `to` is a mountain or off the map.
    pub fn travel_step(&self, from: Tile, to: Tile) -> Option<TravelStep> {
        let (dx, dy) = (from.x.abs_diff(to.x), from.y.abs_diff(to.y));
        if dx.max(dy) != 1 {
            return None;
        }
        let plain = |cost| TravelStep {
            cost,
            ends_day: false,
        };
        let change = TravelStep {
            cost: BOARD_PLAN_COST,
            ends_day: true,
        };
        match (self.is_water(from), self.is_water(to)) {
            (false, false) => self.step_cost(from, to).map(plain),
            (true, true) => Some(plain(if dx + dy == 2 {
                diagonal(SAIL_COST)
            } else {
                SAIL_COST
            })),
            (false, true) => Some(change),
            (true, false) => self.passable(to).then_some(change),
        }
    }

    /// How many leading steps of a walk from `from` a hero with `movement` points takes
    /// today.
    pub fn steps_today(&self, from: Tile, tiles: &[Tile], movement: i32) -> usize {
        let (mut at, mut left) = (from, movement);
        tiles
            .iter()
            .take_while(|&&next| {
                let step = self.travel_step(at, next);
                at = next;
                match step {
                    Some(step) if step.needed() <= left => {
                        left = step.left_after(left);
                        true
                    }
                    _ => {
                        left = -1;
                        false
                    }
                }
            })
            .count()
    }

    /// Cost of one 8-direction step on foot. Set by the tile entered; diagonals cost 1.41 times as
    /// much, rounded. `None` if the tiles are not neighbours or `to` cannot be entered.
    pub fn step_cost(&self, from: Tile, to: Tile) -> Option<i32> {
        let (dx, dy) = (from.x.abs_diff(to.x), from.y.abs_diff(to.y));
        if dx.max(dy) != 1 {
            return None;
        }
        let ground = self.terrain(to)?.movement_cost()?;
        let base = if self.has_road(to) { ROAD_COST } else { ground };
        Some(if dx + dy == 2 { diagonal(base) } else { base })
    }
}

pub(crate) const fn diagonal(cost: i32) -> i32 {
    (cost * 141 + 50) / 100
}
