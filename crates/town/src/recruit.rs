//! Recruiting creatures from a town's pool into an army.

use crate::rules::TownRules;
use crate::town::Town;
use realm_core::{Army, Resources, UnitId};

/// Why recruitment failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecruitError {
    /// The unit is not in the pool at all, or is unknown to the rules.
    NotAvailable,
    /// The pool holds fewer than the requested count.
    NotEnoughInPool,
    CannotAfford,
    /// The target army has no free slot and no existing stack of this unit.
    ArmyFull,
}

/// Recruits `count` creatures of `unit` from the town's pool into `target`, paying from
/// `resources`. All checks run before anything changes, so on error nothing is modified.
pub fn recruit(
    town: &mut Town,
    unit: &UnitId,
    count: u32,
    resources: &mut Resources,
    target: &mut Army,
    rules: &impl TownRules,
) -> Result<(), RecruitError> {
    let stats = rules.unit(unit).ok_or(RecruitError::NotAvailable)?;
    let in_pool = town
        .available
        .iter()
        .find(|(u, _)| u == unit)
        .map(|(_, n)| *n)
        .ok_or(RecruitError::NotAvailable)?;
    if count > in_pool {
        return Err(RecruitError::NotEnoughInPool);
    }
    let cost = stats.cost.scaled(i64::from(count));
    if !resources.covers(&cost) {
        return Err(RecruitError::CannotAfford);
    }
    let has_room = target.stacks().any(|s| &s.unit == unit) || target.slots.iter().any(Option::is_none);
    if !has_room {
        return Err(RecruitError::ArmyFull);
    }

    let added = target.add(unit, count);
    debug_assert!(added, "room was checked above");
    *resources -= cost;
    if let Some(entry) = town.available.iter_mut().find(|(u, _)| u == unit) {
        entry.1 -= count;
    }
    town.available.retain(|(_, n)| *n > 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use realm_core::{FactionId, Stack, Tile, TownId};

    fn town_with_pool(count: u32) -> Town {
        let mut t = Town::new(TownId(1), "Test", FactionId::new("test"), Tile::new(0, 0), None);
        t.add_to_pool(&u(IMP), count);
        t
    }

    #[test]
    fn recruits_and_pays() {
        let mut t = town_with_pool(10);
        let mut gold = Resources::gold(1000);
        let mut army = Army::default();
        recruit(&mut t, &u(IMP), 3, &mut gold, &mut army, &MockRules).unwrap();
        assert_eq!(gold.gold, 850);
        assert_eq!(t.pool_count(&u(IMP)), 7);
        assert_eq!(army.stacks().next(), Some(&Stack { unit: u(IMP), count: 3 }));
    }

    #[test]
    fn exhausted_pool_entry_is_removed() {
        let mut t = town_with_pool(2);
        let mut gold = Resources::gold(1000);
        let mut army = Army::default();
        recruit(&mut t, &u(IMP), 2, &mut gold, &mut army, &MockRules).unwrap();
        assert!(t.available.is_empty());
    }

    #[test]
    fn not_available_when_not_in_pool_or_unknown() {
        let mut t = town_with_pool(5);
        let mut gold = Resources::gold(1000);
        let mut army = Army::default();
        assert_eq!(
            recruit(&mut t, &u("griffin"), 1, &mut gold, &mut army, &MockRules),
            Err(RecruitError::NotAvailable)
        );
        assert_eq!(
            recruit(&mut t, &u("ghost"), 1, &mut gold, &mut army, &MockRules),
            Err(RecruitError::NotAvailable)
        );
    }

    #[test]
    fn not_enough_in_pool() {
        let mut t = town_with_pool(2);
        let mut gold = Resources::gold(1000);
        let mut army = Army::default();
        assert_eq!(
            recruit(&mut t, &u(IMP), 3, &mut gold, &mut army, &MockRules),
            Err(RecruitError::NotEnoughInPool)
        );
    }

    #[test]
    fn cannot_afford() {
        let mut t = town_with_pool(10);
        let mut gold = Resources::gold(120);
        let mut army = Army::default();
        assert_eq!(
            recruit(&mut t, &u(IMP), 3, &mut gold, &mut army, &MockRules),
            Err(RecruitError::CannotAfford)
        );
    }

    #[test]
    fn army_full() {
        let mut t = town_with_pool(10);
        let mut gold = Resources::gold(10_000);
        let mut army = Army::default();
        for i in 0..realm_core::ARMY_SLOTS {
            assert!(army.add(&UnitId::new(format!("filler{i}")), 1));
        }
        assert_eq!(
            recruit(&mut t, &u(IMP), 1, &mut gold, &mut army, &MockRules),
            Err(RecruitError::ArmyFull)
        );
        // An existing stack of the same unit still accepts recruits when the army is full.
        let mut full_with_imp = Army::default();
        assert!(full_with_imp.add(&u(IMP), 1));
        for i in 1..realm_core::ARMY_SLOTS {
            assert!(full_with_imp.add(&UnitId::new(format!("filler{i}")), 1));
        }
        recruit(&mut t, &u(IMP), 1, &mut gold, &mut full_with_imp, &MockRules).unwrap();
        assert_eq!(full_with_imp.stacks().next().unwrap().count, 2);
    }

    #[test]
    fn failed_recruit_changes_nothing() {
        let mut t = town_with_pool(10);
        let before = t.clone();
        let mut gold = Resources::gold(10);
        let mut army = Army::default();
        let _ = recruit(&mut t, &u(IMP), 1, &mut gold, &mut army, &MockRules);
        assert_eq!(t, before);
        assert_eq!(gold.gold, 10);
        assert!(army.is_empty());
    }
}
