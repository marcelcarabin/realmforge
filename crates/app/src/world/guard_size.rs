//! How large a band of neutral creatures looks to someone who has not counted it. Only a
//! hero practised in Scouting reads the exact number off the map.

use realm_core::{Hero, PlayerId, SkillKind};

/// A guard's size in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardSize {
    Handful,
    Band,
    Troop,
    Company,
    Host,
    Multitude,
    Myriad,
}

/// The Scouting rank at which a hero counts guards exactly.
pub const EXACT_SCOUTING: u8 = 2;

impl GuardSize {
    pub fn of(count: u32) -> Self {
        match count {
            0..=4 => Self::Handful,
            5..=9 => Self::Band,
            10..=19 => Self::Troop,
            20..=49 => Self::Company,
            50..=99 => Self::Host,
            100..=249 => Self::Multitude,
            _ => Self::Myriad,
        }
    }

    /// The single word on the map's plaque.
    pub fn word(self) -> &'static str {
        match self {
            Self::Handful => "Handful",
            Self::Band => "Band",
            Self::Troop => "Troop",
            Self::Company => "Company",
            Self::Host => "Host",
            Self::Multitude => "Multitude",
            Self::Myriad => "Myriad",
        }
    }

    /// The words before a creature's name: "A troop of".
    pub fn phrase(self) -> String {
        format!("A {} of", self.word().to_lowercase())
    }

    /// How many that may be, e.g. "10 to 19".
    pub fn range(self) -> &'static str {
        match self {
            Self::Handful => "1 to 4",
            Self::Band => "5 to 9",
            Self::Troop => "10 to 19",
            Self::Company => "20 to 49",
            Self::Host => "50 to 99",
            Self::Multitude => "100 to 249",
            Self::Myriad => "250 or more",
        }
    }
}

/// Whether `hero` scouts well enough to count guards exactly.
pub fn counts_exactly(hero: &Hero) -> bool {
    hero.skill_rank(SkillKind::Scouting) >= EXACT_SCOUTING
}

/// Whether any of `viewer`'s heroes counts guards exactly: then the whole map shows numbers.
pub fn viewer_counts<'a>(heroes: impl IntoIterator<Item = &'a Hero>, viewer: PlayerId) -> bool {
    heroes.into_iter().any(|h| h.owner == viewer && counts_exactly(h))
}

/// What the plaque under a guard says.
pub fn plaque(count: u32, exact: bool) -> String {
    if exact {
        count.to_string()
    } else {
        GuardSize::of(count).word().to_string()
    }
}

/// A guard named in a sentence: "6 Cinderlings" counted, "A band of Cinderlings" not.
pub fn named(count: u32, name: &str, exact: bool) -> String {
    if exact {
        format!("{count} {name}")
    } else {
        format!("{} {name}", GuardSize::of(count).phrase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::{Army, Attributes, HeroDefId, HeroId, Tile};

    fn hero(owner: u8, scouting: u8) -> Hero {
        let mut h = Hero {
            id: HeroId(u32::from(owner)),
            def: HeroDefId::new("h"),
            owner: PlayerId(owner),
            position: Tile::new(0, 0),
            attributes: Attributes::default(),
            level: 1,
            experience: 0,
            focus: 0,
            movement: 0,
            army: Army::default(),
            spells: vec![],
            gear: Default::default(),
            loose_artifacts: vec![],
            skills: vec![],
            skill_offers: vec![],
            level_gains: Vec::new(),
            chest: None,
            cast_today: Default::default(),
            machines: Vec::new(),
            perk: None,
        };
        for _ in 0..scouting {
            h.learn(SkillKind::Scouting);
        }
        h
    }

    #[test]
    fn every_count_falls_in_one_size_and_sizes_grow() {
        let edges = [(1, GuardSize::Handful), (4, GuardSize::Handful), (5, GuardSize::Band), (9, GuardSize::Band),
            (10, GuardSize::Troop), (19, GuardSize::Troop), (20, GuardSize::Company), (49, GuardSize::Company),
            (50, GuardSize::Host), (99, GuardSize::Host), (100, GuardSize::Multitude), (249, GuardSize::Multitude),
            (250, GuardSize::Myriad), (100_000, GuardSize::Myriad)];
        for (count, size) in edges {
            assert_eq!(GuardSize::of(count), size, "{count}");
        }
        let sizes: Vec<_> = (1..400).map(GuardSize::of).collect();
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn words_hide_the_number_unless_counted() {
        assert_eq!(plaque(14, false), "Troop");
        assert_eq!(plaque(14, true), "14");
        assert_eq!(named(7, "Cinderlings", false), "A band of Cinderlings");
        assert_eq!(named(7, "Cinderlings", true), "7 Cinderlings");
        assert_eq!(GuardSize::of(60).range(), "50 to 99");
    }

    #[test]
    fn only_a_practised_scout_counts_exactly() {
        assert!(!counts_exactly(&hero(0, 0)));
        assert!(!counts_exactly(&hero(0, EXACT_SCOUTING - 1)));
        assert!(counts_exactly(&hero(0, EXACT_SCOUTING)));
        assert!(counts_exactly(&hero(0, 3)));
        let heroes = [hero(0, 1), hero(1, 3)];
        assert!(!viewer_counts(&heroes, PlayerId(0)), "a rival's scout does not count for us");
        assert!(viewer_counts(&heroes, PlayerId(1)));
    }
}
