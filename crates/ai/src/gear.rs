//! Computer heroes dress themselves: the most useful treasure in every slot, or a whole set
//! when its bonus is worth more.

use realm_core::{Artifact, ArtifactId, ArtifactSetId, Bonus, Equipment, HeroId, Place, Slot};
use realm_game::GameSession;

/// At most this many sets are weighed against each other.
const SETS_WEIGHED: usize = 6;

/// What a bonus is worth to a computer hero.
fn worth(b: Bonus) -> i64 {
    10 * i64::from(b.might + b.ward) + 8 * i64::from(b.arcana) + 6 * i64::from(b.lore)
        + i64::from(b.movement / 25) + b.gold / 40 + 7 * i64::from(b.morale) + 6 * i64::from(b.luck)
}

/// Where among `gear` the treasure `id` is.
pub(crate) fn place_of(gear: &Equipment, id: &ArtifactId) -> Option<Place> {
    let worn = gear.worn_items().find(|(_, a)| &a.id == id).map(|(slot, _)| Place::Worn(slot));
    worn.or_else(|| gear.pack().iter().position(|a| &a.id == id).map(Place::Pack))
}

/// The sets the hero carries every piece of.
fn whole_sets(gear: &Equipment) -> Vec<ArtifactSetId> {
    let mut sets: Vec<ArtifactSetId> = Vec::new();
    for set in gear.carried().filter_map(|a| a.set.as_ref()) {
        let held = gear.carried().filter(|a| a.set.as_ref().is_some_and(|o| o.id == set.id)).count();
        if held >= usize::from(set.pieces) && !sets.contains(&set.id) {
            sets.push(set.id.clone());
        }
    }
    sets.truncate(SETS_WEIGHED);
    sets
}

/// The best outfit that wears every set in `forced`: their pieces first, then the most
/// useful treasure for each slot left. `None` when the forced sets want the same slot.
fn outfit(items: &[&Artifact], forced: &[&ArtifactSetId]) -> Option<Equipment> {
    let in_forced = |a: &Artifact| a.set.as_ref().is_some_and(|s| forced.contains(&&s.id));
    let mut ranked = items.to_vec();
    // Stable: among equals the one already worn (listed first) stays.
    ranked.sort_by_key(|a| (!in_forced(a), -worth(a.bonus)));
    let mut worn = Equipment::default();
    for item in ranked {
        if worn.free_slot(item.slot).is_some() {
            // A free slot and distinct ids: it cannot be refused.
            let _ = worn.receive(item.clone());
        } else if in_forced(item) {
            return None;
        }
    }
    Some(worn)
}

/// What the hero had best wear, of all it carries.
fn best_outfit(gear: &Equipment) -> Equipment {
    let items: Vec<&Artifact> = gear.carried().collect();
    let sets = whole_sets(gear);
    let mut best = outfit(&items, &[]).unwrap_or_default();
    for mask in 1..(1u32 << sets.len()) {
        let forced: Vec<&ArtifactSetId> = sets.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, s)| s).collect();
        if let Some(tried) = outfit(&items, &forced) {
            if worth(tried.bonus()) > worth(best.bonus()) {
                best = tried;
            }
        }
    }
    best
}

/// Puts `hero` into its best outfit.
fn dress(session: &mut GameSession, hero: HeroId) {
    let Some(gear) = session.world.hero(hero).map(|h| h.gear.clone()) else { return };
    let wanted: Vec<(ArtifactId, Slot)> = best_outfit(&gear).worn_items().map(|(s, a)| (a.id.clone(), s)).collect();
    for (id, planned) in &wanted {
        let Some(gear) = session.world.hero(hero).map(|h| &h.gear) else { return };
        let Some(from @ Place::Pack(_)) = place_of(gear, id) else { continue };
        // An empty slot of the right kind, else one whose occupant is not wanted.
        let unwanted = |s: &Slot| gear.worn(*s).is_none_or(|a| wanted.iter().all(|(w, _)| w != &a.id));
        let fits = Slot::ALL.into_iter().filter(|s| s.kind() == planned.kind());
        let slot = gear.free_slot(planned.kind()).or_else(|| fits.into_iter().find(unwanted));
        if let Some(slot) = slot {
            // Refused only during a battle, when nobody changes.
            let _ = session.move_gear(hero, from, hero, Place::Worn(slot));
        }
    }
}

/// Dresses every hero of the current player.
pub(crate) fn dress_all(session: &mut GameSession) {
    let player = session.world.current_player;
    let heroes: Vec<HeroId> = session.world.heroes.iter().filter(|h| h.owner == player).map(|h| h.id).collect();
    for hero in heroes {
        dress(session, hero);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::{ArtifactId, Slot};

    /// The first computer hero carrying `ids`, received in that order.
    fn carrying(ids: &[&str]) -> (GameSession, HeroId) {
        let mut s = two_computers();
        let me = s.world.current_player;
        let hero = s.world.heroes.iter().find(|h| h.owner == me).map(|h| h.id).unwrap();
        for id in ids {
            let item = s.content.item(&ArtifactId::new(*id)).unwrap();
            s.world.hero_mut(hero).unwrap().gear.receive(item).unwrap();
        }
        (s, hero)
    }

    fn wears(s: &GameSession, hero: HeroId) -> Vec<String> {
        let mut ids: Vec<String> = s.world.hero(hero).unwrap().gear.worn_items().map(|(_, a)| a.id.to_string()).collect();
        ids.sort();
        ids
    }

    #[test]
    fn the_better_item_takes_each_slot() {
        let (mut s, hero) = carrying(&["tin_gorget", "tidecallers_conch", "whetted_spur", "sevenleague_saddle"]);
        dress_all(&mut s);
        assert_eq!(wears(&s, hero), ["sevenleague_saddle", "tidecallers_conch"]);
        assert_eq!(s.world.hero(hero).unwrap().gear.len(), 4, "nothing is thrown away");
    }

    #[test]
    fn both_hands_get_the_two_best_rings() {
        let (mut s, hero) = carrying(&["heronbone_ring", "gamblers_knot", "ember_signet", "eelsilver_band"]);
        dress_all(&mut s);
        assert_eq!(wears(&s, hero), ["eelsilver_band", "ember_signet"]);
        let gear = &s.world.hero(hero).unwrap().gear;
        assert!(gear.worn(Slot::LeftRing).is_some() && gear.worn(Slot::RightRing).is_some());
    }

    #[test]
    fn a_whole_set_beats_single_pieces_when_it_is_worth_more() {
        let (mut s, hero) = carrying(&["tidecallers_conch", "heronbone_ring", "eelsilver_band", "millpond_pendant"]);
        dress_all(&mut s);
        assert_eq!(wears(&s, hero), ["eelsilver_band", "heronbone_ring", "millpond_pendant"]);
    }

    #[test]
    fn a_weak_set_gives_way_to_great_treasures() {
        let (mut s, hero) = carrying(&[
            "watchfire_helm", "signal_hatchet", "nightwatch_mantle",
            "crown_of_cinders", "drowned_reeves_sabre", "owl_feather_cloak",
        ]);
        dress_all(&mut s);
        let worn = wears(&s, hero);
        assert!(worn.contains(&"crown_of_cinders".into()) && worn.contains(&"drowned_reeves_sabre".into()), "{worn:?}");
    }
}
