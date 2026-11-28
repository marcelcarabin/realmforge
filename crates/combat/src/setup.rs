//! Building a battle: input validation and deployment.

use crate::field::{
    from_offset, random_obstacles, to_offset, wall_hexes, CLEARED_FOR_WALLS, WIDTH,
};
use crate::luck::{clamp_luck, clamp_morale};
use crate::machines::{machine_hex, machine_stats};
use crate::state::{Battle, BattleStack, HeroState, Side, StackId};
use crate::UnitLookup;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use realm_core::{Ability, Army, Attributes, MachineKind, Skill, SpellDef, UnitId};
use std::collections::VecDeque;

/// The hero leading one side.
#[derive(Clone, Debug, Default)]
pub struct HeroSetup {
    pub attributes: Attributes,
    /// Spell points available.
    pub focus: i32,
    pub spells: Vec<SpellDef>,
    /// Extra stats for some of the side's creatures, from the hero's specialty.
    pub creature_bonus: Vec<CreatureBonus>,
    /// The hero's skills; the battle reads Siegecraft, Volley and Warding.
    pub skills: Vec<Skill>,
}

/// Added to the base stats of every stack of `unit` on the hero's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatureBonus {
    pub unit: UnitId,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
}

/// One side of a battle. `hero` is `None` for neutral creatures.
#[derive(Clone, Debug, Default)]
pub struct SideSetup {
    pub army: Army,
    pub hero: Option<HeroSetup>,
    /// Morale of every creature stack, clamped to -3..=3.
    pub morale: i32,
    /// Luck of every creature stack, clamped to 0..=3.
    pub luck: i32,
    /// War machines deployed at the side's back edge; duplicates are ignored.
    pub machines: Vec<MachineKind>,
}

/// Why a battle could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// A side has no creatures.
    EmptyArmy(Side),
    /// The lookup does not know this unit.
    UnknownUnit(UnitId),
    /// The unit has non-positive hit points or speed, or a bad damage range.
    InvalidStats(UnitId),
}

impl std::fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupError::EmptyArmy(side) => write!(f, "{side:?} has no creatures"),
            SetupError::UnknownUnit(id) => write!(f, "unknown unit {id}"),
            SetupError::InvalidStats(id) => write!(f, "invalid stats for unit {id}"),
        }
    }
}

impl std::error::Error for SetupError {}

/// Row used by each army slot.
const DEPLOY_ROWS: [i32; realm_core::ARMY_SLOTS] = [0, 2, 4, 6, 8, 10];

impl Battle {
    /// Deploys both armies at opposite edges, places obstacles from `seed` and starts round 1.
    /// Slots holding zero creatures are ignored.
    pub fn new(
        attacker: SideSetup,
        defender: SideSetup,
        lookup: &dyn UnitLookup,
        seed: u64,
    ) -> Result<Battle, SetupError> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let obstacles = random_obstacles(&mut rng);
        let mut stacks = Vec::new();
        let mut heroes = [None, None];
        let mut machines = Vec::new();
        for (side, setup) in [(Side::Attacker, attacker), (Side::Defender, defender)] {
            let before = stacks.len();
            for (slot, entry) in setup.army.slots.iter().enumerate() {
                let Some(entry) = entry.as_ref().filter(|s| s.count > 0) else {
                    continue;
                };
                let mut stats = lookup
                    .unit(&entry.unit)
                    .ok_or_else(|| SetupError::UnknownUnit(entry.unit.clone()))?
                    .clone();
                let boosts = setup.hero.iter().flat_map(|h| &h.creature_bonus);
                for b in boosts.filter(|b| b.unit == entry.unit) {
                    stats.attack += b.attack;
                    stats.defense += b.defense;
                    stats.speed += b.speed;
                }
                if stats.hit_points <= 0
                    || stats.speed <= 0
                    || stats.damage_min < 0
                    || stats.damage_max < stats.damage_min
                {
                    return Err(SetupError::InvalidStats(entry.unit.clone()));
                }
                // A large creature starts one column in, leaving room for its rear hex.
                let inset = i32::from(stats.has(Ability::Large));
                let column = match side {
                    Side::Attacker => inset,
                    Side::Defender => WIDTH - 1 - inset,
                };
                stacks.push(BattleStack {
                    id: StackId(stacks.len()),
                    side,
                    slot,
                    count: entry.count,
                    initial_count: entry.count,
                    top_hp: stats.hit_points,
                    position: from_offset(column, DEPLOY_ROWS[slot]),
                    shots_left: stats.shots.max(0),
                    stats,
                    buffs: Vec::new(),
                    stunned: false,
                    defending: false,
                    waited: false,
                    retaliated: false,
                    regenerated: false,
                    morale: clamp_morale(setup.morale),
                    luck: clamp_luck(setup.luck),
                    machine: None,
                    morale_checked: false,
                });
            }
            if stacks.len() == before {
                return Err(SetupError::EmptyArmy(side));
            }
            let mut kinds = setup.machines.clone();
            kinds.sort();
            kinds.dedup();
            machines.extend(kinds.into_iter().map(|k| (side, k)));
            heroes[side.index()] = setup.hero.map(|h| HeroState {
                attributes: h.attributes,
                focus: h.focus,
                spells: h.spells,
                has_cast: false,
                skills: h.skills,
            });
        }
        // Machines come after every creature stack, so creature ids follow army slots.
        for (side, kind) in machines {
            {
                let stats = machine_stats(kind);
                stacks.push(BattleStack {
                    id: StackId(stacks.len()),
                    side,
                    slot: 0,
                    count: 1,
                    initial_count: 1,
                    top_hp: stats.hit_points,
                    position: machine_hex(kind, side),
                    shots_left: stats.shots,
                    stats,
                    buffs: Vec::new(),
                    stunned: false,
                    defending: false,
                    waited: false,
                    retaliated: false,
                    regenerated: false,
                    morale: 0,
                    luck: 0,
                    machine: Some(kind),
                    morale_checked: false,
                });
            }
        }
        let mut battle = Battle {
            stacks,
            obstacles,
            walls: Vec::new(),
            fort: 0,
            siege: None,
            heroes,
            cast_log: [Vec::new(), Vec::new()],
            round: 0,
            queue: VecDeque::new(),
            waiting: VecDeque::new(),
            active: None,
            outcome: None,
            rng,
        };
        // Nothing animates before the first turn: every stack is fresh.
        battle.advance_turn(&mut Vec::new());
        Ok(battle)
    }

    /// Puts the defender behind a fort: `defense_bonus` extra defense for its creatures, and
    /// a wall with gates across its side of the field. Call before the first action. A
    /// bonus of zero or less means there is no fort and changes nothing.
    pub fn with_fort(mut self, defense_bonus: i32) -> Battle {
        if defense_bonus <= 0 {
            return self;
        }
        self.fort = defense_bonus;
        self.walls = wall_hexes();
        self.obstacles
            .retain(|&h| to_offset(h).0 < CLEARED_FOR_WALLS);
        self.obstacles.extend(&self.walls);
        self.obstacles.sort();
        self
    }
}
