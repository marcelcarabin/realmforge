//! Hero skills: what each one is called, what each rank does, and the numbers the rule
//! crates read so that the rules and the descriptions never drift apart.
//!
//! Every skill has three ranks: Initiate, Adept and Master. Ranks add up: a Master has
//! everything an Adept has, and more. The tables below are indexed by rank, `[0]` being a
//! hero without the skill.

use crate::{Attributes, Bonus};
use serde::{Deserialize, Serialize};

/// Hero skills, learned and improved by choosing at each new level.
///
/// New kinds go at the end so saves and content stay readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillKind {
    /// +1 might per rank.
    Swordcraft,
    /// +1 ward per rank.
    Bulwark,
    /// +1 arcana per rank.
    Sorcery,
    /// +150 movement per rank.
    Pathfinding,
    /// +2 sight per rank.
    Scouting,
    /// +250 gold a day per rank.
    Estates,
    /// +2 focus regained a day per rank.
    Mysticism,
    /// +15% experience per rank.
    Learning,
    /// The catapult aims truer and hits harder; creatures batter walls harder.
    Siegecraft,
    /// Shots do more damage.
    Volley,
    /// Morale for the hero's creatures.
    Rallying,
    /// Luck for the hero's creatures.
    Providence,
    /// Neutral guards are readier to join.
    Parley,
    /// A chance to learn the spells the enemy casts in battle.
    Insight,
    /// A chance that each enemy spell fails on each of the hero's stacks.
    Warding,
    /// After a won battle, some of the fallen creatures are patched up and rejoin.
    FieldSurgery,
}

/// The name of a skill rank: 1 Initiate, 2 Adept, 3 Master.
pub fn rank_name(rank: u8) -> &'static str {
    match rank {
        0 => "Unlearned",
        1 => "Initiate",
        2 => "Adept",
        _ => "Master",
    }
}

/// Index into a rank table, capped at Master.
fn at(rank: u8) -> usize {
    usize::from(rank.min(MAX_SKILL_RANK))
}

/// Siegecraft: percent chance that the catapult misses, by rank.
pub const SIEGE_MISS_PERCENT: [u32; 4] = [20, 10, 5, 0];
/// Siegecraft: percent chance that a catapult hit does double damage, by rank.
pub const SIEGE_HEAVY_PERCENT: [u32; 4] = [20, 30, 40, 50];
/// Siegecraft: stones the catapult hurls each round, by rank.
pub const SIEGE_STONES: [u32; 4] = [1, 1, 1, 2];
/// Siegecraft: extra damage each blow of the hero's creatures does to a wall, by rank.
pub const SIEGE_BATTER_BONUS: [u32; 4] = [0, 0, 1, 1];
/// Volley: percent more damage from the hero's shooters, by rank.
pub const VOLLEY_PERCENT: [i64; 4] = [0, 10, 20, 35];
/// Volley: from this rank, long range no longer halves a shot.
pub const VOLLEY_FULL_RANGE_RANK: u8 = 3;
/// Rallying: morale for the hero's creatures, by rank.
pub const RALLY_MORALE: [i32; 4] = [0, 1, 2, 3];
/// Providence: luck for the hero's creatures, by rank.
pub const PROVIDENCE_LUCK: [i32; 4] = [0, 1, 2, 3];
/// Parley: percent added to a daunted guard's chance of offering to join, by rank.
pub const PARLEY_JOIN_PERCENT: [u64; 4] = [0, 15, 30, 45];
/// Parley: the largest guard that may offer to join, by rank.
pub const PARLEY_MOST_TO_JOIN: [u32; 4] = [19, 19, 49, u32::MAX];
/// Insight: percent chance to learn each enemy spell seen in battle, by rank.
pub const INSIGHT_PERCENT: [u64; 4] = [0, 40, 60, 80];
/// Insight: the highest spell level that can be learned that way, by rank.
pub const INSIGHT_MAX_LEVEL: [u8; 4] = [0, 2, 3, 4];
/// Warding: percent chance that an enemy spell fails on one of the hero's stacks, by rank.
pub const WARDING_PERCENT: [u32; 4] = [0, 15, 25, 40];
/// Field Surgery: percent of the creatures lost in a won battle that rejoin, by rank.
pub const SURGERY_PERCENT: [u64; 4] = [0, 10, 20, 30];

