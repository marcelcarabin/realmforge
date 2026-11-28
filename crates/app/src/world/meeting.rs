//! Two of the player's heroes meet: their armies and treasures side by side, to trade.
//! The rules live in [`GameSession`]; this is what a click asks of them.

use super::cards::{self, Count};
use super::gear_slot;
use super::inspect;
use super::paint;
use super::theme::player_color;
use super::widgets::{snap, Ui, BODY, HEADING, SMALL, TINY};
use crate::audio::{cue, Sfx};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_core::{HeroId, Place, Slot, PACK_SLOTS};
use realm_game::{GameError, GameSession};

/// An open meeting: the two heroes, and the stack picked up to move, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meeting {
    pub heroes: [HeroId; 2],
    /// Which side's slot was picked: `(0 or 1, slot)`.
    pub picked: Option<(usize, usize)>,
}

impl Meeting {
    pub fn new(a: HeroId, b: HeroId) -> Self {
        Self { heroes: [a, b], picked: None }
    }
}

/// What a click on a slot asks for, worked out without the screen so it can be tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Pick(usize, usize),
    Drop,
    /// The picked stack, all of it, to `(side, slot)`; `half` moves half of it.
    Stack { from: (usize, usize), to: (usize, usize), half: bool },
}

/// The boxes of one side's treasures: a row of the nine slots, then the backpack.
fn treasure_boxes(ui: &Ui, x: f32, top: f32, width: f32) -> Vec<(Place, Rect)> {
    let row = |i: usize, n: usize, y: f32, side: f32| {
        let gap = ((width - side * n as f32) / (n - 1) as f32).min(8.0);
        ui.rect(x + i as f32 * (side + gap), top + y, side, side)
    };
    let worn = Slot::ALL.into_iter().enumerate().map(|(i, s)| (Place::Worn(s), row(i, Slot::ALL.len(), 468.0, 45.0)));
    let pack = (0..PACK_SLOTS).map(|i| (Place::Pack(i), row(i, PACK_SLOTS, 558.0, 33.0)));
    worn.chain(pack).collect()
}

/// A click on `slot` of `side`, which holds a stack when `occupied`.
pub fn click(picked: Option<(usize, usize)>, side: usize, slot: usize, occupied: bool, half: bool) -> Option<Move> {
    match picked {
        Some(from) if from == (side, slot) => Some(Move::Drop),
        Some(from) => Some(Move::Stack { from, to: (side, slot), half }),
        None if occupied => Some(Move::Pick(side, slot)),
        None => None,
    }
}

/// Carries out `m`. Returns the refusal, if any.
pub fn apply(session: &mut GameSession, meeting: &mut Meeting, m: Move) -> Result<(), GameError> {
    match m {
        Move::Pick(side, slot) => meeting.picked = Some((side, slot)),
        Move::Drop => meeting.picked = None,
        Move::Stack { from, to, half } => {
            meeting.picked = None;
            let (a, b) = (meeting.heroes[from.0], meeting.heroes[to.0]);
            let count = session.world.hero(a).and_then(|h| h.army.slots[from.1].as_ref()).map_or(0, |s| s.count);
            if half && count > 1 {
                session.split_stack(a, from.1, b, to.1, count / 2)?;
            } else {
                session.swap_stack(a, from.1, b, to.1)?;
            }
        }
    }
    Ok(())
}

const W: f32 = 980.0;
const H: f32 = 614.0;

