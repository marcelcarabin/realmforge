//! Constructing buildings.

use crate::economy::weekly_growth_for;
use crate::rules::TownRules;
use crate::town::Town;
use realm_core::{BuildingId, Resources};

/// Why a building cannot be constructed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The building is unknown to the rules.
    Unknown,
    AlreadyBuilt,
    /// Another building was already constructed today.
    AlreadyBuiltToday,
    /// A required building is missing; carries the first one missing.
    MissingRequirement(BuildingId),
    CannotAfford,
}

/// Checks every condition for building `b` without changing anything.
pub fn can_build(
    town: &Town,
    b: &BuildingId,
    stockpile: &Resources,
    rules: &impl TownRules,
) -> Result<(), BuildError> {
    let cost = rules.building_cost(b).ok_or(BuildError::Unknown)?;
    if town.has_building(b) {
        return Err(BuildError::AlreadyBuilt);
    }
    if town.built_today {
        return Err(BuildError::AlreadyBuiltToday);
    }
    if let Some(missing) = rules.building_requires(b).into_iter().find(|r| !town.has_building(r)) {
        return Err(BuildError::MissingRequirement(missing));
    }
    if !stockpile.covers(&cost) {
        return Err(BuildError::CannotAfford);
    }
    Ok(())
}

/// Builds `b` if allowed: deducts its cost, marks the town as built today, and for a dwelling
/// adds its unit to the recruit pool with one week of growth. Returns the new stockpile.
/// On error the town and stockpile are untouched (the caller keeps its values).
pub fn build(
    town: &mut Town,
    b: &BuildingId,
    stockpile: &Resources,
    rules: &impl TownRules,
) -> Result<Resources, BuildError> {
    can_build(town, b, stockpile, rules)?;
    let cost = rules.building_cost(b).ok_or(BuildError::Unknown)?;
    let dwelling = match rules.dwelling_unit(b) {
        Some(unit) => {
            let stats = rules.unit(&unit).ok_or(BuildError::Unknown)?;
            Some((unit, stats))
        }
        None => None,
    };

    town.built.push(b.clone());
    town.built_today = true;
    if let Some((unit, stats)) = dwelling {
        let initial = weekly_growth_for(town, b, &stats, rules);
        town.add_to_pool(&unit, initial);
    }
    Ok(*stockpile - cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use realm_core::{FactionId, Tile, TownId};

    fn town() -> Town {
        Town::new(TownId(1), "Test", FactionId::new("test"), Tile::new(0, 0), None)
    }

    fn rich() -> Resources {
        Resources { gold: 10_000, timber: 100, ..Resources::default() }
    }

    #[test]
    fn unknown_building() {
        assert_eq!(can_build(&town(), &b("nope"), &rich(), &MockRules), Err(BuildError::Unknown));
    }

    #[test]
    fn already_built() {
        let mut t = town();
        t.built.push(b(HALL));
        t.built_today = true;
        assert_eq!(can_build(&t, &b(HALL), &rich(), &MockRules), Err(BuildError::AlreadyBuilt));
    }

    #[test]
    fn already_built_today() {
        let mut t = town();
        t.built_today = true;
        assert_eq!(can_build(&t, &b(HALL), &rich(), &MockRules), Err(BuildError::AlreadyBuiltToday));
    }

    #[test]
    fn missing_requirement_reports_first_missing() {
        assert_eq!(
            can_build(&town(), &b(DWELLING), &rich(), &MockRules),
            Err(BuildError::MissingRequirement(b(HALL)))
        );
    }

    #[test]
    fn cannot_afford() {
        let poor = Resources::gold(100);
        assert_eq!(can_build(&town(), &b(HALL), &poor, &MockRules), Err(BuildError::CannotAfford));
        // Timber is part of the dwelling cost, so gold alone is not enough.
        let mut t = town();
        t.built.push(b(HALL));
        assert_eq!(
            can_build(&t, &b(DWELLING), &Resources::gold(1000), &MockRules),
            Err(BuildError::CannotAfford)
        );
    }

    #[test]
    fn build_deducts_cost_and_marks_today() {
        let mut t = town();
        let left = build(&mut t, &b(HALL), &rich(), &MockRules).unwrap();
        assert_eq!(left.gold, 9_500);
        assert!(t.has_building(&b(HALL)));
        assert!(t.built_today);
        assert!(t.available.is_empty());
    }

    #[test]
    fn build_dwelling_seeds_pool_with_weekly_growth() {
        let mut t = town();
        t.built.push(b(HALL));
        t.built_today = false;
        let left = build(&mut t, &b(DWELLING), &rich(), &MockRules).unwrap();
        assert_eq!(left.timber, 95);
        assert_eq!(t.pool_count(&u(IMP)), 4);
    }

    #[test]
    fn build_error_leaves_town_untouched() {
        let mut t = town();
        let before = t.clone();
        assert!(build(&mut t, &b(DWELLING), &rich(), &MockRules).is_err());
        assert_eq!(t, before);
    }
}
