//! Terrain grid and step costs.

use realm_core::Tile;
use serde::{Deserialize, Serialize};

/// Cost of entering a road tile, in movement points.
pub const ROAD_COST: i32 = 50;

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

    /// Cost of one 8-direction step. Set by the tile entered; diagonals cost 1.41 times as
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
