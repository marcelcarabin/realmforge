//! Which buttons are on screen and where. Drawing and clicking share these lists.

use super::input::{active_spells, can_cast, command_step, Command, Mode, Step};
use super::layout::ScreenLayout;
use macroquad::math::{Rect, Vec2};
use realm_combat::{Action, Battle};

#[derive(Clone, Debug)]
pub struct Button {
    pub rect: Rect,
    pub label: String,
    /// A second, smaller line; may be empty.
    pub detail: String,
    pub command: Command,
    pub enabled: bool,
}

/// A box drawn over the field that takes all clicks while open.
#[derive(Clone, Debug)]
pub struct Dialog {
    pub rect: Rect,
    pub title: String,
    pub buttons: Vec<Button>,
}

const COMMANDS: [(Command, &str, &str); 5] = [
    (Command::Wait, "Wait", "W"),
    (Command::Defend, "Defend", "D"),
    (Command::Spells, "Cast Spell", "C"),
    (Command::Retreat, "Retreat", "R"),
    (Command::AutoResolve, "Auto-resolve", "A"),
];

/// The command row. `human` is false while the computer plays.
pub fn action_buttons(
    screen: &ScreenLayout,
    battle: &Battle,
    legal: &[Action],
    human: bool,
) -> Vec<Button> {
    let u = screen.unit;
    let area = screen.actions;
    let gap = 8.0 * u;
    let width = (area.w - gap * (COMMANDS.len() + 1) as f32) / COMMANDS.len() as f32;
    COMMANDS
        .iter()
        .enumerate()
        .map(|(i, &(command, label, key))| Button {
            rect: Rect::new(
                area.x + gap + i as f32 * (width + gap),
                area.y + gap,
                width,
                44.0 * u,
            ),
            label: label.to_owned(),
            detail: format!("[{key}]"),
            command,
            enabled: battle.outcome().is_none()
                && (command == Command::AutoResolve
                    || (human
                        && command_step(battle, legal, &Mode::Normal, command) != Step::Nothing)),
        })
        .collect()
}

/// A row of the spell list. Only the first nine have a number key.
fn spell_label(index: usize, name: &str, focus: i32) -> String {
    let number = if index < 9 { format!("{}. ", index + 1) } else { String::new() };
    format!("{number}{name}  ({focus} focus)")
}

/// A dialog of full-width rows centred over the field.
fn column(
    screen: &ScreenLayout,
    title: &str,
    rows: Vec<(Command, String, String, bool)>,
) -> Dialog {
    let u = screen.unit;
    let (width, row, gap) = (560.0 * u, 46.0 * u, 8.0 * u);
    let height = 60.0 * u + rows.len() as f32 * (row + gap) + gap;
    let field = screen.hex.origin + screen.hex.size() * 0.5;
    let rect = Rect::new(
        field.x - width * 0.5,
        (field.y - height * 0.5).max(screen.header.bottom()),
        width,
        height,
    );
    let buttons = rows
        .into_iter()
        .enumerate()
        .map(|(i, (command, label, detail, enabled))| Button {
            rect: Rect::new(
                rect.x + gap * 2.0,
                rect.y + 60.0 * u + i as f32 * (row + gap),
                width - gap * 4.0,
                row,
            ),
            label,
            detail,
            command,
            enabled,
        })
        .collect();
    Dialog {
        rect,
        title: title.to_owned(),
        buttons,
    }
}

/// The dialog a mode opens, if any.
pub fn dialog(
    screen: &ScreenLayout,
    battle: &Battle,
    legal: &[Action],
    mode: &Mode,
) -> Option<Dialog> {
    let cancel = (
        Command::Cancel,
        "Cancel".to_owned(),
        "[Esc]".to_owned(),
        true,
    );
    match mode {
        Mode::SpellList => {
            let mut rows: Vec<_> = active_spells(battle)
                .iter()
                .enumerate()
                .map(|(i, spell)| {
                    (
                        Command::PickSpell(i),
                        spell_label(i, &spell.name, spell.focus_cost),
                        spell.description.clone(),
                        can_cast(legal, &spell.id),
                    )
                })
                .collect();
            rows.push(cancel);
            let focus = battle
                .active()
                .and_then(|id| battle.stack(id))
                .and_then(|s| battle.focus(s.side))
                .unwrap_or(0);
            Some(column(screen, &format!("Spells  (focus {focus})"), rows))
        }
        Mode::ConfirmRetreat => Some(column(
            screen,
            "Retreat and give up this battle?",
            vec![
                (
                    Command::Confirm,
                    "Retreat".to_owned(),
                    "[Enter]".to_owned(),
                    legal.contains(&Action::Retreat),
                ),
                cancel,
            ],
        )),
        Mode::Normal | Mode::Targeting(_) => None,
    }
}

