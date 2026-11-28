//! Things standing on the adventure map.

use crate::map::Map;
use realm_core::{ArtifactId, HeroId, PlayerId, ResourceKind, Tile, TownId, UnitId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;

/// Which hero attribute a shrine raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttributeKind {
    Might,
    Ward,
    Arcana,
    Lore,
}

/// One object per tile. Every object blocks passage; heroes may end a move on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapObject {
    Town(TownId),
    Mine {
        kind: ResourceKind,
        owner: Option<PlayerId>,
    },
    Pile {
        kind: ResourceKind,
        amount: i64,
    },
    Chest {
        gold: i64,
    },
    /// Raises one attribute, once per hero.
    Shrine {
        attribute: AttributeKind,
        amount: i32,
    },
    /// Neutral creatures. They hold their own tile and the eight around it.
    Guard {
        unit: UnitId,
        count: u32,
    },
    /// Sends a hero to `to`.
    Portal {
        to: Tile,
    },
    /// A neutral dwelling of one creature. Creatures gather there each week; whoever
    /// visits flags it and may recruit them.
    Lair {
        unit: UnitId,
        available: u32,
        owner: Option<PlayerId>,
    },
    /// Trades resources, at poorer rates than a town market, with any hero standing on it.
    TradingPost,
    /// Reveals a wide stretch of the map, once for each player.
    Observatory {
        #[serde(default)]
        seen_by: Vec<PlayerId>,
    },
    /// Refills a hero's focus, once for each hero every week.
    Wellspring {
        #[serde(default)]
        drawn: Vec<HeroId>,
    },
    /// One particular treasure lying in the open, there for the taking.
    Relic {
        artifact: ArtifactId,
    },
    /// The mouth of a way between the surface and the underground; `to` is its other mouth,
    /// on the other layer. Walking onto it brings a hero out there and the walk goes on.
    Deepway {
        to: Tile,
    },
    /// An empty boat on a water tile. A hero beside it may board it; it is off the map
    /// while a hero is aboard, and stays wherever the hero leaves it.
    Boat,
    /// Pays gold and a little timber to each player who calls, once a week.
    Watermill {
        #[serde(default)]
        visited: Vec<PlayerId>,
    },
    /// Pays a rare resource, a different draw each week (see [`crate::windmill_yield`]), to
    /// each player who calls.
    Windmill {
        seed: u32,
        #[serde(default)]
        visited: Vec<PlayerId>,
    },
    /// A cave of creatures. While `guards` of them hold it, stepping in means a battle. Once
    /// cleared it is flagged, and each week offers its flag's owner creatures for hire.
    Cave {
        unit: UnitId,
        guards: u32,
        available: u32,
        owner: Option<PlayerId>,
    },
    /// A scholar who gives each hero one lesson.
    Hermit {
        #[serde(default)]
        taught: Vec<HeroId>,
    },
    /// Grants luck for a hero's next battle, once a week for each hero.
    CharmFont {
        #[serde(default)]
        drunk: Vec<HeroId>,
    },
    /// A signpost with a line to read (see [`crate::signpost_text`]).
    Signpost {
        line: u8,
    },
}

impl MapObject {
    /// The neutral creatures a hero must beat here: a guard, or the keepers of a cave not
    /// yet cleared.
    pub fn neutral(&self) -> Option<(&UnitId, u32)> {
        match self {
            Self::Guard { unit, count } => Some((unit, *count)),
            Self::Cave { unit, guards, .. } if *guards > 0 => Some((unit, *guards)),
            _ => None,
        }
    }
}

/// How far an observatory reveals the map around itself.
pub const OBSERVATORY_SIGHT: i32 = 14;

/// What a flagged mine pays its owner each day.
pub fn daily_income(kind: ResourceKind) -> i64 {
    match kind {
        ResourceKind::Gold => 600,
        ResourceKind::Timber | ResourceKind::Stone => 3,
        ResourceKind::Aether | ResourceKind::Glimmer | ResourceKind::Brimsalt => 1,
    }
}

/// The guard whose zone covers `at`. With several, `preferred` wins if it is one of them.
pub(crate) fn guard_covering(
    map: &Map,
    objects: &HashMap<Tile, MapObject>,
    at: Tile,
    preferred: Option<Tile>,
) -> Option<Tile> {
    // Guards stand on land and their zones stop at the shore.
    if map.is_water(at) {
        return None;
    }
    let mut found = None;
    for n in at.neighbors() {
        if map.contains(n) && matches!(objects.get(&n), Some(MapObject::Guard { .. })) {
            if preferred == Some(n) {
                return preferred;
            }
            found = found.or(Some(n));
        }
    }
    found
}

/// Serializes the object table as a position-sorted list: struct keys are not valid in every
/// save format, and sorting keeps identical worlds byte-identical.
pub(crate) mod as_list {
    use super::*;

    pub fn serialize<S: Serializer>(
        objects: &HashMap<Tile, MapObject>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        let mut list: Vec<(&Tile, &MapObject)> = objects.iter().collect();
        list.sort_by_key(|(at, _)| **at);
        list.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<HashMap<Tile, MapObject>, D::Error> {
        Ok(Vec::<(Tile, MapObject)>::deserialize(d)?
            .into_iter()
            .collect())
    }
}
