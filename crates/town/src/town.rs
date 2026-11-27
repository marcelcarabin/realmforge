//! The town state itself.

use realm_core::{Army, BuildingId, FactionId, PlayerId, Tile, TownId, UnitId};
use serde::{Deserialize, Serialize};

/// A town on the adventure map: its buildings, recruit pool and garrison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Town {
    pub id: TownId,
    pub name: String,
    pub faction: FactionId,
    /// `None` for neutral towns.
    pub owner: Option<PlayerId>,
    pub position: Tile,
    pub built: Vec<BuildingId>,
    /// True once a building was constructed today; only one build per day is allowed.
    pub built_today: bool,
    /// Recruit pool: creatures available to recruit, per unit type.
    pub available: Vec<(UnitId, u32)>,
    pub garrison: Army,
}

impl Town {
    /// A new town with no buildings, an empty pool and an empty garrison.
    pub fn new(
        id: TownId,
        name: impl Into<String>,
        faction: FactionId,
        position: Tile,
        owner: Option<PlayerId>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            faction,
            owner,
            position,
            built: Vec::new(),
            built_today: false,
            available: Vec::new(),
            garrison: Army::default(),
        }
    }

    /// Whether `b` stands in this town.
    pub fn has_building(&self, b: &BuildingId) -> bool {
        self.built.contains(b)
    }

    /// Creatures of `unit` currently in the recruit pool.
    pub fn pool_count(&self, unit: &UnitId) -> u32 {
        self.available.iter().find(|(u, _)| u == unit).map_or(0, |(_, n)| *n)
    }

    /// Adds `count` creatures of `unit` to the recruit pool, creating the entry if needed.
    pub fn add_to_pool(&mut self, unit: &UnitId, count: u32) {
        if count == 0 {
            return;
        }
        match self.available.iter_mut().find(|(u, _)| u == unit) {
            Some((_, n)) => *n = n.saturating_add(count),
            None => self.available.push((unit.clone(), count)),
        }
    }
}
