//! Map spells the computer casts: the road home to save a threatened town, and a tailwind
//! to reach a prize that lies just beyond today's march.

use crate::strength::{army_strength, behind_fort, outmatches};
use crate::threats::Threats;
use crate::{targets, towns};
use realm_adventure::reachable_today;
use realm_core::{HeroId, MapEffect, SpellId, TownId};
use realm_game::GameSession;

/// The hero's map spells with their effects, in the order it learnt them.
fn map_spells(session: &GameSession, hero: HeroId) -> Vec<(SpellId, MapEffect)> {
    let Some(h) = session.world.hero(hero) else {
        return Vec::new();
    };
    h.spells
        .iter()
        .filter_map(|id| session.content.spell(id))
        .filter_map(|s| s.map_effect().map(|e| (s.id.clone(), e)))
        .collect()
}

/// If one of the player's towns could fall next turn, the hero cannot walk there today, and
/// with the hero inside it would hold, the hero casts its way home and runs the town. True
/// if it did: its day is then over.
pub(crate) fn rush_home(session: &mut GameSession, hero: HeroId, threats: &Threats) -> bool {
    let spells: Vec<(SpellId, bool)> = map_spells(session, hero)
        .into_iter()
        .filter_map(|(id, e)| match e {
            MapEffect::Homeward { chosen } => Some((id, chosen)),
            _ => None,
        })
        .filter(|(id, _)| session.map_spell_refusal(hero, id).is_none())
        .collect();
    if spells.is_empty() {
        return false;
    }
    let Some(h) = session.world.hero(hero) else {
        return false;
    };
    let own = army_strength(&session.content, &h.army);
    if own == 0 {
        return false;
    }
    let reach = reachable_today(&session.world, hero);
    let player = h.owner;
    // The worst threatened town first.
    let mut endangered: Vec<(u64, TownId)> = session
        .towns
        .iter()
        .filter(|t| t.owner == Some(player) && t.position != h.position && !reach.contains_key(&t.position))
        .map(|t| (threats.menacing(session, t.id), t.id))
        .filter(|&(foe, _)| foe > 0)
        .collect();
    endangered.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let homes = session.homeward_towns(hero);
    for (foe, town) in endangered {
        let Some(t) = session.town(town) else { continue };
        let garrison = army_strength(&session.content, &t.garrison);
        if !outmatches(behind_fort(garrison + own, crate::strength::town_defense(session, town)), foe, 100) {
            continue;
        }
        // The plain spell if it leads there, else one that lets the caster choose.
        let nearest = homes.first() == Some(&town);
        let pick = spells
            .iter()
            .filter(|(_, chosen)| nearest || *chosen)
            .min_by_key(|(_, chosen)| *chosen);
        let Some((spell, _)) = pick.cloned() else { continue };
        if session.cast_adventure_spell(hero, &spell, Some(town)).is_ok() {
            towns::manage(session, town, threats);
            return true;
        }
    }
    false
}

/// Lends the hero more movement when it has run out with a prize still to go for. True if
/// it cast.
pub(crate) fn stride_on(session: &mut GameSession, hero: HeroId, threats: &Threats) -> bool {
    if targets::choose(session, hero, threats).is_none() {
        return false;
    }
    let stride = map_spells(session, hero)
        .into_iter()
        .find(|(id, e)| matches!(e, MapEffect::Stride { .. }) && session.map_spell_refusal(hero, id).is_none());
    match stride {
        Some((id, _)) => session.cast_adventure_spell(hero, &id, None).is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::{PlayerId, Tile};

    /// A raider beside player 0's empty town while player 0's hero, strong enough to hold
    /// it, is far away knowing `spell`.
    fn far_from_a_raided_home(spell: &str) -> (GameSession, HeroId, TownId) {
        let mut s = two_computers();
        let home = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).expect("home").id;
        let gate = s.town(home).unwrap().position;
        let beside = gate.neighbors().into_iter().find(|&t| s.world.map.passable(t) && s.world.hero_at(t).is_none()).expect("open");
        let foe = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().clone();
        let unit = foe.army.stacks().next().unwrap().unit.clone();
        let raider = s.world.hero_mut(foe.id).unwrap();
        raider.position = beside;
        raider.army.add(&unit, 30);
        s.towns[home.0 as usize].garrison = Default::default();
        let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
        let far = (0..h)
            .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
            .filter(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
            .max_by_key(|t| (t.x - gate.x).abs().max((t.y - gate.y).abs()))
            .expect("far tile");
        let hero = s.world.heroes.iter_mut().find(|h| h.owner == PlayerId(0)).unwrap();
        hero.position = far;
        hero.army.add(&unit, 400);
        hero.spells.push(SpellId::new(spell));
        hero.focus = 50;
        let id = hero.id;
        (s, id, home)
    }

    #[test]
    fn a_hero_far_away_casts_its_way_home_to_a_threatened_town() {
        for spell in ["hearth_call", "lantern_road"] {
            let (mut s, hero, home) = far_from_a_raided_home(spell);
            let threats = Threats::new(&s, PlayerId(0));
            assert!(threats.menacing(&s, home) > 0);
            assert!(rush_home(&mut s, hero, &threats), "{spell}");
            assert_eq!(s.world.hero(hero).unwrap().position, s.town(home).unwrap().position);
        }
    }

    #[test]
    fn no_rush_home_without_a_threat() {
        let (mut s, hero, _) = far_from_a_raided_home("hearth_call");
        let threats = Threats::none();
        assert!(!rush_home(&mut s, hero, &threats));
    }

    #[test]
    fn a_hero_out_of_movement_with_a_prize_ahead_takes_a_tailwind() {
        let mut s = two_computers();
        let hero = s.world.heroes.iter_mut().find(|h| h.owner == PlayerId(0)).unwrap();
        hero.spells.push(SpellId::new("tailwind_stride"));
        hero.focus = 50;
        hero.movement = 0;
        let id = hero.id;
        let threats = Threats::none();
        assert!(stride_on(&mut s, id, &threats));
        assert!(s.world.hero(id).unwrap().movement > 0);
        assert!(!stride_on(&mut s, id, &threats), "once a day");
    }
}
