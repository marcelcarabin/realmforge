//! Turns keys and clicks into battle actions. No drawing here.

use super::layout::HexLayout;
use macroquad::input::KeyCode;
use macroquad::math::Vec2;
use realm_combat::{Action, Battle, BattleStack, CastTarget, StackId};
use realm_core::{Hex, SpellDef, SpellId, SpellTarget};

/// What the human player is in the middle of choosing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    SpellList,
    ConfirmRetreat,
    Targeting(SpellId),
}

/// A request from a key or a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Wait,
    Defend,
    Spells,
    Retreat,
    AutoResolve,
    Confirm,
    Cancel,
    /// Index into the active side's spell list.
    PickSpell(usize),
}

/// What a command leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Act(Action),
    Enter(Mode),
    AutoResolve,
    Nothing,
}

/// Number keys, in spell list order.
const DIGITS: [KeyCode; 9] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];

/// The command bound to a key.
pub fn key_command(key: KeyCode) -> Option<Command> {
    Some(match key {
        KeyCode::W => Command::Wait,
        KeyCode::D => Command::Defend,
        KeyCode::C => Command::Spells,
        KeyCode::R => Command::Retreat,
        KeyCode::A => Command::AutoResolve,
        KeyCode::Enter | KeyCode::Y => Command::Confirm,
        KeyCode::Escape | KeyCode::N => Command::Cancel,
        _ => Command::PickSpell(DIGITS.iter().position(|&d| d == key)?),
    })
}

/// Resolves a command. `legal` is `battle.legal_actions()`.
pub fn command_step(battle: &Battle, legal: &[Action], mode: &Mode, command: Command) -> Step {
    let act = |action: Action| {
        if legal.contains(&action) {
            Step::Act(action)
        } else {
            Step::Nothing
        }
    };
    if *mode == Mode::ConfirmRetreat {
        return match command {
            Command::Confirm => act(Action::Retreat),
            Command::Cancel => Step::Enter(Mode::Normal),
            _ => Step::Nothing,
        };
    }
    match command {
        Command::Wait => act(Action::Wait),
        Command::Defend => act(Action::Defend),
        Command::Retreat if legal.contains(&Action::Retreat) => Step::Enter(Mode::ConfirmRetreat),
        Command::Spells if *mode == Mode::SpellList => Step::Enter(Mode::Normal),
        Command::Spells if !active_spells(battle).is_empty() => Step::Enter(Mode::SpellList),
        Command::PickSpell(index) if *mode == Mode::SpellList => pick_spell(battle, legal, index),
        Command::Cancel if *mode != Mode::Normal => Step::Enter(Mode::Normal),
        Command::AutoResolve => Step::AutoResolve,
        _ => Step::Nothing,
    }
}

/// The spells of the hero whose stack is to act.
pub fn active_spells(battle: &Battle) -> &[SpellDef] {
    battle
        .active()
        .and_then(|id| battle.stack(id))
        .map_or(&[], |s| battle.spells(s.side))
}

/// True if the spell can be cast on something right now.
pub fn can_cast(legal: &[Action], id: &SpellId) -> bool {
    legal
        .iter()
        .any(|a| matches!(a, Action::Cast { spell, .. } if spell == id))
}

fn pick_spell(battle: &Battle, legal: &[Action], index: usize) -> Step {
    let Some(spell) = active_spells(battle).get(index) else {
        return Step::Nothing;
    };
    if !can_cast(legal, &spell.id) {
        return Step::Nothing;
    }
    match spell.target {
        SpellTarget::AllAllies | SpellTarget::AllEnemies => Step::Act(Action::Cast {
            spell: spell.id.clone(),
            target: CastTarget::All,
        }),
        SpellTarget::Ally | SpellTarget::Enemy | SpellTarget::Hex => {
            Step::Enter(Mode::Targeting(spell.id.clone()))
        }
        // Map spells never reach a battle.
        SpellTarget::Map => Step::Nothing,
    }
}

/// The action a click at `pointer` asks for, if any. `melee` makes a shooter strike by hand.
pub fn click_action(
    battle: &Battle,
    legal: &[Action],
    mode: &Mode,
    layout: &HexLayout,
    pointer: Vec2,
    melee: bool,
) -> Option<Action> {
    let hex = layout.hex_at(pointer)?;
    match mode {
        Mode::Normal => board_action(battle, legal, layout, hex, pointer, melee),
        Mode::Targeting(spell) => cast_action(battle, legal, spell, hex),
        Mode::SpellList | Mode::ConfirmRetreat => None,
    }
}

