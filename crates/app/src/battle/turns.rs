//! Who acts next, for the turn-order strip.

use realm_combat::{Action, Battle, BattleEvent, StackId};

/// One entry of the turn-order strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Turn(StackId),
    /// The turns after this belong to the given round.
    Round(u32),
    /// The turns after this, up to the next round, are stacks that waited.
    Waiting,
}

/// The next `turns` turns, the active stack first, with a marker wherever a new round starts
/// and before the stacks that waited, which act last in their round.
///
/// The rules keep their queue private, so this plays a copy of the battle forward with every
/// stack defending, which changes nothing about who comes next.
pub fn upcoming(battle: &Battle, turns: usize) -> Vec<Slot> {
    let mut ahead = battle.clone();
    let mut slots = Vec::new();
    let mut found = 0;
    let mut waiters = false;
    while found < turns {
        let Some(id) = ahead.active() else {
            break;
        };
        if !waiters && ahead.stack(id).is_some_and(|s| s.waited) {
            waiters = true;
            slots.push(Slot::Waiting);
        }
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
                waiters = false;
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
        use Slot::{Round, Turn, Waiting};
        let [fast, slow, middle] = [0, 1, 2].map(|i| Turn(StackId(i)));
        assert_eq!(upcoming(&b, 4), [middle, slow, Waiting, fast, Round(2), fast]);
        // Once the waiter is up, it leads, still marked as waiting.
        b.apply(Action::Defend).expect("middle");
        b.apply(Action::Defend).expect("slow");
        assert_eq!(upcoming(&b, 2), [Waiting, fast, Round(2), fast]);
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
