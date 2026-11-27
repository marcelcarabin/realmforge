//! realm-core: the shared vocabulary of Realmforge.
//!
//! Every other crate depends on these types. They are the contract between workers, so change
//! them only through the boss (see `.agents/project.md`). Pure data: no I/O, no randomness,
//! no rendering.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Sub, SubAssign};

// ---------------------------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------------------------

/// Stable string ids from the content files, e.g. `"emberkin.cinderling"`.
macro_rules! string_id {
    ($($name:ident),*) => {$(
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self { Self(id.into()) }
            pub fn as_str(&self) -> &str { &self.0 }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0) }
        }
    )*};
}
string_id!(FactionId, UnitId, BuildingId, SpellId, HeroDefId);

/// Runtime ids for things that exist in a running game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u8);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HeroId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TownId(pub u32);

// ---------------------------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResourceKind { Gold, Timber, Stone, Aether, Glimmer, Brimsalt }

impl ResourceKind {
    pub const ALL: [ResourceKind; 6] = [Self::Gold, Self::Timber, Self::Stone, Self::Aether, Self::Glimmer, Self::Brimsalt];
}

/// An amount of every resource. Used for stockpiles, costs and income.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Resources {
    pub gold: i64,
    pub timber: i64,
    pub stone: i64,
    pub aether: i64,
    pub glimmer: i64,
    pub brimsalt: i64,
}

impl Resources {
    pub fn gold(gold: i64) -> Self { Self { gold, ..Self::default() } }

    pub fn get(&self, kind: ResourceKind) -> i64 {
        match kind {
            ResourceKind::Gold => self.gold,
            ResourceKind::Timber => self.timber,
            ResourceKind::Stone => self.stone,
            ResourceKind::Aether => self.aether,
            ResourceKind::Glimmer => self.glimmer,
            ResourceKind::Brimsalt => self.brimsalt,
        }
    }

    pub fn get_mut(&mut self, kind: ResourceKind) -> &mut i64 {
        match kind {
            ResourceKind::Gold => &mut self.gold,
            ResourceKind::Timber => &mut self.timber,
            ResourceKind::Stone => &mut self.stone,
            ResourceKind::Aether => &mut self.aether,
            ResourceKind::Glimmer => &mut self.glimmer,
            ResourceKind::Brimsalt => &mut self.brimsalt,
        }
    }

    /// True when every resource in `self` is at least the one in `cost`.
    pub fn covers(&self, cost: &Resources) -> bool {
        ResourceKind::ALL.iter().all(|&k| self.get(k) >= cost.get(k))
    }

    pub fn scaled(&self, factor: i64) -> Resources {
        let mut out = *self;
        for k in ResourceKind::ALL { *out.get_mut(k) *= factor; }
        out
    }
}

impl Add for Resources {
    type Output = Resources;
    fn add(mut self, rhs: Resources) -> Resources { self += rhs; self }
}
impl AddAssign for Resources {
    fn add_assign(&mut self, rhs: Resources) { for k in ResourceKind::ALL { *self.get_mut(k) += rhs.get(k); } }
}
impl Sub for Resources {
    type Output = Resources;
    fn sub(mut self, rhs: Resources) -> Resources { self -= rhs; self }
}
impl SubAssign for Resources {
    fn sub_assign(&mut self, rhs: Resources) { for k in ResourceKind::ALL { *self.get_mut(k) -= rhs.get(k); } }
}

// ---------------------------------------------------------------------------------------------
// Hex grid (axial coordinates, pointy-top). Used by battles; adventure maps use `Tile`.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Hex { pub q: i32, pub r: i32 }

impl Hex {
    pub const DIRECTIONS: [Hex; 6] = [
        Hex { q: 1, r: 0 }, Hex { q: 1, r: -1 }, Hex { q: 0, r: -1 },
        Hex { q: -1, r: 0 }, Hex { q: -1, r: 1 }, Hex { q: 0, r: 1 },
    ];

    pub const fn new(q: i32, r: i32) -> Self { Self { q, r } }
    pub fn s(self) -> i32 { -self.q - self.r }
    pub fn neighbors(self) -> [Hex; 6] { Self::DIRECTIONS.map(|d| Hex::new(self.q + d.q, self.r + d.r)) }
    pub fn distance(self, other: Hex) -> u32 {
        ((self.q - other.q).abs() + (self.r - other.r).abs() + (self.s() - other.s()).abs()) as u32 / 2
    }
}

/// A square adventure-map tile position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tile { pub x: i32, pub y: i32 }

impl Tile {
    pub const fn new(x: i32, y: i32) -> Self { Self { x, y } }
    /// The 8 surrounding tiles (diagonals included).
    pub fn neighbors(self) -> [Tile; 8] {
        let Tile { x, y } = self;
        [Tile::new(x - 1, y - 1), Tile::new(x, y - 1), Tile::new(x + 1, y - 1), Tile::new(x - 1, y),
         Tile::new(x + 1, y), Tile::new(x - 1, y + 1), Tile::new(x, y + 1), Tile::new(x + 1, y + 1)]
    }
}

// ---------------------------------------------------------------------------------------------
// Units and armies
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ability {
    Flying,
    /// Shoots instead of walking up; carries `UnitStats::shots`.
    Ranged,
    /// No counter-attack from the target.
    Unanswerable,
    /// Hits the target and the hex behind it.
    Cleave,
    /// Counter-attacks every time it is attacked, not just once per round.
    Vigilant,
    /// Heals `amount` hit points of the top creature at the start of its turn.
    Regenerate,
    /// Immune to all spells.
    Spellproof,
    /// Takes up two hexes.
    Large,
}

