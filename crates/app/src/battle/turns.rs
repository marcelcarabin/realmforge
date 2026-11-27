//! Who acts next, for the turn-order strip.

use realm_combat::{Action, Battle, BattleEvent, StackId};

/// One entry of the turn-order strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Turn(StackId),
    /// The turns after this belong to the given round.
    Round(u32),
}

/// The next `turns` turns, the active stack first, with a marker wherever a new round starts.
///
/// The rules keep their queue private, so this plays a copy of the battle forward with every
/// stack defending, which changes nothing about who comes next.
pub fn upcoming(battle: &Battle, turns: usize) -> Vec<Slot> {
    let mut ahead = battle.clone();
    let mut slots = Vec::new();
    let mut found = 0;
    while found < turns {
        let Some(id) = ahead.active() else {
            break;
        };
        slots.push(Slot::Turn(id));
        found += 1;
        if found == turns {
            break;
        }
        let Ok(events) = ahead.apply(Action::Defend) else {
            break;
        };
        for event in events {
            if let BattleEvent::RoundStarted { round } = event {
                slots.push(Slot::Round(round));
            }
        }
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::testkit::*;

    fn setup() -> Battle {
        battle(
            &[(unit("fast", 9, &[]), 5), (unit("slow", 2, &[]), 5)],
            &[(unit("middle", 5, &[]), 5)],
            [None, None],
        )
    }

    #[test]
    fn the_active_stack_leads_and_rounds_are_marked() {
        use Slot::{Round, Turn};
        let [fast, slow, middle] = [0, 1, 2].map(|i| Turn(StackId(i)));
        assert_eq!(
            upcoming(&setup(), 5),
            [fast, middle, slow, Round(2), fast, middle]
        );
    }

    #[test]
    fn a_waiting_stack_moves_to_the_end_of_the_round() {
        let mut b = setup();
        b.apply(Action::Wait).expect("wait");
        let ids: Vec<Slot> = upcoming(&b, 3);
        assert_eq!(ids, [2, 1, 0].map(|i| Slot::Turn(StackId(i))));
    }

    #[test]
    fn looking_ahead_leaves_the_battle_alone() {
        let b = setup();
        let before = b.active();
        upcoming(&b, 12);
        assert_eq!((b.active(), b.round()), (before, 1));
    }

    #[test]
    fn a_finished_battle_has_no_turns() {
        let mut b = battle(
            &[(unit("a", 5, &[]), 1)],
            &[(unit("b", 4, &[]), 1)],
            [Some(hero(Vec::new())), None],
        );
        b.apply(Action::Retreat).expect("retreat");
        assert_eq!(upcoming(&b, 5), []);
    }
}
