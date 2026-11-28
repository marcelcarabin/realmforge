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
string_id!(FactionId, UnitId, BuildingId, SpellId, HeroDefId, ArtifactId);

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
    /// What this hero is known for: a starting skill and a lasting perk.
    #[serde(default)]
    pub specialty: Option<Specialty>,
}

/// A hero's lasting special talent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perk {
    /// Adds to one creature's attack, defense and speed in battle, and to its upgraded form.
    Creature { unit: UnitId, attack: i32, defense: i32, speed: i32 },
    /// Extra gold each day.
    Gold(i64),
    /// This many percent more movement each day.
    Movement(i32),
    /// This many percent more strength (damage, healing or bonus) for one spell.
    Spell { spell: SpellId, percent: i32 },
}

/// What a hero starts out knowing and keeps for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Specialty {
    /// A short title for the UI, e.g. "Drillmaster".
    pub title: String,
    /// Learned at rank 1 when the hero joins.
    pub skill: SkillKind,
    pub perk: Perk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpellTarget {
    Ally,
    Enemy,
    AllEnemies,
    AllAllies,
    Hex,
    /// Cast by the hero on the adventure map, never in battle.
    Map,
}

/// What a spell cast on the adventure map does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapEffect {
    /// Lifts the fog in a disc of `radius` tiles round the hero.
    FarSight { radius: i32 },
    /// Adds `base + per_arcana * arcana` movement points for today.
    Stride { base: i32, per_arcana: i32 },
    /// Finds every loose treasure within `radius` tiles and lifts the fog round each.
    TreasureSense { radius: i32 },
    /// Carries the hero to its owner's nearest free town, or with `chosen` to any free town
    /// of its owner's choosing. Uses up the rest of the day's movement.
    Homeward { chosen: bool },
}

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
    /// An adventure-map spell; its target is [`SpellTarget::Map`].
    Map(MapEffect),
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

impl SpellDef {
    /// Whether the spell is cast on the adventure map rather than in battle.
    pub fn on_map(&self) -> bool {
        self.target == SpellTarget::Map
    }

    /// The map effect, for adventure-map spells.
    pub fn map_effect(&self) -> Option<MapEffect> {
        match self.effect {
            SpellEffect::Map(effect) => Some(effect),
            _ => None,
        }
    }
}

/// What an artifact or a skill adds to a hero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bonus {
    pub might: i32,
    pub ward: i32,
    pub arcana: i32,
    pub lore: i32,
    /// Extra movement points each day.
    pub movement: i32,
    /// Extra gold each day.
    pub gold: i64,
    /// Battle morale for the hero's creatures (chance of an extra action or a lost turn).
    pub morale: i32,
    /// Battle luck for the hero's creatures (chance of a blow doing double damage).
    pub luck: i32,
}

impl AddAssign for Bonus {
    fn add_assign(&mut self, o: Bonus) {
        self.might += o.might;
        self.ward += o.ward;
        self.arcana += o.arcana;
        self.lore += o.lore;
        self.movement += o.movement;
        self.gold += o.gold;
        self.morale += o.morale;
        self.luck += o.luck;
    }
}

/// A battlefield engine a hero can buy and take into battle. It stands at its side's back
/// edge, never moves, and can be destroyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MachineKind {
    /// A heavy crossbow on a frame: shoots the enemy once each round.
    Thornbow,
    /// Patches up the side's front creature stack each round.
    MendersTent,
    /// Carries spare arrows and stones: the side's shooters never run out of shots.
    QuiverWagon,
}

impl MachineKind {
    pub const ALL: [MachineKind; 3] = [Self::Thornbow, Self::MendersTent, Self::QuiverWagon];

    pub fn name(self) -> &'static str {
        match self {
            Self::Thornbow => "Thornbow",
            Self::MendersTent => "Mender's Tent",
            Self::QuiverWagon => "Quiver Wagon",
        }
    }

    /// What it does, for the UI.
    pub fn effect(self) -> &'static str {
        match self {
            Self::Thornbow => "Shoots an enemy stack each round",
            Self::MendersTent => "Heals the front stack each round",
            Self::QuiverWagon => "Shooters never run out of shots",
        }
    }

    /// Price in gold.
    pub fn cost(self) -> i64 {
        match self {
            Self::Thornbow => 1500,
            Self::MendersTent => 1000,
            Self::QuiverWagon => 750,
        }
    }
}

