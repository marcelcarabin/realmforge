//! A two-way choice over the darkened screen: a title, a line of context and two cards.
//! Used for opened chests and for the briefing before a battle.

use super::paint;
use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use crate::style::{self, CREAM, TAN};
use macroquad::prelude::*;
use realm_core::HeroDefId;

pub struct Card<'a> {
    pub title: &'a str,
    pub lines: Vec<String>,
    /// The key that also picks it, shown on the card.
    pub key: KeyCode,
    pub key_name: &'a str,
}

const W: f32 = 700.0;
const H: f32 = 340.0;

/// Draws the choice; returns 0 or 1 once a card is clicked or its key pressed.
pub fn two_cards(ui: &mut Ui, face: Option<&HeroDefId>, title: &str, context: &str, cards: [Card<'_>; 2]) -> Option<usize> {
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));
    let mut text_x = left + 28.0;
    if let Some(def) = face {
        let r = ui.rect(left + 28.0, top + 26.0, 84.0, 84.0);
        paint::portrait(ui, def, r);
        style::brass_frame(r, ui.line(2.0));
        text_x = left + 132.0;
    }
    let at = ui.rect(text_x, top + 62.0, 0.0, 0.0);
    ui.heading(title, at.x, at.y, HEADING, ui.s(left + W - 28.0 - text_x));
    let at = ui.rect(text_x, top + 94.0, 0.0, 0.0);
    ui.text_fit(context, at.x, at.y, SMALL, TAN, ui.s(left + W - 28.0 - text_x));

    let mut picked = None;
    let card_w = (W - 28.0 * 2.0 - 20.0) / 2.0;
    for (i, card) in cards.iter().enumerate() {
        let r = ui.rect(left + 28.0 + i as f32 * (card_w + 20.0), top + 132.0, card_w, 170.0);
        ui.row(r);
        if ui.hovered(r) {
            style::gold_edge(r, ui.line(1.8));
        }
        let x = r.x + ui.s(18.0);
        let room = r.w - ui.s(36.0);
        ui.heading(card.title, x, r.y + ui.s(38.0), BODY + 2.0, room);
        for (n, line) in card.lines.iter().enumerate() {
            ui.text_fit(line, x, r.y + ui.s(70.0 + n as f32 * 24.0), SMALL, CREAM, room);
        }
        ui.text(&format!("Press {}", card.key_name), x, r.y + r.h - ui.s(16.0), TINY, style::faded(TAN, 0.8));
        if ui.take_click(r) || is_key_pressed(card.key) {
            picked = Some(i);
        }
    }
    picked
}
