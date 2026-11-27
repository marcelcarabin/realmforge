//! Daily income and weekly growth of recruit pools.

use crate::rules::TownRules;
use crate::town::Town;
use realm_core::{BuildingId, Resources, UnitStats};

/// Gold every town yields each day regardless of buildings.
pub const BASE_DAILY_GOLD: i64 = 500;

/// Base gold plus the income of every built building.
pub fn daily_income(town: &Town, rules: &impl TownRules) -> Resources {
    town.built
        .iter()
        .fold(Resources::gold(BASE_DAILY_GOLD), |acc, b| acc + rules.income(b))
}

/// Clears the once-per-day build limit. Call at the start of each day.
pub fn start_of_day(town: &mut Town) {
    town.built_today = false;
}

/// Creatures the dwelling `dwelling` (recruiting `unit`) adds per week: the unit's weekly growth
/// plus the growth bonuses that built buildings grant to this dwelling. Never negative.
pub(crate) fn weekly_growth_for(
    town: &Town,
    dwelling: &BuildingId,
    unit: &UnitStats,
    rules: &impl TownRules,
) -> u32 {
    let bonus: i32 = town.built.iter().map(|b| rules.growth_bonus(dwelling, b)).sum();
    (unit.weekly_growth + bonus).max(0) as u32
}

/// Adds one week of growth to the recruit pool of every built dwelling. Dwellings whose unit
/// is unknown to `rules` are skipped.
pub fn start_of_week(town: &mut Town, rules: &impl TownRules) {
    let grants: Vec<_> = town
        .built
        .iter()
        .filter_map(|b| Some((b, rules.dwelling_unit(b)?)))
        .filter_map(|(dwelling, u)| {
            let stats = rules.unit(&u)?;
            Some((u, weekly_growth_for(town, dwelling, &stats, rules)))
        })
        .collect();
    for (unit, count) in grants {
        town.add_to_pool(&unit, count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build;
    use crate::testutil::*;
    use realm_core::{BuildingId, FactionId, Tile, TownId, UnitId, UnitStats};

    fn town() -> Town {
        Town::new(TownId(1), "Test", FactionId::new("test"), Tile::new(0, 0), None)
    }

    fn rich() -> Resources {
        Resources { gold: 100_000, timber: 100, ..Resources::default() }
    }

    #[test]
    fn income_is_base_for_empty_town() {
        assert_eq!(daily_income(&town(), &MockRules), Resources::gold(BASE_DAILY_GOLD));
    }

    #[test]
    fn income_adds_building_income() {
        let mut t = town();
        t.built = vec![b(HALL), b(MILL), b(GRANARY)];
        let inc = daily_income(&t, &MockRules);
        assert_eq!(inc.gold, BASE_DAILY_GOLD + 100);
        assert_eq!(inc.timber, 2);
    }

    #[test]
    fn start_of_day_clears_build_flag() {
        let mut t = town();
        t.built_today = true;
        start_of_day(&mut t);
        assert!(!t.built_today);
    }

    #[test]
    fn weekly_growth_adds_unit_growth_per_dwelling() {
        let mut t = town();
        t.built.push(b(HALL));
        build(&mut t, &b(DWELLING), &rich(), &MockRules).unwrap();
        // Seeded with 4 at build time; one week adds 4 more.
        start_of_week(&mut t, &MockRules);
        assert_eq!(t.pool_count(&u(IMP)), 8);
    }

    #[test]
    fn weekly_growth_includes_upgrade_bonus_for_its_dwelling() {
        let mut t = town();
        t.built = vec![b(HALL), b(DWELLING), b(GRANARY)];
        start_of_week(&mut t, &MockRules);
        // Unit growth 4 + granary bonus 2.
        assert_eq!(t.pool_count(&u(IMP)), 6);
    }

    #[test]
    fn upgrade_boosts_only_its_dwelling() {
        let mut t = town();
        t.built = vec![b(HALL), b(DWELLING), b(AERIE), b(GRANARY)];
        start_of_week(&mut t, &MockRules);
        // The granary upgrade adds 2 to the imp dwelling only: imp 4 + 2, griffin 1 unchanged.
        assert_eq!(t.pool_count(&u(IMP)), 6);
        assert_eq!(t.pool_count(&u(GRIFFIN)), 1);
    }

    #[test]
    fn upgrade_without_its_dwelling_gives_no_bonus() {
        let mut t = town();
        t.built = vec![b(HALL), b(AERIE), b(GRANARY)];
        start_of_week(&mut t, &MockRules);
        assert_eq!(t.pool_count(&u(IMP)), 0);
        assert_eq!(t.pool_count(&u(GRIFFIN)), 1);
    }

    #[test]
    fn no_growth_without_dwelling() {
        let mut t = town();
        t.built = vec![b(HALL), b(GRANARY)];
        start_of_week(&mut t, &MockRules);
        assert!(t.available.is_empty());
    }

    #[test]
    fn growth_is_clamped_non_negative() {
        struct Negative;
        impl TownRules for Negative {
            fn building_cost(&self, b: &BuildingId) -> Option<Resources> { MockRules.building_cost(b) }
            fn building_requires(&self, b: &BuildingId) -> Vec<BuildingId> { MockRules.building_requires(b) }
            fn dwelling_unit(&self, b: &BuildingId) -> Option<UnitId> { MockRules.dwelling_unit(b) }
            fn growth_bonus(&self, _: &BuildingId, _: &BuildingId) -> i32 { -10 }
            fn income(&self, b: &BuildingId) -> Resources { MockRules.income(b) }
            fn unit(&self, u: &UnitId) -> Option<UnitStats> { MockRules.unit(u) }
        }
        let mut t = town();
        t.built = vec![b(DWELLING)];
        start_of_week(&mut t, &Negative);
        assert!(t.available.is_empty());
    }
}