/// The single button that closes a result or report box.
pub fn continue_dialog(screen: &ScreenLayout, title: &str, body_height: f32) -> Dialog {
    let u = screen.unit;
    let width = 640.0 * u;
    let height = body_height + 134.0 * u;
    let size = screen.size;
    let rect = Rect::new(
        (size.x - width) * 0.5,
        ((size.y - height) * 0.5).max(0.0),
        width,
        height,
    );
    Dialog {
        rect,
        title: title.to_owned(),
        buttons: vec![Button {
            rect: Rect::new(
                rect.x + width * 0.5 - 100.0 * u,
                rect.bottom() - 64.0 * u,
                200.0 * u,
                44.0 * u,
            ),
            label: "Continue".to_owned(),
            detail: "[Enter]".to_owned(),
            command: Command::Confirm,
            enabled: true,
        }],
    }
}

/// The command of the enabled button under `point`.
pub fn command_at(buttons: &[Button], point: Vec2) -> Option<Command> {
    buttons
        .iter()
        .find(|b| b.enabled && b.rect.contains(point))
        .map(|b| b.command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::testkit::*;
    use realm_core::SpellTarget;

    fn setup() -> (ScreenLayout, Battle) {
        let spells = vec![
            spell("Zap", SpellTarget::Enemy, 2),
            spell("Doom", SpellTarget::Enemy, 99),
        ];
        let b = battle(
            &[(unit("Imp", 6, &[]), 10)],
            &[(unit("Toad", 3, &[]), 4)],
            [Some(hero(spells)), None],
        );
        (ScreenLayout::new(1440.0, 900.0), b)
    }

    fn enabled(buttons: &[Button]) -> Vec<Command> {
        buttons
            .iter()
            .filter(|b| b.enabled)
            .map(|b| b.command)
            .collect()
    }

    #[test]
    fn clicking_each_command_button_gives_its_command() {
        let (screen, b) = setup();
        let buttons = action_buttons(&screen, &b, &b.legal_actions(), true);
        use Command::*;
        assert_eq!(
            enabled(&buttons),
            [Wait, Defend, Spells, Retreat, AutoResolve]
        );
        for button in &buttons {
            assert_eq!(
                command_at(&buttons, button.rect.center()),
                Some(button.command)
            );
            assert!(
                screen.actions.contains(button.rect.point()),
                "{}",
                button.label
            );
            assert!(
                button.rect.right() <= screen.actions.right(),
                "{}",
                button.label
            );
        }
    }

    #[test]
    fn only_auto_resolve_works_during_the_computers_turn() {
        let (screen, b) = setup();
        let buttons = action_buttons(&screen, &b, &b.legal_actions(), false);
        assert_eq!(enabled(&buttons), [Command::AutoResolve]);
        assert_eq!(command_at(&buttons, buttons[0].rect.center()), None);
    }

    #[test]
    fn no_command_works_once_the_battle_is_over() {
        let (screen, mut b) = setup();
        b.apply(Action::Retreat).expect("retreat");
        let buttons = action_buttons(&screen, &b, &b.legal_actions(), false);
        assert_eq!(enabled(&buttons), []);
    }

    #[test]
    fn a_full_spellbook_stays_on_screen_and_numbers_only_what_has_a_key() {
        assert_eq!(spell_label(0, "Zap", 5), "1. Zap  (5 focus)");
        assert_eq!(spell_label(8, "Zap", 5), "9. Zap  (5 focus)");
        assert_eq!(spell_label(9, "Zap", 5), "Zap  (5 focus)");
        // Every spell there is, and the cancel row.
        let rows = vec![(Command::Cancel, String::new(), String::new(), true); 13];
        for (w, h) in [(1280.0, 800.0), (1440.0, 900.0), (1728.0, 1000.0)] {
            let screen = ScreenLayout::new(w, h);
            let dialog = column(&screen, "Spells", rows.clone());
            assert!(dialog.rect.y >= 0.0 && dialog.rect.bottom() <= h, "{w}x{h}: {:?}", dialog.rect);
        }
    }

    #[test]
    fn the_spell_list_shows_costs_and_greys_out_what_cannot_be_cast() {
        let (screen, b) = setup();
        let open = dialog(&screen, &b, &b.legal_actions(), &Mode::SpellList).expect("dialog");
        assert_eq!(
            enabled(&open.buttons),
            [Command::PickSpell(0), Command::Cancel]
        );
        assert!(open.buttons[0].label.contains("Zap"));
        assert!(open.buttons[0].label.contains("2 focus"));
        assert!(open.buttons[1].label.contains("99 focus"));
        assert!(open
            .buttons
            .iter()
            .all(|x| open.rect.contains(x.rect.center())));
    }

    #[test]
    fn retreat_asks_for_confirmation() {
        let (screen, b) = setup();
        let open = dialog(&screen, &b, &b.legal_actions(), &Mode::ConfirmRetreat).expect("dialog");
        assert_eq!(enabled(&open.buttons), [Command::Confirm, Command::Cancel]);
        assert!(dialog(&screen, &b, &b.legal_actions(), &Mode::Normal).is_none());
    }
}
