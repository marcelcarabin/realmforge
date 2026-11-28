//! Small real battles for the battle screen's tests.

use realm_combat::{Action, Battle, HeroSetup, SideSetup, UnitLookup};
use realm_core::{
    Ability, Army, Attributes, FactionId, Hex, Resources, SpellDef, SpellEffect, SpellId,
    SpellTarget, UnitId, UnitStats,
};

pub struct Units(Vec<UnitStats>);

impl UnitLookup for Units {
    fn unit(&self, id: &UnitId) -> Option<&UnitStats> {
        self.0.iter().find(|u| &u.id == id)
    }
}

pub fn unit(id: &str, speed: i32, abilities: &[Ability]) -> UnitStats {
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
        speed,
        shots: if abilities.contains(&Ability::Ranged) {
            6
        } else {
            0
        },
        weekly_growth: 1,
        cost: Resources::default(),
        abilities: abilities.to_vec(),
    }
}

pub fn spell(id: &str, target: SpellTarget, focus_cost: i32) -> SpellDef {
    SpellDef {
        id: SpellId::new(id),
        name: id.to_string(),
        level: 1,
        focus_cost,
        target,
        effect: match target {
            SpellTarget::Ally | SpellTarget::AllAllies => SpellEffect::BuffAttack {
                amount: 2,
                rounds: 2,
            },
            _ => SpellEffect::Damage {
                base: 5,
                per_arcana: 1,
            },
        },
        description: String::new(),
    }
}

pub fn hero(spells: Vec<SpellDef>) -> HeroSetup {
    HeroSetup {
        attributes: Attributes {
            might: 1,
            ward: 1,
            arcana: 1,
            lore: 1,
        },
        focus: 10,
        spells,
        creature_bonus: Vec::new(),
        skills: Vec::new(),
    }
}

/// A battle between one stack of each unit.
pub fn battle(
    attacker: &[(UnitStats, u32)],
    defender: &[(UnitStats, u32)],
    heroes: [Option<HeroSetup>; 2],
) -> Battle {
    let units = Units(
        attacker
            .iter()
            .chain(defender)
            .map(|(u, _)| u.clone())
            .collect(),
    );
    let side = |stacks: &[(UnitStats, u32)], hero: Option<HeroSetup>| {
        let mut army = Army::default();
        for (stats, count) in stacks {
            army.add(&stats.id, *count);
        }
        SideSetup { army, hero, ..SideSetup::default() }
    };
    let [a, d] = heroes;
    Battle::new(side(attacker, a), side(defender, d), &units, 11).expect("test battle")
}

/// Moves the active stack to a free hex in the middle with room all around it.
pub fn move_to_middle(battle: &mut Battle) -> Hex {
    let id = battle.active().expect("active");
    let hex = battle
        .reachable(id)
        .into_iter()
        .find(|h| {
            let (col, row) = realm_combat::field::to_offset(*h);
            (6..=8).contains(&col)
                && (3..=7).contains(&row)
                && h.neighbors()
                    .iter()
                    .flat_map(|n| n.neighbors())
                    .all(|n| !battle.obstacles().contains(&n))
        })
        .expect("open middle hex");
    battle.apply(Action::Move(hex)).expect("move");
    hex
}