fn board_action(
    battle: &Battle,
    legal: &[Action],
    layout: &HexLayout,
    hex: Hex,
    pointer: Vec2,
    melee: bool,
) -> Option<Action> {
    let active = battle.stack(battle.active()?)?;
    if let Some(other) = battle.stack_at(hex) {
        if other.side == active.side {
            return None;
        }
        let shot = Action::Shoot { target: other.id };
        if !melee && legal.contains(&shot) {
            return Some(shot);
        }
        return melee_action(active, legal, layout, other.id, hex, pointer);
    }
    // A standing stretch of a siege wall, or its gate: batter it.
    let wall = battle
        .siege()
        .and_then(|s| s.segment_at(hex).filter(|&i| s.segments()[i].standing()))
        // A defender may stand on its own gate.
        .filter(|_| !legal.contains(&Action::Move(hex)));
    if let Some(wall) = wall {
        return strike_from(active, legal, layout, hex, pointer, |a| match a {
            Action::Batter { segment, from } if *segment == wall => Some(*from),
            _ => None,
        });
    }
    let direct = Action::Move(hex);
    if legal.contains(&direct) {
        return Some(direct);
    }
    // A two-hex creature may also be sent by clicking where its rear would end up.
    legal
        .iter()
        .find(|a| matches!(a, Action::Move(front) if active.footprint_at(*front).any(|h| h == hex)))
        .cloned()
}

/// Picks the attack whose standing place is nearest the side of the target under the pointer.
fn melee_action(
    active: &BattleStack,
    legal: &[Action],
    layout: &HexLayout,
    target: StackId,
    hovered: Hex,
    pointer: Vec2,
) -> Option<Action> {
    strike_from(active, legal, layout, hovered, pointer, |a| match a {
        Action::Attack { target: t, from } if *t == target => Some(*from),
        _ => None,
    })
}

/// Among the actions `pick` accepts (giving where each strikes from), the one whose standing
/// place is nearest the side of the hovered hex under the pointer.
fn strike_from(
    active: &BattleStack,
    legal: &[Action],
    layout: &HexLayout,
    hovered: Hex,
    pointer: Vec2,
    pick: impl Fn(&Action) -> Option<Hex>,
) -> Option<Action> {
    let distance = |hex: Hex| layout.center(hex).distance_squared(pointer);
    // Lower is better: touching the hovered hex, then how close the touching hex is to the
    // pointer, then how close the front is.
    let score = |from: Hex| {
        let touching = active
            .footprint_at(from)
            .filter(|h| h.distance(hovered) == 1)
            .map(distance)
            .min_by(f32::total_cmp);
        let nearest = active
            .footprint_at(from)
            .map(distance)
            .fold(f32::MAX, f32::min);
        (
            touching.is_none(),
            touching.unwrap_or(nearest),
            distance(from),
        )
    };
    legal
        .iter()
        .filter_map(|a| pick(a).map(|from| (score(from), a)))
        .min_by(|(a, _), (b, _)| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        })
        .map(|(_, a)| a.clone())
}

