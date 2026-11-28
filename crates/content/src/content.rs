//! The loaded game content and its lookups.

use crate::defs::{BuildingDef, FactionDef};
use crate::error::ContentError;
use realm_core::{ArtifactDef, ArtifactId, BuildingId, FactionId, HeroDef, HeroDefId, SpellDef, SpellId, UnitId, UnitStats};
use serde::de::DeserializeOwned;

/// The RON text of every data file. Borrowed so that the embedded and test sources share one path.
#[derive(Clone, Copy, Debug)]
pub struct RonSources<'a> {
    pub factions: &'a str,
    pub units: &'a str,
    pub buildings: &'a str,
    pub spells: &'a str,
    pub heroes: &'a str,
    pub artifacts: &'a str,
}

/// All game content, parsed and checked. Build it with [`Content::load_embedded`].
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub factions: Vec<FactionDef>,
    pub units: Vec<UnitStats>,
    pub buildings: Vec<BuildingDef>,
    pub spells: Vec<SpellDef>,
    pub heroes: Vec<HeroDef>,
    pub artifacts: Vec<ArtifactDef>,
}

impl Content {
    /// Loads the data files compiled into the binary and checks them.
    pub fn load_embedded() -> Result<Content, ContentError> {
        Self::from_sources(&RonSources {
            factions: include_str!("../data/factions.ron"),
            units: include_str!("../data/units.ron"),
            buildings: include_str!("../data/buildings.ron"),
            spells: include_str!("../data/spells.ron"),
            heroes: include_str!("../data/heroes.ron"),
            artifacts: include_str!("../data/artifacts.ron"),
        })
    }

    /// Parses the given RON texts and checks the result. Never panics on bad input.
    pub fn from_sources(src: &RonSources<'_>) -> Result<Content, ContentError> {
        let content = Content {
            factions: parse("factions.ron", src.factions)?,
            units: parse("units.ron", src.units)?,
            buildings: parse("buildings.ron", src.buildings)?,
            spells: parse("spells.ron", src.spells)?,
            heroes: parse("heroes.ron", src.heroes)?,
            artifacts: parse("artifacts.ron", src.artifacts)?,
        };
        content.validate()?;
        Ok(content)
    }

    /// The faction with this id.
    pub fn faction(&self, id: &FactionId) -> Option<&FactionDef> {
        self.factions.iter().find(|f| &f.id == id)
    }

    /// The creature type with this id.
    pub fn unit(&self, id: &UnitId) -> Option<&UnitStats> {
        self.units.iter().find(|u| &u.id == id)
    }

    /// The building with this id.
    pub fn building(&self, id: &BuildingId) -> Option<&BuildingDef> {
        self.buildings.iter().find(|b| &b.id == id)
    }

    /// The spell with this id.
    pub fn spell(&self, id: &SpellId) -> Option<&SpellDef> {
        self.spells.iter().find(|s| &s.id == id)
    }

    /// The hero with this id.
    pub fn hero(&self, id: &HeroDefId) -> Option<&HeroDef> {
        self.heroes.iter().find(|h| &h.id == id)
    }

    /// The artifact with this id.
    pub fn artifact(&self, id: &ArtifactId) -> Option<&ArtifactDef> {
        self.artifacts.iter().find(|a| &a.id == id)
    }

    /// Every creature type belonging to `faction`, in file order (tier 1 first).
    pub fn units_of<'a>(&'a self, faction: &'a FactionId) -> impl Iterator<Item = &'a UnitStats> + 'a {
        self.units.iter().filter(move |u| &u.faction == faction)
    }
}

fn parse<T: DeserializeOwned>(file: &'static str, text: &str) -> Result<Vec<T>, ContentError> {
    ron::from_str(text).map_err(|e| ContentError::Parse { file, message: e.to_string() })
}
