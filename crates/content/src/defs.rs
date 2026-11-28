//! Definitions for factions and town buildings. Units, spells and heroes use `realm_core` types.

use realm_core::{BuildingId, FactionId, Resources, ResourceKind, UnitId, UnitStats};
use serde::{Deserialize, Serialize};

/// A faction: a name, a rare resource that its top tier needs, and its creatures tier 1 to 7.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionDef {
    pub id: FactionId,
    pub name: String,
    pub description: String,
    /// The resource the faction's tier 7 creature costs (and its tier 7 dwelling).
    pub rare_resource: ResourceKind,
    /// The faction's creatures, ordered from tier 1 to tier 7.
    pub units: Vec<UnitId>,
}

/// A building a town can construct.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingDef {
    pub id: BuildingId,
    pub name: String,
    /// `None` for buildings every town may build; `Some` for a faction's own buildings.
    #[serde(default)]
    pub faction: Option<FactionId>,
    pub cost: Resources,
    /// Buildings that must already stand before this one can be built.
    #[serde(default)]
    pub requires: Vec<BuildingId>,
    pub effect: BuildingEffect,
}

/// What a building does for its town.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingEffect {
    /// Recruits creatures of this tier (1..=7) each week.
    Dwelling { tier: u8 },
    /// Adds `growth_bonus` creatures per week to the dwelling of this tier, and lets the town
    /// recruit (and upgrade troops to) the upgraded form of its creature.
    DwellingUpgrade { tier: u8, growth_bonus: i32 },
    /// Adds this much to the owner's income every week.
    Income(Resources),
    /// Teaches spells up to this level (1..=4).
    SpellGuild { level: u8 },
    /// Adds this much defense to the town's garrison in a siege.
    Fort { defense_bonus: i32 },
    /// Stone fortifications (1..=3): attacking the town becomes a siege. Level 1 is walls
    /// and a gate, level 2 adds a central arrow tower, level 3 two more towers and a moat.
    Fortification { level: u8 },
    /// Lets the owner trade resources.
    Market,
    /// Lets the owner hire heroes.
    Tavern,
    /// Sells war machines to heroes in the town.
    ForgeYard,
    /// Gossip from every court: lets the owner read the rival ledger. Two or more halls
    /// show exact figures instead of bands.
    Ledger,
}

/// The better form of a creature, recruited once its dwelling's upgrade
/// ([`BuildingEffect::DwellingUpgrade`]) stands. It keeps the base creature's faction and
/// tier and is not listed among the faction's seven units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpgradeDef {
    /// The creature this one improves on.
    pub from: UnitId,
    pub unit: UnitStats,
}