/// Lowest and highest battle morale.
pub const MORALE_RANGE: (i32, i32) = (-3, 3);
/// Highest battle luck (luck is never negative).
pub const MAX_LUCK: i32 = 3;

/// A treasure as content defines it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactDef {
    pub id: ArtifactId,
    pub name: String,
    /// 1 (common) to 3 (rare).
    pub rarity: u8,
    pub bonus: Bonus,
    pub description: String,
}

/// A treasure a hero carries. The bonus is copied from the content so the hero needs no
/// lookups to know its strength.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub id: ArtifactId,
    pub bonus: Bonus,
}

/// How many artifacts a hero can carry.
pub const MAX_ARTIFACTS: usize = 6;

/// Hero skills, learned and improved by choosing at each new level.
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
}

impl SkillKind {
    pub const ALL: [SkillKind; 8] = [
        Self::Swordcraft,
        Self::Bulwark,
        Self::Sorcery,
        Self::Pathfinding,
        Self::Scouting,
        Self::Estates,
        Self::Mysticism,
        Self::Learning,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Swordcraft => "Swordcraft",
            Self::Bulwark => "Bulwark",
            Self::Sorcery => "Sorcery",
            Self::Pathfinding => "Pathfinding",
            Self::Scouting => "Scouting",
            Self::Estates => "Estates",
            Self::Mysticism => "Mysticism",
            Self::Learning => "Learning",
        }
    }

    /// What one rank does, for the UI.
    pub fn effect(self) -> &'static str {
        match self {
            Self::Swordcraft => "+1 Might; +1 morale at rank 3",
            Self::Bulwark => "+1 Ward",
            Self::Sorcery => "+1 Arcana",
            Self::Pathfinding => "+150 movement a day",
            Self::Scouting => "+2 sight on the map; +1 luck from rank 2",
            Self::Estates => "+250 gold a day",
            Self::Mysticism => "+2 focus a day",
            Self::Learning => "+15% experience",
        }
    }

    /// What `rank` ranks add to a hero.
    pub fn bonus(self, rank: u8) -> Bonus {
        let r = i32::from(rank);
        match self {
            Self::Swordcraft => Bonus { might: r, morale: i32::from(rank >= 3), ..Bonus::default() },
            Self::Bulwark => Bonus { ward: r, ..Bonus::default() },
            Self::Sorcery => Bonus { arcana: r, ..Bonus::default() },
            Self::Pathfinding => Bonus { movement: 150 * r, ..Bonus::default() },
            Self::Estates => Bonus { gold: 250 * i64::from(rank), ..Bonus::default() },
            Self::Scouting => Bonus { luck: i32::from(rank >= 2), ..Bonus::default() },
            Self::Mysticism | Self::Learning => Bonus::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub kind: SkillKind,
    pub rank: u8,
}

/// How many different skills a hero can learn, and how far each can be raised.
pub const MAX_SKILLS: usize = 6;
pub const MAX_SKILL_RANK: u8 = 3;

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
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    #[serde(default)]
    pub skills: Vec<Skill>,
    /// Level-up choices still to be made, oldest first: pick one skill of each pair.
    #[serde(default)]
    pub skill_offers: Vec<Vec<SkillKind>>,
    /// Gold in a chest the hero has opened, still to be kept or traded for experience.
    #[serde(default)]
    pub chest: Option<i64>,
    /// The hero's specialty perk, copied from its definition so no lookups are needed.
    #[serde(default)]
    pub perk: Option<Perk>,
    /// Adventure-map spells cast since the owner's turn began: each once a day.
    #[serde(default)]
    pub cast_today: Vec<SpellId>,
    /// War machines the hero brings to battle, at most one of each kind.
    #[serde(default)]
    pub machines: Vec<MachineKind>,
}

