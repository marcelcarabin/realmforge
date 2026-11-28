//! The sound each battle event makes. Blows and shots sound like the creature that makes them.

use super::missile::{missile_of, Missile};
use crate::audio::Sfx;
use realm_combat::{AttackKind, Battle, BattleEvent};
use realm_core::{Ability, UnitStats};

/// What a played-back battle event sounds like, if anything.
pub fn event_sound(event: &BattleEvent, battle: &Battle) -> Option<Sfx> {
    match event {
        BattleEvent::Moved { .. } => Some(Sfx::Step),
        BattleEvent::Attacked { attacker, kind, .. } => Some(
            battle
                .stack(*attacker)
                .map_or(Sfx::Melee, |s| strike(&s.stats, *kind)),
        ),
        BattleEvent::SpellCast { .. } => Some(Sfx::Spell),
        BattleEvent::Died { .. } => Some(Sfx::Death),
        BattleEvent::Battered { damage, .. } | BattleEvent::CatapultFired { damage, .. } => {
            (*damage > 0).then_some(Sfx::Impact)
        }
        BattleEvent::TowerShot { .. } => Some(Sfx::Shot),
        _ => None,
    }
}

/// The sound of one blow or shot by a creature: a shot by its missile, a blow by its build.
pub fn strike(stats: &UnitStats, kind: AttackKind) -> Sfx {
    if kind == AttackKind::Shot {
        return match missile_of(stats) {
            Missile::Arcane => Sfx::Magic,
            _ => Sfx::Shot,
        };
    }
    if stats.has(Ability::Large) || stats.tier >= 6 {
        Sfx::Impact
    } else if stats.has(Ability::Flying) {
        Sfx::Claw
    } else if stats.has(Ability::Cleave) {
        Sfx::Blade
    } else {
        Sfx::Melee
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::{FactionId, UnitId};

    fn unit(id: &str, tier: u8, abilities: Vec<Ability>) -> UnitStats {
        UnitStats {
            id: UnitId::new(id),
            name: id.to_owned(),
            faction: FactionId::new("x"),
            tier,
            attack: 1,
            defense: 1,
            damage_min: 1,
            damage_max: 1,
            hit_points: 1,
            speed: 1,
            shots: 0,
            weekly_growth: 1,
            cost: Default::default(),
            abilities,
        }
    }

    #[test]
    fn blows_sound_like_the_creature_that_makes_them() {
        let plain = unit("a.plain", 1, vec![]);
        assert_eq!(strike(&plain, AttackKind::Melee), Sfx::Melee);
        let hawk = unit("a.hawk", 2, vec![Ability::Flying]);
        assert_eq!(strike(&hawk, AttackKind::Melee), Sfx::Claw);
        let lancer = unit("a.lancer", 3, vec![Ability::Cleave]);
        assert_eq!(strike(&lancer, AttackKind::Melee), Sfx::Blade);
        let colossus = unit("a.colossus", 3, vec![Ability::Large]);
        assert_eq!(strike(&colossus, AttackKind::Melee), Sfx::Impact);
        let titan = unit("a.titan", 7, vec![]);
        assert_eq!(strike(&titan, AttackKind::Melee), Sfx::Impact);
    }

    #[test]
    fn shots_sound_by_their_missile() {
        let archer = unit("tidewardens.reed_archer", 2, vec![Ability::Ranged]);
        assert_eq!(strike(&archer, AttackKind::Shot), Sfx::Shot);
        let warden = unit("thornfolk.wyrdbough_warden", 5, vec![Ability::Ranged]);
        assert_eq!(strike(&warden, AttackKind::Shot), Sfx::Magic);
    }
}
