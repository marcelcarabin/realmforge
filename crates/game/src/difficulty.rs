//! How hard a game is: the levers that favour the human seats or the computer ones.

use realm_core::{Attributes, Resources};
use serde::{Deserialize, Serialize};

/// Chosen on the New Game screen and kept in the save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    /// Rich start and income for humans, weaker computer rivals and neutral guards.
    Easy,
    /// The game as balanced.
    #[default]
    Normal,
    /// Computer rivals start richer, earn more and field tougher heroes; guards are larger.
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }

    /// Percent of the normal starting resources a seat gets.
    pub fn start_percent(self, human: bool) -> i64 {
        match (self, human) {
            (Difficulty::Easy, true) => 200,
            (Difficulty::Easy, false) => 60,
            (Difficulty::Normal, _) => 100,
            (Difficulty::Hard, true) => 70,
            (Difficulty::Hard, false) => 150,
        }
    }

    /// Percent of the normal daily income a seat earns from its towns.
    pub fn income_percent(self, human: bool) -> i64 {
        match (self, human) {
            (Difficulty::Easy, true) => 150,
            (Difficulty::Easy, false) => 75,
            (Difficulty::Normal, _) | (Difficulty::Hard, true) => 100,
            (Difficulty::Hard, false) => 130,
        }
    }

    /// Percent of the normal creatures a starting hero leads.
    pub fn army_percent(self, human: bool) -> u32 {
        match (self, human) {
            (Difficulty::Easy, true) => 150,
            (Difficulty::Easy, false) => 70,
            (Difficulty::Normal, _) | (Difficulty::Hard, true) => 100,
            (Difficulty::Hard, false) => 130,
        }
    }

    /// Points added to might and ward of every hero a seat starts or hires.
    pub fn hero_bonus(self, human: bool) -> i32 {
        match (self, human) {
            (Difficulty::Easy, true) | (Difficulty::Hard, false) => 2,
            _ => 0,
        }
    }

    /// Percent of the normal size of neutral guards and unowned town garrisons.
    pub fn guard_percent(self) -> u32 {
        match self {
            Difficulty::Easy => 55,
            Difficulty::Normal => 100,
            Difficulty::Hard => 130,
        }
    }

    pub(crate) fn boost(self, attributes: &mut Attributes, human: bool) {
        let bonus = self.hero_bonus(human);
        attributes.might += bonus;
        attributes.ward += bonus;
    }
}

/// `r` at `percent` percent, rounded down.
pub(crate) fn percent_of(r: Resources, percent: i64) -> Resources {
    let mut out = r.scaled(percent);
    for k in realm_core::ResourceKind::ALL {
        *out.get_mut(k) /= 100;
    }
    out
}

/// `count` at `percent` percent, never below one.
pub(crate) fn scale_count(count: u32, percent: u32) -> u32 {
    (u64::from(count) * u64::from(percent) / 100).max(1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_changes_nothing() {
        let d = Difficulty::Normal;
        for human in [true, false] {
            assert_eq!(d.start_percent(human), 100);
            assert_eq!(d.income_percent(human), 100);
            assert_eq!(d.army_percent(human), 100);
            assert_eq!(d.hero_bonus(human), 0);
        }
        assert_eq!(d.guard_percent(), 100);
    }

    #[test]
    fn easy_favours_humans() {
        let d = Difficulty::Easy;
        assert!(d.start_percent(true) > d.start_percent(false));
        assert!(d.income_percent(true) > d.income_percent(false));
        assert!(d.guard_percent() < 100);
    }

    #[test]
    fn helpers_round_and_floor() {
        assert_eq!(percent_of(Resources::gold(7500), 150).gold, 11250);
        assert_eq!(scale_count(1, 55), 1);
        assert_eq!(scale_count(20, 55), 11);
    }
}