impl SkillKind {
    pub const ALL: [SkillKind; 16] = [
        Self::Swordcraft,
        Self::Bulwark,
        Self::Sorcery,
        Self::Pathfinding,
        Self::Scouting,
        Self::Estates,
        Self::Mysticism,
        Self::Learning,
        Self::Siegecraft,
        Self::Volley,
        Self::Rallying,
        Self::Providence,
        Self::Parley,
        Self::Insight,
        Self::Warding,
        Self::FieldSurgery,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Swordcraft => "Swordcraft",
            Self::Bulwark => "Bulwark",
            Self::Sorcery => "Spellweaving",
            Self::Pathfinding => "Trailcraft",
            Self::Scouting => "Lookout",
            Self::Estates => "Stewardship",
            Self::Mysticism => "Stillmind",
            Self::Learning => "Quick Study",
            Self::Siegecraft => "Siegecraft",
            Self::Volley => "Volley Drill",
            Self::Rallying => "Rallying",
            Self::Providence => "Providence",
            Self::Parley => "Parley",
            Self::Insight => "Insight",
            Self::Warding => "Warding",
            Self::FieldSurgery => "Field Surgery",
        }
    }

    /// One line on what the skill is about, for the UI.
    pub fn effect(self) -> &'static str {
        match self {
            Self::Swordcraft => "Might for the hero's creatures",
            Self::Bulwark => "Ward for the hero's creatures",
            Self::Sorcery => "Arcana: stronger spells",
            Self::Pathfinding => "More movement each day",
            Self::Scouting => "Wider sight on the map, and luck",
            Self::Estates => "Gold every day",
            Self::Mysticism => "Focus regained every day",
            Self::Learning => "More experience",
            Self::Siegecraft => "A truer catapult; walls fall faster",
            Self::Volley => "Shooters do more damage",
            Self::Rallying => "Morale for the hero's creatures",
            Self::Providence => "Luck for the hero's creatures",
            Self::Parley => "Neutral guards join more readily",
            Self::Insight => "Learn spells the enemy casts",
            Self::Warding => "Enemy spells may fail on your creatures",
            Self::FieldSurgery => "Some fallen rejoin after a victory",
        }
    }

    /// Everything the skill does at `rank`, for the UI. Ranks add up.
    pub fn rank_effect(self, rank: u8) -> String {
        let r = at(rank);
        if r == 0 {
            return "Not learned".to_string();
        }
        match self {
            Self::Swordcraft if r == 3 => "+3 Might and +1 morale".to_string(),
            Self::Swordcraft => format!("+{r} Might"),
            Self::Bulwark => format!("+{r} Ward"),
            Self::Sorcery => format!("+{r} Arcana"),
            Self::Pathfinding => format!("+{} movement a day", 150 * r),
            Self::Scouting if r >= 2 => format!("+{} sight on the map and +1 luck", 2 * r),
            Self::Scouting => format!("+{} sight on the map", 2 * r),
            Self::Estates => format!("+{} gold a day", 250 * r),
            Self::Mysticism => format!("+{} focus regained a day", 2 * r),
            Self::Learning => format!("+{}% experience", 15 * r),
            Self::Siegecraft => match r {
                1 => "Catapult misses 10% (not 20%); 30% of hits are heavy".into(),
                2 => "Catapult misses 5%, 40% heavy hits; creatures batter walls +1".into(),
                _ => "Catapult never misses and throws two stones a round, 50% heavy; +1 battering".into(),
            },
            Self::Volley if r >= usize::from(VOLLEY_FULL_RANGE_RANK) => {
                format!("+{}% shot damage, and long range no longer halves a shot", VOLLEY_PERCENT[r])
            }
            Self::Volley => format!("+{}% shot damage", VOLLEY_PERCENT[r]),
            Self::Rallying => format!("+{} morale", RALLY_MORALE[r]),
            Self::Providence => format!("+{} luck", PROVIDENCE_LUCK[r]),
            Self::Parley => match r {
                1 => format!("Daunted guards are {}% likelier to offer to join", PARLEY_JOIN_PERCENT[r]),
                2 => format!(
                    "{}% likelier to join, and packs of up to {} may join",
                    PARLEY_JOIN_PERCENT[r], PARLEY_MOST_TO_JOIN[r]
                ),
                _ => format!("{}% likelier to join, and guards of any number may join", PARLEY_JOIN_PERCENT[r]),
            },
            Self::Insight => format!(
                "{}% chance to learn each enemy spell of level {} or lower seen in battle",
                INSIGHT_PERCENT[r], INSIGHT_MAX_LEVEL[r]
            ),
            Self::Warding => format!("Each enemy spell has a {}% chance to fail on each of your stacks", WARDING_PERCENT[r]),
            Self::FieldSurgery => format!("{}% of the creatures lost in a won battle rejoin the army", SURGERY_PERCENT[r]),
        }
    }

    /// What `rank` ranks add to a hero's plain numbers.
    pub fn bonus(self, rank: u8) -> Bonus {
        let r = i32::from(rank);
        match self {
            Self::Swordcraft => Bonus { might: r, morale: i32::from(rank >= 3), ..Bonus::default() },
            Self::Bulwark => Bonus { ward: r, ..Bonus::default() },
            Self::Sorcery => Bonus { arcana: r, ..Bonus::default() },
            Self::Pathfinding => Bonus { movement: 150 * r, ..Bonus::default() },
            Self::Estates => Bonus { gold: 250 * i64::from(rank), ..Bonus::default() },
            Self::Scouting => Bonus { luck: i32::from(rank >= 2), ..Bonus::default() },
            Self::Rallying => Bonus { morale: RALLY_MORALE[at(rank)], ..Bonus::default() },
            Self::Providence => Bonus { luck: PROVIDENCE_LUCK[at(rank)], ..Bonus::default() },
            Self::Mysticism
            | Self::Learning
            | Self::Siegecraft
            | Self::Volley
            | Self::Parley
            | Self::Insight
            | Self::Warding
            | Self::FieldSurgery => Bonus::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub kind: SkillKind,
    pub rank: u8,
}

/// The rank of `kind` among `skills`, 0 if absent.
pub fn rank_in(skills: &[Skill], kind: SkillKind) -> u8 {
    skills.iter().find(|s| s.kind == kind).map_or(0, |s| s.rank)
}

/// How many different skills a hero can learn, and how far each can be raised.
pub const MAX_SKILLS: usize = 6;
pub const MAX_SKILL_RANK: u8 = 3;

/// One of a hero's four attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attribute {
    Might,
    Ward,
    Arcana,
    Lore,
}

