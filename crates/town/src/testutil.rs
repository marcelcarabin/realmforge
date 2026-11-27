//! A small content fixture shared by the crate's tests.

use crate::rules::TownRules;
use realm_core::{BuildingId, FactionId, Resources, UnitId, UnitStats};

pub const HALL: &str = "hall";
pub const DWELLING: &str = "dwelling";
pub const GRANARY: &str = "granary";
pub const MILL: &str = "mill";
pub const IMP: &str = "imp";
pub const AERIE: &str = "aerie";
pub const GRIFFIN: &str = "griffin";

pub fn b(id: &str) -> BuildingId {
    BuildingId::new(id)
}

pub fn u(id: &str) -> UnitId {
    UnitId::new(id)
}

pub struct MockRules;

impl MockRules {
    fn unit_stats(id: &str, weekly_growth: i32, cost_gold: i64) -> UnitStats {
        UnitStats {
            id: UnitId::new(id),
            name: id.to_string(),
            faction: FactionId::new("test"),
            tier: 1,
            attack: 2,
            defense: 2,
            damage_min: 1,
            damage_max: 3,
            hit_points: 5,
            speed: 4,
            shots: 0,
            weekly_growth,
            cost: Resources::gold(cost_gold),
            abilities: Vec::new(),
        }
    }
}

impl TownRules for MockRules {
    fn building_cost(&self, b: &BuildingId) -> Option<Resources> {
        match b.as_str() {
            HALL => Some(Resources::gold(500)),
            DWELLING => Some(Resources { gold: 300, timber: 5, ..Resources::default() }),
            GRANARY => Some(Resources::gold(200)),
            AERIE => Some(Resources::gold(300)),
            MILL => Some(Resources::gold(100)),
            _ => None,
        }
    }

    fn building_requires(&self, b: &BuildingId) -> Vec<BuildingId> {
        match b.as_str() {
            DWELLING | GRANARY | AERIE => vec![self::b(HALL)],
            _ => Vec::new(),
        }
    }

    fn dwelling_unit(&self, b: &BuildingId) -> Option<UnitId> {
        match b.as_str() {
            DWELLING => Some(u(IMP)),
            AERIE => Some(u(GRIFFIN)),
            _ => None,
        }
    }

    /// The granary upgrade adds 2 per week to the imp dwelling only.
    fn growth_bonus(&self, dwelling: &BuildingId, building: &BuildingId) -> i32 {
        match (dwelling.as_str(), building.as_str()) {
            (DWELLING, GRANARY) => 2,
            _ => 0,
        }
    }

    fn income(&self, b: &BuildingId) -> Resources {
        match b.as_str() {
            MILL => Resources { timber: 2, ..Resources::default() },
            GRANARY => Resources::gold(100),
            _ => Resources::default(),
        }
    }

    fn unit(&self, u: &UnitId) -> Option<UnitStats> {
        match u.as_str() {
            IMP => Some(Self::unit_stats(IMP, 4, 50)),
            GRIFFIN => Some(Self::unit_stats(GRIFFIN, 1, 80)),
            _ => None,
        }
    }
}
