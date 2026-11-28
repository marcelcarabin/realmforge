//! Definitions for factions and town buildings. Units, spells and heroes use `realm_core` types.

use realm_core::{ArtifactSetId, Attribute, Attributes, Bonus, BuildingId, FactionId, HeroClass, Resources, ResourceKind, SkillKind, UnitId, UnitStats};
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
    /// How the faction's heroes of each class grow: one entry per [`HeroClass`].
    #[serde(default)]
    pub classes: Vec<ClassDef>,
}

/// Weight of a skill a class does not list.
pub const DEFAULT_SKILL_WEIGHT: u32 = 1;

/// How a faction's heroes of one class grow as they gain levels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassDef {
    pub class: HeroClass,
    /// The class's name within its faction, e.g. "Forgemarshal".
    pub title: String,
    pub description: String,
    /// Relative chance of each attribute being the one that rises at a new level.
    pub attribute_weights: Attributes,
    /// Relative chance of each skill being offered at a new level, and how keen a computer
    /// hero is to take it. Unlisted skills weigh [`DEFAULT_SKILL_WEIGHT`]; 0 means never
    /// offered while anything else is.
    #[serde(default)]
    pub skill_weights: Vec<(SkillKind, u32)>,
}

impl ClassDef {
    /// The class's weight for `kind`.
    pub fn skill_weight(&self, kind: SkillKind) -> u32 {
        self.skill_weights.iter().find(|(k, _)| *k == kind).map_or(DEFAULT_SKILL_WEIGHT, |(_, w)| *w)
    }

    /// The class's weight for `attribute`, never negative.
    pub fn attribute_weight(&self, attribute: Attribute) -> u32 {
        u32::try_from(attribute.of(&self.attribute_weights)).unwrap_or(0)
    }

    /// Plain growth for a class no data describes: even attributes for its kind, every
    /// skill alike.
    pub fn fallback(class: HeroClass) -> ClassDef {
        let attribute_weights = match class {
            HeroClass::Warden => Attributes { might: 35, ward: 35, arcana: 15, lore: 15 },
            HeroClass::Mystic => Attributes { might: 15, ward: 15, arcana: 35, lore: 35 },
        };
        ClassDef { class, title: format!("{class:?}"), description: String::new(), attribute_weights, skill_weights: Vec::new() }
    }
}

/// A set of treasures: wearing every piece adds `bonus` on top of the pieces' own. Its
/// pieces are the artifacts that name it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSetDef {
    pub id: ArtifactSetId,
    pub name: String,
    pub bonus: Bonus,
    pub description: String,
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
    /// Builds boats. Only a town near water may put one up.
    Shipyard,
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

/// One line of the weekly event table: how often the theme `kind` is drawn, relative to the
/// others. The game maps each kind name to its event; unknown kinds are skipped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekRollDef {
    pub kind: String,
    pub weight: u32,
}
