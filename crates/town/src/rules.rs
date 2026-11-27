//! The content lookups a town needs. Implemented by the content crate (or by tests).

use realm_core::{BuildingId, Resources, UnitId, UnitStats};

/// Read-only access to building and unit definitions.
pub trait TownRules {
    /// Gold and other resources needed to build `b`, or `None` if the building is unknown.
    fn building_cost(&self, b: &BuildingId) -> Option<Resources>;
    /// Buildings that must already stand in the town before `b` can be built.
    fn building_requires(&self, b: &BuildingId) -> Vec<BuildingId>;
    /// The unit a dwelling building recruits, if `b` is a dwelling.
    fn dwelling_unit(&self, b: &BuildingId) -> Option<UnitId>;
    /// Extra creatures per week that standing building `building` grants to `dwelling`.
    /// Zero when the two are unrelated.
    fn growth_bonus(&self, dwelling: &BuildingId, building: &BuildingId) -> i32;
    /// Resources this building produces each day.
    fn income(&self, b: &BuildingId) -> Resources;
    /// Stats of a unit type, or `None` if unknown.
    fn unit(&self, u: &UnitId) -> Option<UnitStats>;
}