/// Draws the meeting over the map. Returns `Some(notice)` to show, and whether it closed.
pub fn draw(ui: &mut Ui, session: &mut GameSession, meeting: &mut Meeting) -> (bool, Option<String>) {
    let [a, b] = meeting.heroes;
    if session.meet(a, b).is_err() {
        return (true, None);
    }
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));
    let names = [session.hero_name(a), session.hero_name(b)];
    let title = ui.rect(left + 28.0, top + 46.0, 0.0, 0.0);
    ui.heading(&format!("{} meets {}", names[0], names[1]), title.x, title.y, HEADING, ui.s(W - 56.0));
    let hint = ui.rect(left + 28.0, top + 74.0, 0.0, 0.0);
    ui.text_fit(
        "Click a stack, then a slot: it moves, joins its kind or trades places. Shift moves half. Click a treasure to hand it over.",
        hint.x,
        hint.y,
        TINY,
        TAN,
        ui.s(W - 56.0),
    );

    let half_held = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
    let column_w = (W - 28.0 * 2.0 - 30.0) / 2.0;
    let mut wanted: Option<Move> = None;
    let mut give: Option<(usize, Place)> = None;
    let mut tip: Option<Vec<String>> = None;
    for side in 0..2 {
        let x = left + 28.0 + side as f32 * (column_w + 30.0);
        let Some(hero) = session.world.hero(meeting.heroes[side]) else { return (true, None) };
        // Face, name and specialty.
        let face = ui.rect(x, top + 96.0, 84.0, 84.0);
        paint::portrait(ui, &hero.def, face);
        style::brass_frame(face, ui.line(2.0));
        let me = session.world.current_player;
        inspect::offer(ui, ui.rect(x, top + 96.0, column_w, 100.0), || Some(cards::hero(session, hero, me)));
        let gem = vec2(face.center().x, face.y);
        draw_poly(gem.x, gem.y, 4, ui.s(7.0), 0.0, player_color(Some(hero.owner)));
        let text = ui.rect(x + 100.0, top + 126.0, 0.0, 0.0);
        ui.heading(&names[side], text.x, text.y, BODY + 2.0, ui.s(column_w - 100.0));
        let specialty = session.specialty_lines(&hero.def);
        let sub = specialty.as_ref().map_or_else(|| format!("Level {}", hero.level), |[t, ..]| format!("Level {}  -  {t}", hero.level));
        ui.text_fit(&sub, text.x, text.y + ui.s(26.0), SMALL, GOLD, ui.s(column_w - 100.0));
        if let Some([_, skill, perk]) = &specialty {
            ui.text_wrapped(&format!("{perk}. {skill}."), vec2(text.x, text.y + ui.s(48.0)), TINY, TAN, ui.s(column_w - 100.0), 2);
        }

        // The army: six slots in two rows of three.
        let heading = ui.rect(x, top + 214.0, 0.0, 0.0);
        ui.heading("Army", heading.x, heading.y, BODY, ui.s(column_w));
        let slot_w = (column_w - 2.0 * 8.0) / 3.0;
        for (slot, stack) in hero.army.slots.iter().enumerate() {
            let (col, line) = ((slot % 3) as f32, (slot / 3) as f32);
            let cell = ui.rect(x + col * (slot_w + 8.0), top + 226.0 + line * 104.0, slot_w, 98.0);
            ui.row(cell);
            let stack = stack.as_ref();
            let picked = meeting.picked == Some((side, slot));
            if picked {
                let glow = Color::new(1.0, 0.80, 0.34, 0.30);
                style::round_rect(cell, ui.s(6.0), glow, glow);
            }
            if let Some(stack) = stack {
                let picture = Rect::new(cell.x + ui.s(4.0), cell.y + ui.s(3.0), cell.w - ui.s(8.0), cell.h - ui.s(8.0));
                paint::unit(ui, &stack.unit, picture);
                count_tag(ui, cell, stack.count);
                inspect::offer(ui, cell, || session.content.unit(&stack.unit).map(|u| cards::unit(&session.content, u, Count::Exact(stack.count))));
            }
            let hovered = ui.hovered(cell);
            if hovered && (stack.is_some() || meeting.picked.is_some()) {
                style::gold_edge(cell, ui.line(1.6));
            }
            if picked {
                style::gold_edge(cell, ui.line(2.6));
            }
            if hovered {
                if let Some(stack) = stack {
                    let name = session.content.unit(&stack.unit).map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
                    tip = Some(vec![format!("{} x {name}", stack.count)]);
                }
            }
            if ui.take_click(cell) {
                wanted = click(meeting.picked, side, slot, stack.is_some(), half_held);
            }
        }

        // Treasures: what is worn above, the backpack below.
        let heading = ui.rect(x, top + 456.0, 0.0, 0.0);
        ui.heading("Treasures worn", heading.x, heading.y, BODY, ui.s(column_w));
        let heading = ui.rect(x, top + 546.0, 0.0, 0.0);
        ui.heading("Backpack", heading.x, heading.y, BODY, ui.s(column_w));
        for (place, r) in treasure_boxes(ui, x, top, column_w) {
            let item = hero.gear.get(place);
            gear_slot::paint(ui, session, item, None, r);
            if let Some(item) = item {
                inspect::offer(ui, r, || Some(cards::artifact(&session.content, &item.id, item.bonus)));
            }
            if ui.hovered(r) {
                if let Some(item) = item {
                    style::gold_edge(r, ui.line(1.6));
                    let mut lines = gear_slot::lines(session, hero, item);
                    lines.push(format!("Click to give to {}", first_name(&names[1 - side])));
                    tip = Some(lines);
                } else if let Place::Worn(slot) = place {
                    tip = Some(vec![format!("{}: nothing worn", slot.name())]);
                }
            }
            if ui.take_click(r) && item.is_some() {
                give = Some((side, place));
            }
        }
    }
    let line = ui.rect(left + W / 2.0, top + 100.0, 1.0, H - 130.0);
    draw_rectangle(line.x, line.y, ui.line(1.5), line.h, style::faded(style::BRASS, 0.5));

    let done = ui.button(ui.rect(left + W - 28.0 - 140.0, top + 22.0, 140.0, 36.0), "Done", true);
    if let Some(lines) = tip {
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }

    let mut notice = None;
    if let Some(m) = wanted {
        let moving = matches!(m, Move::Stack { .. });
        match apply(session, meeting, m) {
            Ok(()) => cue(if moving { Sfx::Recruit } else { Sfx::Click }),
            Err(e) => {
                cue(Sfx::Error);
                notice = Some(super::format::error_text(&session.content, &e));
            }
        }
    }
    if let Some((side, place)) = give {
        match session.give_gear(meeting.heroes[side], place, meeting.heroes[1 - side]) {
            Ok(()) => cue(Sfx::Gold),
            Err(e) => {
                cue(Sfx::Error);
                notice = Some(super::format::error_text(&session.content, &e));
            }
        }
    }
    let close = done || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter);
    if close {
        cue(Sfx::Page);
    }
    (close, notice)
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

/// A count on a small dark plate in the lower right corner of `slot`.
fn count_tag(ui: &Ui, slot: Rect, count: u32) {
    let text = count.to_string();
    let w = ui.width_of(&text, SMALL) + ui.s(12.0);
    let r = snap(Rect::new(slot.right() - w - ui.s(3.0), slot.bottom() - ui.s(25.0), w, ui.s(22.0)));
    let dark = Color::new(0.06, 0.035, 0.025, 0.90);
    style::round_rect(r, ui.s(6.0), dark, dark);
    style::round_ring(r, ui.s(6.0), ui.line(1.2), style::BRASS, style::BRASS_DARK);
    ui.text_centered(&text, r, SMALL, CREAM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_click_picks_a_second_moves_and_the_same_drops() {
        assert_eq!(click(None, 0, 2, true, false), Some(Move::Pick(0, 2)));
        assert_eq!(click(None, 1, 3, false, false), None, "nothing to pick up");
        assert_eq!(click(Some((0, 2)), 0, 2, true, false), Some(Move::Drop));
        assert_eq!(
            click(Some((0, 2)), 1, 4, false, true),
            Some(Move::Stack { from: (0, 2), to: (1, 4), half: true })
        );
    }
}
