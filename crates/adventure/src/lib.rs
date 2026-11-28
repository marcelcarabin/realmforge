//! realm-adventure: pure adventure-map rules for Realmforge.
//!
//! The map, the objects on it, map generation, pathfinding, hero movement, fog of war and
//! turn order. No rendering and no I/O; generation is driven entirely by its seed.
//! Towns are known only by [`realm_core::TownId`] and position; whoever owns the town rules
//! tells this crate who owns each one.

mod fog;
pub mod generate;
mod landmarks;
mod map;
mod movement;
mod object;
mod path;
mod sites;
mod turn;
mod world;

pub use fog::{hero_sight, Visibility, HERO_SIGHT, TOWN_SIGHT};
pub use generate::{generate, generate_with_relics, GenerateError, GeneratedMap, MapParams};
pub use landmarks::{
    signpost_text, windmill_yield, Lesson, FONT_LUCK, HERMIT_ATTRIBUTE_GAIN, SIGNPOST_LINES,
    WATERMILL_GOLD, WATERMILL_TIMBER, WINDMILL_AMOUNTS,
};
pub use map::{Map, Terrain, ROAD_COST};
pub use movement::{AdventureEvent, Foe};
pub use object::{daily_income, AttributeKind, MapObject, OBSERVATORY_SIGHT};
pub use path::{path, reachable_today, Path};
pub use turn::{daily_movement, BASE_MOVEMENT};
pub use world::World;