impl Hero {
    pub fn skill_rank(&self, kind: SkillKind) -> u8 {
        self.skills.iter().find(|s| s.kind == kind).map_or(0, |s| s.rank)
    }

    /// Everything the hero's artifacts and skills add.
    pub fn bonus(&self) -> Bonus {
        let mut total = Bonus::default();
        for a in &self.artifacts {
            total += a.bonus;
        }
        for s in &self.skills {
            total += s.kind.bonus(s.rank);
        }
        if let Some(Perk::Gold(gold)) = self.perk {
            total.gold += gold;
        }
        total
    }

    /// Extra movement in percent that the hero's specialty grants.
    pub fn movement_percent(&self) -> i32 {
        match self.perk {
            Some(Perk::Movement(percent)) => percent,
            _ => 0,
        }
    }

    /// Attributes with artifacts and skills counted: what battles use.
    pub fn effective_attributes(&self) -> Attributes {
        let b = self.bonus();
        let a = self.attributes;
        Attributes { might: a.might + b.might, ward: a.ward + b.ward, arcana: a.arcana + b.arcana, lore: a.lore + b.lore }
    }

    /// Most focus the hero can hold.
    pub fn max_focus(&self) -> i32 {
        self.effective_attributes().lore.max(0) * 10
    }

    /// Learns `kind`, or raises it a rank. False when that is not possible.
    pub fn learn(&mut self, kind: SkillKind) -> bool {
        if let Some(s) = self.skills.iter_mut().find(|s| s.kind == kind) {
            if s.rank >= MAX_SKILL_RANK {
                return false;
            }
            s.rank += 1;
            return true;
        }
        if self.skills.len() >= MAX_SKILLS {
            return false;
        }
        self.skills.push(Skill { kind, rank: 1 });
        true
    }

    /// Skills this hero could still learn or raise.
    pub fn learnable(&self) -> Vec<SkillKind> {
        SkillKind::ALL
            .into_iter()
            .filter(|&k| {
                let rank = self.skill_rank(k);
                if rank == 0 { self.skills.len() < MAX_SKILLS } else { rank < MAX_SKILL_RANK }
            })
            .collect()
    }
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
    fn skills_and_artifacts_add_up() {
        let mut h = Hero {
            id: HeroId(0),
            def: HeroDefId::new("h"),
            owner: PlayerId(0),
            position: Tile::new(0, 0),
            attributes: Attributes { might: 2, ward: 1, arcana: 1, lore: 1 },
            level: 1,
            experience: 0,
            focus: 0,
            movement: 0,
            army: Army::default(),
            spells: vec![],
            artifacts: vec![Artifact { id: ArtifactId::new("a"), bonus: Bonus { might: 2, lore: 1, ..Bonus::default() } }],
            skills: vec![],
            skill_offers: vec![],
            chest: None,
            perk: Some(Perk::Gold(100)),
            cast_today: Vec::new(),
            machines: Vec::new(),
        };
        assert!(h.learn(SkillKind::Swordcraft));
        assert!(h.learn(SkillKind::Swordcraft));
        assert_eq!(h.effective_attributes().might, 6);
        assert_eq!(h.max_focus(), 20);
        assert!(h.learn(SkillKind::Swordcraft));
        assert!(!h.learn(SkillKind::Swordcraft), "rank 3 is the cap");
        assert!(!h.learnable().contains(&SkillKind::Swordcraft));
        for k in [SkillKind::Bulwark, SkillKind::Sorcery, SkillKind::Pathfinding, SkillKind::Estates, SkillKind::Learning] {
            assert!(h.learn(k));
        }
        assert!(!h.learn(SkillKind::Scouting), "six skills at most");
        assert_eq!(h.bonus().movement, 150);
        assert_eq!(h.bonus().gold, 350, "Estates and the gold perk");
    }

    #[test]
    fn calendar() {
        assert!(Date { day: 8 }.is_new_week());
        assert!(!Date { day: 1 }.is_new_week());
        assert_eq!(Date { day: 15 }.week(), 3);
    }
}
