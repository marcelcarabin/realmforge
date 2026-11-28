//! realm-content: the factions, units, buildings, spells and heroes of Realmforge.
//!
//! The data lives as RON files in `data/`, compiled into the binary with `include_str!`, so the
//! app needs no files at runtime. [`Content::load_embedded`] parses and checks everything once.
//! Ids are plain strings (see `realm_core`); every reference is checked at load time.

mod content;
mod defs;
mod error;
mod scenarios;
mod validate;

pub use content::{Content, RonSources};
pub use defs::{ArtifactSetDef, BuildingDef, BuildingEffect, ClassDef, FactionDef, UpgradeDef, WeekRollDef, DEFAULT_SKILL_WEIGHT};
pub use error::ContentError;
pub use scenarios::{load_scenarios, parse_scenario, Defeat, ScenarioDef, ScenarioPlayer, ScenarioTown, Site, Victory, SCENARIO_SIDES, TERRAIN_KEY};
pub use validate::{MAX_SPELL_LEVEL, MAX_TIER};
