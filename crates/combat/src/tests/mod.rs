//! Shared fixtures. Tests live here rather than in `tests/` so they can arrange positions.

mod ai;
mod combat;
mod fort;
mod machines;
mod morale;
mod preview;
mod setup;
mod siege;
mod skills;
mod spells;
mod turns;

use crate::*;
use realm_core::*;
use std::collections::HashMap;

pub(crate) struct Units(HashMap<UnitId, UnitStats>);

impl UnitLookup for Units {
    fn unit(&self, id: &UnitId) -> Option<&UnitStats> {
        self.0.get(id)
    }
}

/// A plain tier-1 creature: 5 attack, 5 defense, 2-4 damage, 10 hp, speed 5.
pub(crate) fn unit(id: &str) -> UnitStats {
    UnitStats {
        id: UnitId::new(id),
        name: id.to_string(),
        faction: FactionId::new("test"),
        tier: 1,
        attack: 5,
        defense: 5,
        damage_min: 2,
        damage_max: 4,
        hit_points: 10,
        speed: 5,
        shots: 0,
        weekly_growth: 1,
        cost: Resources::default(),
        abilities: Vec::new(),
    }
}

pub(crate) fn with(id: &str, abilities: &[Ability]) -> UnitStats {
    let mut stats = unit(id);
    stats.abilities = abilities.to_vec();
    if abilities.contains(&Ability::Ranged) {
        stats.shots = 12;
    }
    stats
}

pub(crate) fn side(stacks: &[(&UnitStats, u32)], hero: Option<HeroSetup>) -> SideSetup {
    let mut army = Army::default();
    for (slot, (stats, count)) in stacks.iter().enumerate() {
        army.slots[slot] = Some(Stack {
            unit: stats.id.clone(),
            count: *count,
        });
    }
    SideSetup {
        army,
        hero,
        ..SideSetup::default()
    }
}

pub(crate) fn lookup(stats: &[&UnitStats]) -> Units {
    Units(stats.iter().map(|s| (s.id.clone(), (*s).clone())).collect())
}

/// A hero-less battle with no obstacles. Ids number the attacker's stacks first.
pub(crate) fn duel(attackers: &[(&UnitStats, u32)], defenders: &[(&UnitStats, u32)]) -> Battle {
    with_heroes(attackers, None, defenders, None)
}

pub(crate) fn with_heroes(
    attackers: &[(&UnitStats, u32)],
    attacking_hero: Option<HeroSetup>,
    defenders: &[(&UnitStats, u32)],
    defending_hero: Option<HeroSetup>,
) -> Battle {
    let all: Vec<&UnitStats> = attackers.iter().chain(defenders).map(|p| p.0).collect();
    let mut battle = Battle::new(
        side(attackers, attacking_hero),
        side(defenders, defending_hero),
        &lookup(&all),
        7,
    )
    .expect("valid setup");
    battle.obstacles.clear();
    battle
}

pub(crate) fn at(col: i32, row: i32) -> Hex {
    field::from_offset(col, row)
}

pub(crate) fn place(battle: &mut Battle, id: usize, col: i32, row: i32) {
    battle.stacks[id].position = at(col, row);
}

pub(crate) fn spell(id: &str, target: SpellTarget, effect: SpellEffect) -> SpellDef {
    SpellDef {
        id: SpellId::new(id),
        name: id.to_string(),
        level: 1,
        focus_cost: 5,
        target,
        effect,
        description: String::new(),
    }
}

pub(crate) fn caster(arcana: i32, focus: i32, spells: Vec<SpellDef>) -> Option<HeroSetup> {
    Some(HeroSetup {
        attributes: Attributes {
            arcana,
            ..Attributes::default()
        },
        focus,
        spells,
        creature_bonus: Vec::new(),
        skills: Vec::new(),
    })
}

pub(crate) fn active(battle: &Battle) -> usize {
    battle.active().expect("battle running").0
}
