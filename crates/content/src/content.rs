//! The loaded game content and its lookups.

use crate::defs::{ArtifactSetDef, BuildingDef, ClassDef, FactionDef, UpgradeDef, WeekRollDef};
use crate::error::ContentError;
use realm_core::{Artifact, ArtifactDef, ArtifactId, ArtifactSetId, BuildingId, FactionId, HeroClass, HeroDef, HeroDefId, SetPiece, SpellDef, SpellId, UnitId, UnitStats};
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
    /// Upgraded creatures; empty text means none.
    pub upgrades: &'a str,
    /// The weekly event table.
    pub weeks: &'a str,
    /// Artifact sets; empty text means none.
    pub sets: &'a str,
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
    /// Upgraded creatures. Not in `units`, which holds each faction's seven base creatures;
    /// [`Content::unit`] finds both.
    pub upgrades: Vec<UpgradeDef>,
    /// Weighted weekly event themes, drawn at the start of each week.
    pub weeks: Vec<WeekRollDef>,
    /// Artifact sets: wearing every piece grants a bonus of its own.
    pub sets: Vec<ArtifactSetDef>,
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
            upgrades: include_str!("../data/upgrades.ron"),
            weeks: include_str!("../data/weeks.ron"),
            sets: include_str!("../data/sets.ron"),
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
            upgrades: parse_optional("upgrades.ron", src.upgrades)?,
            weeks: parse("weeks.ron", src.weeks)?,
            sets: parse_optional("sets.ron", src.sets)?,
        };
        content.validate()?;
        Ok(content)
    }

    /// The faction with this id.
    pub fn faction(&self, id: &FactionId) -> Option<&FactionDef> {
        self.factions.iter().find(|f| &f.id == id)
    }

    /// How heroes of `class` from `faction` grow; a plain fallback when no data says.
    pub fn class_def(&self, faction: &FactionId, class: HeroClass) -> std::borrow::Cow<'_, ClassDef> {
        self.faction(faction)
            .and_then(|f| f.classes.iter().find(|c| c.class == class))
            .map_or_else(|| std::borrow::Cow::Owned(ClassDef::fallback(class)), std::borrow::Cow::Borrowed)
    }

    /// The class of the hero defined by `id`, as its faction describes it.
    pub fn hero_class(&self, id: &HeroDefId) -> Option<std::borrow::Cow<'_, ClassDef>> {
        self.hero(id).map(|h| self.class_def(&h.faction, h.class))
    }

    /// The creature type with this id, base or upgraded.
    pub fn unit(&self, id: &UnitId) -> Option<&UnitStats> {
        self.units
            .iter()
            .find(|u| &u.id == id)
            .or_else(|| self.upgrades.iter().map(|u| &u.unit).find(|u| &u.id == id))
    }

    /// The upgraded form of the base creature `base`, if it has one.
    pub fn upgrade_of(&self, base: &UnitId) -> Option<&UnitStats> {
        self.upgrades.iter().find(|u| &u.from == base).map(|u| &u.unit)
    }

    /// The base creature an upgraded creature improves on; `None` for base creatures.
    pub fn base_of(&self, upgraded: &UnitId) -> Option<&UnitId> {
        self.upgrades.iter().find(|u| &u.unit.id == upgraded).map(|u| &u.from)
    }

    /// The base creature of `unit`: itself unless it is an upgrade.
    pub fn base_unit<'a>(&'a self, unit: &'a UnitId) -> &'a UnitId {
        self.base_of(unit).unwrap_or(unit)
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

    /// The artifact set with this id.
    pub fn set(&self, id: &ArtifactSetId) -> Option<&ArtifactSetDef> {
        self.sets.iter().find(|s| &s.id == id)
    }

    /// The artifacts that make up the set `id`.
    pub fn pieces_of<'a>(&'a self, id: &'a ArtifactSetId) -> impl Iterator<Item = &'a ArtifactDef> + 'a {
        self.artifacts.iter().filter(move |a| a.set.as_ref() == Some(id))
    }

    /// The treasure `def` describes, as a hero carries it.
    pub fn make_artifact(&self, def: &ArtifactDef) -> Artifact {
        let set = def.set.as_ref().and_then(|id| self.set(id)).map(|s| SetPiece {
            id: s.id.clone(),
            name: s.name.clone(),
            pieces: u8::try_from(self.pieces_of(&s.id).count()).unwrap_or(u8::MAX),
            bonus: s.bonus,
        });
        Artifact { id: def.id.clone(), bonus: def.bonus, slot: def.slot, set }
    }

    /// The treasure with this id, as a hero carries it.
    pub fn item(&self, id: &ArtifactId) -> Option<Artifact> {
        self.artifact(id).map(|def| self.make_artifact(def))
    }

    /// Every creature type belonging to `faction`, in file order (tier 1 first).
    pub fn units_of<'a>(&'a self, faction: &'a FactionId) -> impl Iterator<Item = &'a UnitStats> + 'a {
        self.units.iter().filter(move |u| &u.faction == faction)
    }
}

/// Like [`parse`], for a file that may be left empty.
fn parse_optional<T: DeserializeOwned>(file: &'static str, text: &str) -> Result<Vec<T>, ContentError> {
    if text.trim().is_empty() { Ok(Vec::new()) } else { parse(file, text) }
}

fn parse<T: DeserializeOwned>(file: &'static str, text: &str) -> Result<Vec<T>, ContentError> {
    ron::from_str(text).map_err(|e| ContentError::Parse { file, message: e.to_string() })
}