fn cast_action(battle: &Battle, legal: &[Action], id: &SpellId, hex: Hex) -> Option<Action> {
    let spell = active_spells(battle).iter().find(|s| &s.id == id)?;
    let target = match spell.target {
        SpellTarget::Ally | SpellTarget::Enemy => CastTarget::Stack(battle.stack_at(hex)?.id),
        SpellTarget::Hex => CastTarget::Hex(hex),
        SpellTarget::AllAllies | SpellTarget::AllEnemies => CastTarget::All,
        SpellTarget::Map => return None,
    };
    Some(Action::Cast {
        spell: id.clone(),
        target,
    })
    .filter(|a| legal.contains(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::testkit::*;
    use macroquad::math::{vec2, Rect};
    use realm_combat::Side;
    use realm_core::Ability;

    fn layout() -> HexLayout {
        HexLayout::fit(Rect::new(0.0, 0.0, 1400.0, 700.0))
    }

    fn click(b: &Battle, mode: &Mode, pointer: Vec2, melee: bool) -> Option<Action> {
        click_action(b, &b.legal_actions(), mode, &layout(), pointer, melee)
    }

    /// A point inside `hex`, leaning towards its neighbour `side`.
    fn leaning(hex: Hex, side: Hex) -> Vec2 {
        let l = layout();
        l.center(hex).lerp(l.center(side), 0.35)
    }

    /// A defender in the middle of the field and an attacker (id 0) to move.
    fn duel(attacker_abilities: &[Ability]) -> (Battle, Hex) {
        let mut flyer = vec![Ability::Flying];
        flyer.extend_from_slice(attacker_abilities);
        let mut b = battle(
            &[(unit("mine", 20, &flyer), 10)],
            &[(unit("theirs", 25, &[Ability::Flying]), 10)],
            [None, None],
        );
        let target = move_to_middle(&mut b);
        assert_eq!(b.active(), Some(StackId(0)));
        (b, target)
    }

    #[test]
    fn clicking_a_reachable_hex_moves_there() {
        let b = battle(
            &[(unit("a", 6, &[]), 5)],
            &[(unit("d", 3, &[]), 5)],
            [None, None],
        );
        let to = b.reachable(StackId(0))[0];
        let got = click(&b, &Mode::Normal, layout().center(to), false);
        assert_eq!(got, Some(Action::Move(to)));
    }

    #[test]
    fn clicking_a_siege_wall_in_reach_batters_it() {
        use realm_combat::field::from_offset;
        let b = battle(
            &[(unit("a", 20, &[Ability::Flying]), 5)],
            &[(unit("d", 3, &[]), 5)],
            [None, None],
        )
        .with_siege(1);
        let wall_hex = from_offset(realm_combat::WALL_COLUMN, 4);
        let wall = b.siege().unwrap().segment_at(wall_hex).unwrap();
        let outside = from_offset(realm_combat::WALL_COLUMN - 1, 4);
        let got = click(&b, &Mode::Normal, leaning(wall_hex, outside), false);
        assert!(
            matches!(got, Some(Action::Batter { segment, from }) if segment == wall && from == outside),
            "{got:?}"
        );
        // The defender has no business battering its own wall.
        let mut b = b;
        b.apply(Action::Defend).expect("pass");
        assert_eq!(click(&b, &Mode::Normal, layout().center(wall_hex), false), None);
    }

    #[test]
    fn clicking_out_of_reach_or_off_the_field_does_nothing() {
        let b = battle(
            &[(unit("a", 2, &[]), 5)],
            &[(unit("d", 1, &[]), 5)],
            [None, None],
        );
        let far = realm_combat::field::from_offset(10, 5);
        assert_eq!(click(&b, &Mode::Normal, layout().center(far), false), None);
        assert_eq!(click(&b, &Mode::Normal, vec2(-40.0, -40.0), false), None);
    }

    #[test]
    fn the_side_of_the_enemy_hex_picks_where_to_attack_from() {
        let (b, target) = duel(&[]);
        for from in target.neighbors() {
            let got = click(&b, &Mode::Normal, leaning(target, from), false);
            assert_eq!(
                got,
                Some(Action::Attack {
                    target: StackId(1),
                    from
                })
            );
        }
    }

    #[test]
    fn a_large_attacker_can_reach_in_with_its_rear_hex() {
        let (b, target) = duel(&[Ability::Large]);
        let mine = b.stack(StackId(0)).expect("stack");
        for side in target.neighbors() {
            let got = click(&b, &Mode::Normal, leaning(target, side), false);
            let Some(Action::Attack { from, .. }) = got else {
                panic!("no attack towards {side:?}: {got:?}");
            };
            assert!(
                mine.footprint_at(from).any(|h| h == side),
                "standing at {from:?} does not cover {side:?}"
            );
        }
    }

    #[test]
    fn shooters_shoot_unless_told_to_strike() {
        let (b, target) = duel(&[Ability::Ranged]);
        let side = target.neighbors()[3];
        let point = leaning(target, side);
        assert_eq!(
            click(&b, &Mode::Normal, point, false),
            Some(Action::Shoot { target: StackId(1) })
        );
        assert_eq!(
            click(&b, &Mode::Normal, point, true),
            Some(Action::Attack {
                target: StackId(1),
                from: side
            })
        );
    }

    #[test]
    fn clicking_where_a_large_stacks_rear_would_land_moves_it() {
        let b = battle(
            &[(unit("a", 4, &[Ability::Large]), 5)],
            &[(unit("d", 1, &[]), 5)],
            [None, None],
        );
        let fronts = b.reachable(StackId(0));
        let (front, rear) = fronts
            .iter()
            .map(|f| (*f, Hex::new(f.q - 1, f.r)))
            .find(|(_, rear)| !fronts.contains(rear) && b.stack_at(*rear).is_none())
            .expect("a rear-only hex");
        let got = click(&b, &Mode::Normal, layout().center(rear), false);
        assert_eq!(got, Some(Action::Move(front)));
    }

    fn caster() -> Battle {
        let spells = vec![
            spell("bolt", SpellTarget::Enemy, 2),
            spell("cheer", SpellTarget::AllAllies, 2),
            spell("burst", SpellTarget::Hex, 2),
            spell("costly", SpellTarget::Enemy, 99),
        ];
        battle(
            &[(unit("a", 6, &[]), 5)],
            &[(unit("d", 3, &[]), 5)],
            [Some(hero(spells)), None],
        )
    }

    fn step(b: &Battle, mode: &Mode, command: Command) -> Step {
        command_step(b, &b.legal_actions(), mode, command)
    }

    #[test]
    fn keys_map_to_commands() {
        for (key, command) in [
            (KeyCode::W, Command::Wait),
            (KeyCode::D, Command::Defend),
            (KeyCode::C, Command::Spells),
            (KeyCode::R, Command::Retreat),
            (KeyCode::A, Command::AutoResolve),
            (KeyCode::Enter, Command::Confirm),
            (KeyCode::Escape, Command::Cancel),
            (KeyCode::Key1, Command::PickSpell(0)),
            (KeyCode::Key9, Command::PickSpell(8)),
        ] {
            assert_eq!(key_command(key), Some(command), "{key:?}");
        }
        assert_eq!(key_command(KeyCode::Z), None);
    }

    #[test]
    fn wait_is_only_offered_once() {
        let mut b = caster();
        assert_eq!(
            step(&b, &Mode::Normal, Command::Wait),
            Step::Act(Action::Wait)
        );
        assert_eq!(
            step(&b, &Mode::Normal, Command::Defend),
            Step::Act(Action::Defend)
        );
        b.apply(Action::Wait).expect("wait");
        b.apply(Action::Defend).expect("defender defends");
        assert_eq!(b.active(), Some(StackId(0)));
        assert_eq!(step(&b, &Mode::Normal, Command::Wait), Step::Nothing);
    }

    #[test]
    fn retreat_needs_confirmation_and_a_hero() {
        let mut b = caster();
        assert_eq!(
            step(&b, &Mode::Normal, Command::Retreat),
            Step::Enter(Mode::ConfirmRetreat)
        );
        assert_eq!(step(&b, &Mode::Normal, Command::Confirm), Step::Nothing);
        assert_eq!(
            step(&b, &Mode::ConfirmRetreat, Command::Defend),
            Step::Nothing
        );
        assert_eq!(
            step(&b, &Mode::ConfirmRetreat, Command::Cancel),
            Step::Enter(Mode::Normal)
        );
        assert_eq!(
            step(&b, &Mode::ConfirmRetreat, Command::Confirm),
            Step::Act(Action::Retreat)
        );
        b.apply(Action::Defend).expect("pass the turn");
        assert_eq!(
            b.stack(b.active().expect("active")).map(|s| s.side),
            Some(Side::Defender)
        );
        assert_eq!(step(&b, &Mode::Normal, Command::Retreat), Step::Nothing);
        assert_eq!(step(&b, &Mode::Normal, Command::Spells), Step::Nothing);
    }

    #[test]
    fn picking_a_spell_aims_it_or_casts_it_at_once() {
        let b = caster();
        let list = Mode::SpellList;
        assert_eq!(
            step(&b, &Mode::Normal, Command::Spells),
            Step::Enter(Mode::SpellList)
        );
        assert_eq!(
            step(&b, &Mode::Normal, Command::PickSpell(0)),
            Step::Nothing
        );
        assert_eq!(
            step(&b, &list, Command::PickSpell(0)),
            Step::Enter(Mode::Targeting(SpellId::new("bolt")))
        );
        assert_eq!(
            step(&b, &list, Command::PickSpell(1)),
            Step::Act(Action::Cast {
                spell: SpellId::new("cheer"),
                target: CastTarget::All
            })
        );
        assert_eq!(
            step(&b, &list, Command::PickSpell(3)),
            Step::Nothing,
            "too expensive"
        );
        assert_eq!(
            step(&b, &list, Command::PickSpell(7)),
            Step::Nothing,
            "no such spell"
        );
        assert_eq!(step(&b, &list, Command::AutoResolve), Step::AutoResolve);
    }

    #[test]
    fn targeted_spells_cast_on_what_is_clicked() {
        let b = caster();
        let enemy = b.stack(StackId(1)).expect("stack").position;
        let own = b.stack(StackId(0)).expect("stack").position;
        let bolt = Mode::Targeting(SpellId::new("bolt"));
        assert_eq!(
            click(&b, &bolt, layout().center(enemy), false),
            Some(Action::Cast {
                spell: SpellId::new("bolt"),
                target: CastTarget::Stack(StackId(1)),
            })
        );
        assert_eq!(click(&b, &bolt, layout().center(own), false), None);
        let burst = Mode::Targeting(SpellId::new("burst"));
        let beside = enemy.neighbors()[3];
        assert_eq!(
            click(&b, &burst, layout().center(beside), false),
            Some(Action::Cast {
                spell: SpellId::new("burst"),
                target: CastTarget::Hex(beside)
            })
        );
    }

    #[test]
    fn clicks_are_ignored_while_a_dialog_is_open() {
        let b = caster();
        let to = layout().center(b.reachable(StackId(0))[0]);
        assert_eq!(click(&b, &Mode::SpellList, to, false), None);
        assert_eq!(click(&b, &Mode::ConfirmRetreat, to, false), None);
    }
}
