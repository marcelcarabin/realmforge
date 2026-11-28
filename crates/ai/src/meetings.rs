//! Heroes that meet on the map hand their troops and treasures to the army's carrier.

use crate::gear::place_of;
use crate::strength::stack_strength;
use crate::targets::main_hero;
use realm_core::{HeroId, ARMY_SLOTS};
use realm_game::{adjacent, GameSession};

/// Every hero of the current player standing next to the main hero gives it all but its
/// weakest stack, and its treasures, as far as there is room.
pub(crate) fn pool_with_main(session: &mut GameSession) {
    let player = session.world.current_player;
    let Some(main) = main_hero(session, player) else { return };
    let Some(at) = session.world.hero(main).map(|h| h.position) else { return };
    let helpers: Vec<HeroId> = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player && h.id != main && adjacent(h.position, at))
        .map(|h| h.id)
        .collect();
    for helper in helpers {
        hand_over(session, helper, main);
    }
}

/// Moves `from`'s stacks, strongest first, into `to`, keeping `from`'s weakest one.
fn hand_over(session: &mut GameSession, from: HeroId, to: HeroId) {
    let Some(giver) = session.world.hero(from) else { return };
    let mut slots: Vec<(u64, usize)> = giver
        .army
        .slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.as_ref().map(|s| (stack_strength(&session.content, &s.unit, s.count), i)))
        .collect();
    slots.sort_unstable_by(|a, b| b.cmp(a));
    slots.pop();
    for (_, slot) in slots {
        let (Some(giver), Some(taker)) = (session.world.hero(from), session.world.hero(to)) else { return };
        let Some(unit) = giver.army.slots[slot].as_ref().map(|s| s.unit.clone()) else { continue };
        let target = (0..ARMY_SLOTS)
            .find(|&i| taker.army.slots[i].as_ref().is_some_and(|s| s.unit == unit))
            .or_else(|| (0..ARMY_SLOTS).find(|&i| taker.army.slots[i].is_none()));
        if let Some(target) = target {
            let _ = session.swap_stack(from, slot, to, target);
        }
    }
    let carried: Vec<_> = session.world.hero(from).map_or_else(Vec::new, |h| h.gear.carried().map(|a| a.id.clone()).collect());
    for id in carried {
        // Full packs or a duplicate refuse, and the treasure stays.
        if let Some(place) = session.world.hero(from).and_then(|h| place_of(&h.gear, &id)) {
            let _ = session.give_gear(from, place, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::{Army, Stack, UnitId};

    #[test]
    fn a_helper_beside_the_main_hero_hands_over_all_but_one_stack() {
        let mut s = two_computers();
        let me = s.world.current_player;
        let main = main_hero(&s, me).unwrap();
        let at = s.world.hero(main).unwrap().position;
        let spot = at
            .neighbors()
            .into_iter()
            .find(|t| s.world.map.passable(*t) && s.world.hero_at(*t).is_none() && !s.world.objects.contains_key(t))
            .unwrap();
        let faction = s.current_player().faction.clone();
        let helper = s.spawn_hero(me, &faction, spot, false).unwrap();
        let units: Vec<UnitId> = s.content.units_of(&faction).map(|u| u.id.clone()).collect();
        let mut army = Army::default();
        army.slots[0] = Some(Stack { unit: units[0].clone(), count: 3 });
        army.slots[1] = Some(Stack { unit: units[1].clone(), count: 1 });
        army.slots[2] = Some(Stack { unit: units[2].clone(), count: 1 });
        s.world.hero_mut(helper).unwrap().army = army;
        let before: u32 = s.world.hero(main).unwrap().army.stacks().map(|st| st.count).sum();
        pool_with_main(&mut s);
        let left: Vec<_> = s.world.hero(helper).unwrap().army.stacks().cloned().collect();
        assert_eq!(left, vec![Stack { unit: units[0].clone(), count: 3 }], "the weakest stays");
        let after: u32 = s.world.hero(main).unwrap().army.stacks().map(|st| st.count).sum();
        assert_eq!(after, before + 2);
    }
}
