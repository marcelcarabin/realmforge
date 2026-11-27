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

/// Whether an army of strength `own` should attack one of strength `foe`: it must have
/// creatures and be at least one and a half times as strong.
pub(crate) fn outmatches(own: u64, foe: u64) -> bool {
    own > 0 && own.saturating_mul(2) >= foe.saturating_mul(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_only_with_a_half_again_advantage() {
        assert!(outmatches(150, 100));
        assert!(!outmatches(149, 100));
        assert!(!outmatches(0, 0), "an empty army starts no fights");
    }
}