impl Attribute {
    pub const ALL: [Attribute; 4] = [Self::Might, Self::Ward, Self::Arcana, Self::Lore];

    pub fn name(self) -> &'static str {
        match self {
            Self::Might => "Might",
            Self::Ward => "Ward",
            Self::Arcana => "Arcana",
            Self::Lore => "Lore",
        }
    }

    /// This attribute's value in `a`.
    pub fn of(self, a: &Attributes) -> i32 {
        match self {
            Self::Might => a.might,
            Self::Ward => a.ward,
            Self::Arcana => a.arcana,
            Self::Lore => a.lore,
        }
    }

    /// Raises this attribute in `a` by one.
    pub fn raise(self, a: &mut Attributes) {
        match self {
            Self::Might => a.might += 1,
            Self::Ward => a.ward += 1,
            Self::Arcana => a.arcana += 1,
            Self::Lore => a.lore += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rank_reads_differently_and_master_is_named() {
        assert_eq!(rank_name(3), "Master");
        for k in SkillKind::ALL {
            let texts: Vec<String> = (1..=MAX_SKILL_RANK).map(|r| k.rank_effect(r)).collect();
            assert!(texts[0] != texts[1] && texts[1] != texts[2], "{k:?} ranks read the same");
        }
    }

    #[test]
    fn rank_tables_grow() {
        for r in 1..4 {
            assert!(VOLLEY_PERCENT[r] > VOLLEY_PERCENT[r - 1]);
            assert!(WARDING_PERCENT[r] > WARDING_PERCENT[r - 1]);
            assert!(INSIGHT_PERCENT[r] > INSIGHT_PERCENT[r - 1]);
            assert!(SURGERY_PERCENT[r] > SURGERY_PERCENT[r - 1]);
            assert!(PARLEY_JOIN_PERCENT[r] > PARLEY_JOIN_PERCENT[r - 1]);
            assert!(SIEGE_MISS_PERCENT[r] < SIEGE_MISS_PERCENT[r - 1]);
        }
        assert_eq!(SkillKind::Rallying.bonus(2).morale, 2);
        assert_eq!(SkillKind::Providence.bonus(3).luck, 3);
    }
}
