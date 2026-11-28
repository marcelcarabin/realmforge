//! Rough fighting strength, used to decide which fights to pick.

use realm_content::Content;
use realm_core::{Army, UnitId};

/// `count * hit points * (attack + defense)`.
pub(crate) fn stack_strength(content: &Content, unit: &UnitId, count: u32) -> u64 {
    content.unit(unit).map_or(0, |u| {
        let each = u64::try_from(u.hit_points * (u.attack + u.defense)).unwrap_or(0);
        each * u64::from(count)
    })
}

pub(crate) fn army_strength(content: &Content, army: &Army) -> u64 {
    army.stacks()
        .map(|s| stack_strength(content, &s.unit, s.count))
        .sum()
}

/// How much tougher, in percent, each point of fort defense makes the defenders count.
const PERCENT_PER_FORT_DEFENSE: u64 = 10;

/// Fort defense each level of stone fortifications counts as: walls, towers and a moat.
const DEFENSE_PER_FORTIFICATION: i32 = 3;

/// What a town's works count for in [`behind_fort`]: its fort's defense bonus, and its siege
/// fortifications.
pub(crate) fn town_defense(session: &realm_game::GameSession, town: realm_core::TownId) -> i32 {
    session.fort_bonus(town) + DEFENSE_PER_FORTIFICATION * i32::from(session.fortification_level(town))
}

/// The strength of defenders fighting behind a fort of `bonus` defense, walls included.
pub(crate) fn behind_fort(strength: u64, bonus: i32) -> u64 {
    let extra = u64::try_from(bonus).unwrap_or(0) * PERCENT_PER_FORT_DEFENSE;
    strength.saturating_mul(100 + extra) / 100
}

/// The advantage, in percent of the foe's strength, wanted before attacking on `day`. The
/// computer grows bolder as a game drags on, so that evenly matched games still end.
pub(crate) fn wanted_percent(day: u32) -> u64 {
    match day {
        0..=56 => 150,
        57..=84 => 125,
        _ => 100,
    }
}

/// Whether an army of strength `own` should attack one of strength `foe`: it must have
/// creatures and be at least `percent` as strong.
pub(crate) fn outmatches(own: u64, foe: u64, percent: u64) -> bool {
    own > 0 && own.saturating_mul(100) >= foe.saturating_mul(percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_only_with_the_wanted_advantage() {
        assert!(outmatches(150, 100, 150));
        assert!(!outmatches(149, 100, 150));
        assert!(!outmatches(0, 0, 100), "an empty army starts no fights");
    }

    #[test]
    fn grows_bolder_as_the_game_drags_on() {
        assert_eq!(wanted_percent(1), 150);
        assert!(wanted_percent(70) < 150);
        assert_eq!(wanted_percent(200), 100);
    }
}
