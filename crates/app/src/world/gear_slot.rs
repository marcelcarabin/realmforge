//! One place for a treasure, as the side panel, the meeting and the hero screen draw it.

use super::adventure_panel::{bonus_text, paint_artifact};
use super::widgets::{Ui, TINY};
use crate::style::{self, TAN};
use macroquad::prelude::*;
use realm_core::{Artifact, Hero};
use realm_game::GameSession;

/// A recessed box with `item` in it; an empty one is faintly lettered with `label`.
pub fn paint(ui: &Ui, session: &GameSession, item: Option<&Artifact>, label: Option<&str>, r: Rect) {
    ui.row(r);
    match item {
        Some(item) => {
            let rarity = session.content.artifact(&item.id).map_or(1, |d| d.rarity);
            paint_artifact(ui, &item.id, item.bonus, rarity, r);
        }
        None => {
            if let Some(label) = label {
                // "Weapon hand" takes two lines in a small box.
                let words: Vec<&str> = label.split(' ').collect();
                let step = ui.s(18.0);
                let first = r.center().y - step * words.len() as f32 / 2.0;
                for (i, word) in words.iter().enumerate() {
                    let line = Rect::new(r.x, first + step * i as f32, r.w, step);
                    ui.text_centered(word, line, TINY, style::faded(TAN, 0.85));
                }
            }
        }
    }
}

/// What a tooltip says of `item`, carried by `hero`.
pub fn lines(session: &GameSession, hero: &Hero, item: &Artifact) -> Vec<String> {
    let def = session.content.artifact(&item.id);
    let name = def.map_or_else(|| item.id.to_string(), |d| d.name.clone());
    let mut lines = vec![name, format!("{}: {}", item.slot.name(), bonus_text(item.bonus))];
    if let Some(set) = &item.set {
        let worn = hero.gear.set_worn(&set.id);
        lines.push(format!("{} ({worn} of {} worn): {}", set.name, set.pieces, bonus_text(set.bonus)));
    }
    if let Some(def) = def {
        lines.push(def.description.clone());
    }
    lines
}
