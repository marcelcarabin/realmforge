//! Spells on show: the card used by the town's guild, and a hero's spellbook.

use super::widgets::{two_lines, Ui, BODY, SMALL, TINY};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Hero, SpellDef, SpellEffect, SpellId};

/// A spell level as the guild names it.
pub fn numeral(level: u8) -> &'static str {
    match level {
        1 => "I",
        2 => "II",
        3 => "III",
        _ => "IV",
    }
}

/// The spells behind `ids`, lowest circle first and by name within one.
pub fn in_book_order<'a>(content: &'a Content, ids: &[SpellId]) -> Vec<&'a SpellDef> {
    let mut found: Vec<&SpellDef> = ids.iter().filter_map(|id| content.spell(id)).collect();
    found.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
    found
}

/// The colour of a spell's seal: what it does at a glance.
fn seal_colour(effect: SpellEffect) -> Color {
    match effect {
        SpellEffect::Damage { .. } => Color::new(0.78, 0.28, 0.12, 1.0),
        SpellEffect::Heal { .. } => Color::new(0.26, 0.58, 0.24, 1.0),
        SpellEffect::Stun => Color::new(0.50, 0.28, 0.66, 1.0),
        _ => Color::new(0.18, 0.42, 0.66, 1.0),
    }
}

/// One spell in `r` (screen pixels): its seal, name, cost in focus and what it does. A
/// spell not yet taught is dimmed.
pub fn card(ui: &Ui, spell: &SpellDef, r: Rect, taught: bool) {
    ui.row(r);
    let seal = vec2(r.x + ui.s(30.0), r.center().y);
    let colour = seal_colour(spell.effect);
    style::soft_ellipse(seal, ui.s(29.0), ui.s(29.0), style::faded(colour, 0.55));
    let disc = Rect::new(seal.x - ui.s(20.0), seal.y - ui.s(20.0), ui.s(40.0), ui.s(40.0));
    style::round_rect(disc, disc.w / 2.0, style::mix(colour, CREAM, 0.18), style::mix(colour, style::OUTLINE, 0.45));
    style::round_ring(disc, disc.w / 2.0, ui.line(2.0), GOLD, style::BRASS_DARK);
    ui.title_centered(numeral(spell.level), disc, SMALL, CREAM);

    let x = r.x + ui.s(60.0);
    let right = r.right() - ui.s(10.0);
    let cost = format!("{} focus", spell.focus_cost);
    let name_w = right - x - ui.width_of(&cost, TINY) - ui.s(10.0);
    ui.heading(&spell.name, x, r.y + ui.s(22.0), BODY - 2.0, name_w);
    ui.text_right(&cost, right, r.y + ui.s(21.0), TINY, Color::new(0.62, 0.78, 1.0, 1.0));
    let (first, second) = two_lines(ui, &spell.description, TINY, right - x);
    ui.text_fit(&first, x, r.y + ui.s(43.0), TINY, CREAM, right - x);
    ui.text_fit(&second, x, r.y + ui.s(61.0), TINY, CREAM, right - x);
    if !taught {
        let veil = Color::new(0.06, 0.04, 0.03, 0.46);
        style::round_rect(r, ui.s(6.0), veil, veil);
    }
}

/// A hero's spellbook over the darkened screen; true when it should close.
pub fn spellbook(ui: &mut Ui, content: &Content, hero: &Hero, name: &str) -> bool {
    let spells = in_book_order(content, &hero.spells);
    const CARD_H: f32 = 74.0;
    const W: f32 = 860.0;
    let rows = spells.len().div_ceil(2).max(2);
    let h = 112.0 + rows as f32 * (CARD_H + 8.0) + 66.0;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - h) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, h));
    ui.title_centered(&format!("{name}'s Spellbook"), ui.rect(left, top + 22.0, W, 44.0), 34.0, GOLD);
    let focus = format!("Focus {} / {}   -   spells are cast in battle", hero.focus, hero.attributes.lore * 10);
    ui.text_centered(&focus, ui.rect(left, top + 68.0, W, 26.0), SMALL, TAN);
    if spells.is_empty() {
        let note = ui.rect(left + 30.0, top + 118.0, W - 60.0, 110.0);
        ui.row(note);
        ui.text_centered("No spells yet. Stand in one of your towns with a Scriptorium to learn them.", note, SMALL, CREAM);
    }
    let card_w = (W - 56.0 - 8.0) / 2.0;
    for (i, spell) in spells.iter().enumerate() {
        let (column, line) = ((i % 2) as f32, (i / 2) as f32);
        let at = ui.rect(left + 28.0 + column * (card_w + 8.0), top + 108.0 + line * (CARD_H + 8.0), card_w, CARD_H);
        card(ui, spell, at, true);
    }
    let close = ui.button(ui.rect(left + W / 2.0 - 100.0, top + h - 62.0, 200.0, 42.0), "Close", true);
    close || is_key_pressed(KeyCode::Escape)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_lists_known_spells_by_circle_then_name_and_skips_unknown_ids() {
        let content = Content::load_embedded().unwrap();
        let ids: Vec<SpellId> = ["undertow", "tidal_salve", "no_such_spell", "ember_spark"]
            .map(|name| {
                let found = content.spells.iter().find(|s| s.id.as_str().ends_with(name));
                found.map_or_else(|| SpellId::new(name), |s| s.id.clone())
            })
            .to_vec();
        let names: Vec<_> = in_book_order(&content, &ids).iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Ember Spark", "Tidal Salve", "Undertow"]);
    }

    #[test]
    fn circles_are_numbered_in_roman() {
        assert_eq!([1, 2, 3, 4].map(numeral), ["I", "II", "III", "IV"]);
    }
}