/// Static description of a creature type, loaded from content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitStats {
    pub id: UnitId,
    pub name: String,
    pub faction: FactionId,
    /// 1 (weakest) to 7 (strongest).
    pub tier: u8,
    pub attack: i32,
    pub defense: i32,
    pub damage_min: i32,
    pub damage_max: i32,
    pub hit_points: i32,
    /// Hexes per battle turn.
    pub speed: i32,
    /// Ranged attacks available per battle; 0 for melee units.
    #[serde(default)]
    pub shots: i32,
    /// Creatures added to the town's pool each week.
    pub weekly_growth: i32,
    pub cost: Resources,
    #[serde(default)]
    pub abilities: Vec<Ability>,
}

impl UnitStats {
    pub fn has(&self, ability: Ability) -> bool { self.abilities.contains(&ability) }
}

/// A number of creatures of one type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack { pub unit: UnitId, pub count: u32 }

/// Slots an army (hero or town garrison) can hold.
pub const ARMY_SLOTS: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Army { pub slots: [Option<Stack>; ARMY_SLOTS] }

impl Army {
    pub fn is_empty(&self) -> bool { self.slots.iter().all(Option::is_none) }

    pub fn stacks(&self) -> impl Iterator<Item = &Stack> { self.slots.iter().flatten() }

    /// Adds creatures, merging with a stack of the same unit, else using the first free slot.
    /// Returns false (and changes nothing) when there is no room.
    pub fn add(&mut self, unit: &UnitId, count: u32) -> bool {
        if let Some(stack) = self.slots.iter_mut().flatten().find(|s| &s.unit == unit) {
            stack.count += count;
            return true;
        }
        match self.slots.iter_mut().find(|s| s.is_none()) {
            Some(slot) => { *slot = Some(Stack { unit: unit.clone(), count }); true }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Heroes, spells, players
// ---------------------------------------------------------------------------------------------

/// A hero's core attributes. `might` adds to creature attack, `ward` to defense, `arcana` to
/// spell strength, `lore` to maximum focus (spell points: `lore * 10`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes { pub might: i32, pub ward: i32, pub arcana: i32, pub lore: i32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HeroClass { Warden, Mystic }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroDef {
    pub id: HeroDefId,
    pub name: String,
    pub faction: FactionId,
    pub class: HeroClass,
    pub attributes: Attributes,
    #[serde(default)]
    pub starting_spells: Vec<SpellId>,
    pub biography: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpellTarget { Ally, Enemy, AllEnemies, AllAllies, Hex }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellEffect {
    /// Damage = `base + per_arcana * arcana`.
    Damage { base: i32, per_arcana: i32 },
    /// Restores hit points the same way.
    Heal { base: i32, per_arcana: i32 },
    /// Adds to attack, defense or speed for `rounds` battle rounds.
    BuffAttack { amount: i32, rounds: u8 },
    BuffDefense { amount: i32, rounds: u8 },
    BuffSpeed { amount: i32, rounds: u8 },
    /// Target skips its next turn.
    Stun,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpellDef {
    pub id: SpellId,
    pub name: String,
    /// 1 to 4; higher needs a better guild.
    pub level: u8,
    pub focus_cost: i32,
    pub target: SpellTarget,
    pub effect: SpellEffect,
    pub description: String,
}

/// A hero on the adventure map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hero {
    pub id: HeroId,
    pub def: HeroDefId,
    pub owner: PlayerId,
    pub position: Tile,
    pub attributes: Attributes,
    pub level: u32,
    pub experience: u64,
    pub focus: i32,
    /// Movement left today, in movement points (a plain tile costs 100).
    pub movement: i32,
    pub army: Army,
    pub spells: Vec<SpellId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Controller { Human, Computer }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub faction: FactionId,
    pub controller: Controller,
    pub resources: Resources,
    pub defeated: bool,
}

/// Calendar: day 1..=7 of week, week 1..=4 of month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Date { pub day: u32 }

impl Date {
    pub fn day_of_week(self) -> u32 { (self.day - 1) % 7 + 1 }
    pub fn week(self) -> u32 { (self.day - 1) / 7 + 1 }
    pub fn is_new_week(self) -> bool { self.day > 1 && self.day_of_week() == 1 }
}

impl Default for Date { fn default() -> Self { Date { day: 1 } } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_distance() {
        assert_eq!(Hex::new(0, 0).distance(Hex::new(2, -1)), 2);
        assert!(Hex::new(0, 0).neighbors().iter().all(|n| n.distance(Hex::new(0, 0)) == 1));
    }

    #[test]
    fn resources_math() {
        let a = Resources { gold: 100, timber: 2, ..Default::default() };
        assert!(a.covers(&Resources::gold(100)));
        assert!(!a.covers(&Resources { stone: 1, ..Default::default() }));
        assert_eq!((a - Resources::gold(40)).gold, 60);
        assert_eq!(a.scaled(3).timber, 6);
    }

    #[test]
    fn army_merges_and_fills() {
        let mut army = Army::default();
        let u = UnitId::new("a");
        assert!(army.add(&u, 5));
        assert!(army.add(&u, 3));
        assert_eq!(army.stacks().next().unwrap().count, 8);
        for i in 0..5 { assert!(army.add(&UnitId::new(format!("x{i}")), 1)); }
        assert!(!army.add(&UnitId::new("full"), 1));
    }

    #[test]
    fn calendar() {
        assert!(Date { day: 8 }.is_new_week());
        assert!(!Date { day: 1 }.is_new_week());
        assert_eq!(Date { day: 15 }.week(), 3);
    }
}
