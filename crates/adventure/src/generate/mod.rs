//! Seeded random map generation.

mod place;
mod sea;
mod terrain;

use crate::map::Map;
use crate::object::MapObject;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use realm_core::{ArtifactId, Tile, UnitId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MIN_SIZE: u32 = 36;
const MAX_SIZE: u32 = 144;
const MAX_PLAYERS: u8 = 8;
const ATTEMPTS: u32 = 200;

/// What to generate. The standard sizes are 36, 72 and 108 square; any side from 36 to 144
/// is accepted, with 1 to 8 players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapParams {
    pub width: u32,
    pub height: u32,
    pub players: u8,
    pub seed: u64,
}

/// How much of the map is water.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Water {
    /// Dry land only: no lakes, seas or islands, and so no boats.
    None,
    /// A home sea by each town where there is room, and a few open seas.
    #[default]
    Normal,
    /// Wide waters: more and larger open seas, with islands to sail for.
    Islands,
}

impl Water {
    pub const ALL: [Water; 3] = [Water::None, Water::Normal, Water::Islands];

    pub fn name(self) -> &'static str {
        match self {
            Water::None => "None",
            Water::Normal => "Normal",
            Water::Islands => "Islands",
        }
    }
}

/// A freshly generated map. `start_tiles[i]` (where player `i`'s first hero appears) is next
/// to `town_tiles[i]`, which holds the town `TownId(i)`.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedMap {
    pub map: Map,
    pub objects: HashMap<Tile, MapObject>,
    pub start_tiles: Vec<Tile>,
    pub town_tiles: Vec<Tile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerateError {
    BadSize,
    BadPlayerCount,
    /// Guards need at least one unit to choose from.
    EmptyUnitPool,
    /// No attempt satisfied every requirement.
    Exhausted,
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BadSize => "map sides must be between 36 and 144",
            Self::BadPlayerCount => "player count must be between 1 and 8",
            Self::EmptyUnitPool => "no units available for guards",
            Self::Exhausted => "could not generate a playable map",
        })
    }
}

impl std::error::Error for GenerateError {}

/// Generates a map. The same parameters and pool always give the same result. `unit_pool`
/// should run from weakest to strongest: distant guards draw from its stronger end.
pub fn generate(params: MapParams, unit_pool: &[UnitId]) -> Result<GeneratedMap, GenerateError> {
    generate_with_relics(params, unit_pool, &[])
}

/// Like [`generate_with_relics`], and digs an underground beneath the surface, joined to
/// it by two to four Deepways. The map then has two layers (see [`Map`]).
pub fn generate_with_underground(
    params: MapParams,
    unit_pool: &[UnitId],
    relic_pool: &[(ArtifactId, u8)],
) -> Result<GeneratedMap, GenerateError> {
    build(params, unit_pool, relic_pool, true, Water::Normal)
}

/// The fullest form: as much `water` as asked, and an underground or not.
pub fn generate_custom(
    params: MapParams,
    water: Water,
    underground: bool,
    unit_pool: &[UnitId],
    relic_pool: &[(ArtifactId, u8)],
) -> Result<GeneratedMap, GenerateError> {
    build(params, unit_pool, relic_pool, underground, water)
}

/// Like [`generate`], and also lays relics drawn from `relic_pool` (each artifact with its
/// rarity, 1 to 3) in the open: rarer ones further out and behind stronger guards. With an
/// empty pool no relics are laid.
pub fn generate_with_relics(
    params: MapParams,
    unit_pool: &[UnitId],
    relic_pool: &[(ArtifactId, u8)],
) -> Result<GeneratedMap, GenerateError> {
    build(params, unit_pool, relic_pool, false, Water::Normal)
}

fn build(
    params: MapParams,
    unit_pool: &[UnitId],
    relic_pool: &[(ArtifactId, u8)],
    underground: bool,
    water: Water,
) -> Result<GeneratedMap, GenerateError> {
    let sides = MIN_SIZE..=MAX_SIZE;
    if !sides.contains(&params.width) || !sides.contains(&params.height) {
        return Err(GenerateError::BadSize);
    }
    if !(1..=MAX_PLAYERS).contains(&params.players) {
        return Err(GenerateError::BadPlayerCount);
    }
    if unit_pool.is_empty() {
        return Err(GenerateError::EmptyUnitPool);
    }
    let mut rng = ChaCha8Rng::seed_from_u64(params.seed);
    (0..ATTEMPTS)
        .find_map(|_| place::attempt(params, unit_pool, relic_pool, underground, water, &mut rng))
        .ok_or(GenerateError::Exhausted)
}
