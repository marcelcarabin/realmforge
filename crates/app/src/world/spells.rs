//! Spells on show: the card used by the town's guild, and a hero's spellbook, where map
//! spells are cast (with a town picker for the road home of the caster's choosing).

use super::paint;
use super::widgets::{two_lines, Ui, BODY, SMALL, TINY};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_content::Content;
use realm_core::{Hero, SpellDef, SpellEffect, SpellId, TownId};
use realm_game::{GameError, GameSession, MapCast, SpellError};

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
        SpellEffect::Map(_) => Color::new(0.74, 0.56, 0.16, 1.0),
        _ => Color::new(0.18, 0.42, 0.66, 1.0),
    }
}

/// One spell in `r` (screen pixels): its seal, name, cost in focus and what it does. A
/// spell not yet taught is dimmed.
pub fn card(ui: &Ui, spell: &SpellDef, r: Rect, taught: bool) {
    card_with_room(ui, spell, r, taught, 0.0);
}

/// [`card`], with the description kept `room` screen pixels clear of the right edge.
fn card_with_room(ui: &Ui, spell: &SpellDef, r: Rect, taught: bool, room: f32) {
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
    let text_w = right - x - room;
    let (first, second) = two_lines(ui, &spell.description, TINY, text_w);
    ui.text_fit(&first, x, r.y + ui.s(43.0), TINY, CREAM, text_w);
    ui.text_fit(&second, x, r.y + ui.s(61.0), TINY, CREAM, text_w);
    if !taught {
        let veil = Color::new(0.06, 0.04, 0.03, 0.46);
        style::round_rect(r, ui.s(6.0), veil, veil);
    }
}

/// What the reader of a spellbook chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookAction {
    Close,
    /// Cast this map spell.
    Cast(SpellId),
    /// A map spell that cannot be cast now was pressed: say why.
    Refused(String),
}

/// Why a map spell cannot be cast, in the book's words.
pub fn refusal_text(error: &GameError, spell: &SpellDef) -> String {
    match error {
        GameError::Spell(SpellError::CastToday) => format!("{} has already been cast today.", spell.name),
        GameError::Spell(SpellError::NotEnoughFocus) => format!("{} needs {} focus.", spell.name, spell.focus_cost),
        GameError::Spell(SpellError::NoTown) => "There is no free town of yours to go to.".into(),
        GameError::NotYourTurn => "Not your turn.".into(),
        other => format!("Cannot cast {}: {other}.", spell.name),
    }
}

const CARD_H: f32 = 74.0;
const CARD_GAP: f32 = 8.0;
/// A section heading in the book: "Cast in battle", "Cast on the map".
const SECTION_H: f32 = 32.0;
const CAST_W: f32 = 92.0;
const CAST_H: f32 = 28.0;

/// How many cards a row, and how wide the book is, for `count` spells.
fn book_columns(count: usize) -> (usize, f32) {
    if count > 12 {
        (3, 1240.0)
    } else {
        (2, 860.0)
    }
}

/// A hero's spellbook over the darkened screen: battle spells to read, map spells to cast.
pub fn spellbook(ui: &mut Ui, session: &GameSession, hero: &Hero) -> Option<BookAction> {
    let content = &session.content;
    let name = session.hero_name(hero.id);
    let all = in_book_order(content, &hero.spells);
    let battle: Vec<&SpellDef> = all.iter().copied().filter(|s| !s.on_map()).collect();
    let map: Vec<&SpellDef> = all.iter().copied().filter(|s| s.on_map()).collect();
    let (columns, w) = book_columns(all.len());
    let rows = |n: usize| n.div_ceil(columns) as f32;
    let section = |n: usize| if n == 0 { 0.0 } else { SECTION_H + rows(n) * (CARD_H + CARD_GAP) };
    let body = if all.is_empty() { 2.0 * (CARD_H + CARD_GAP) } else { section(battle.len()) + section(map.len()) };
    let h = 104.0 + body + 70.0;
    let size = ui.window();
    let (left, top) = ((size.x - w) / 2.0, ((size.y - h) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, w, h));
    ui.title_centered(&format!("{name}'s Spellbook"), ui.rect(left, top + 22.0, w, 44.0), 34.0, GOLD);
    let focus = format!("Focus {} / {}", hero.focus, hero.max_focus());
    ui.text_centered(&focus, ui.rect(left, top + 68.0, w, 26.0), SMALL, TAN);
    let mut action = None;
    if all.is_empty() {
        let note = ui.rect(left + 30.0, top + 118.0, w - 60.0, 110.0);
        ui.row(note);
        ui.text_centered("No spells yet. Stand in one of your towns with a Scriptorium to learn them.", note, SMALL, CREAM);
    }
    let card_w = (w - 56.0 - CARD_GAP * (columns as f32 - 1.0)) / columns as f32;
    let mut y = top + 100.0;
    for (spells, heading, hint) in [
        (&battle, "Cast in battle", "from the spell bar during a fight"),
        (&map, "Cast on the map", "each once a day"),
    ] {
        if spells.is_empty() {
            continue;
        }
        let at = ui.rect(left + 30.0, y + 22.0, 0.0, 0.0);
        ui.heading(heading, at.x, at.y, BODY, ui.s(300.0));
        let hint_x = at.x + ui.title_width(heading, BODY) + ui.s(14.0);
        ui.text(hint, hint_x, at.y - ui.s(1.0), TINY, TAN);
        y += SECTION_H;
        for (i, spell) in spells.iter().enumerate() {
            let (column, line) = ((i % columns) as f32, (i / columns) as f32);
            let at = ui.rect(left + 28.0 + column * (card_w + CARD_GAP), y + line * (CARD_H + CARD_GAP), card_w, CARD_H);
            if !spell.on_map() {
                card(ui, spell, at, true);
                continue;
            }
            let refusal = session.map_spell_refusal(hero.id, &spell.id);
            card_with_room(ui, spell, at, true, ui.s(CAST_W + 10.0));
            let cast_today = refusal == Some(GameError::Spell(SpellError::CastToday));
            let button = Rect::new(at.right() - ui.s(CAST_W + 10.0), at.bottom() - ui.s(CAST_H + 10.0), ui.s(CAST_W), ui.s(CAST_H));
            let label = if cast_today { "Cast today" } else { "Cast" };
            if ui.soft_button(button, label, refusal.is_none()) {
                action = Some(match &refusal {
                    None => BookAction::Cast(spell.id.clone()),
                    Some(e) => BookAction::Refused(refusal_text(e, spell)),
                });
            }
        }
        y += rows(spells.len()) * (CARD_H + CARD_GAP);
    }
    let close = ui.button(ui.rect(left + w / 2.0 - 100.0, top + h - 62.0, 200.0, 42.0), "Close", true);
    if close || is_key_pressed(KeyCode::Escape) {
        action = Some(BookAction::Close);
    }
    action
}

/// What the player chose in the town picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickAction {
    /// Back to the spellbook.
    Back,
    Go(TownId),
}

const PICK_W: f32 = 640.0;
const PICK_ROW_H: f32 = 58.0;
/// Most towns listed; the nearest come first.
const PICK_ROWS: usize = 8;

/// Where a spell that lets the caster choose should lead: the hero's free towns, nearest
/// first.
pub fn town_picker(ui: &mut Ui, session: &GameSession, hero: &Hero, spell: &SpellDef) -> Option<PickAction> {
    let towns = session.homeward_towns(hero.id);
    let shown = towns.len().min(PICK_ROWS);
    let h = 112.0 + shown.max(1) as f32 * (PICK_ROW_H + 6.0) + 74.0;
    let size = ui.window();
    let (left, top) = ((size.x - PICK_W) / 2.0, ((size.y - h) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, PICK_W, h));
    ui.title_centered(&spell.name, ui.rect(left, top + 22.0, PICK_W, 44.0), 34.0, GOLD);
    ui.text_centered("Choose the town the road leads to.", ui.rect(left, top + 68.0, PICK_W, 26.0), SMALL, TAN);
    let mut action = None;
    if towns.is_empty() {
        let note = ui.rect(left + 30.0, top + 108.0, PICK_W - 60.0, PICK_ROW_H);
        ui.row(note);
        ui.text_centered("No free town of yours to go to.", note, SMALL, CREAM);
    }
    for (i, &id) in towns.iter().take(PICK_ROWS).enumerate() {
        let Some(town) = session.town(id) else { continue };
        let r = ui.rect(left + 30.0, top + 108.0 + i as f32 * (PICK_ROW_H + 6.0), PICK_W - 60.0, PICK_ROW_H);
        ui.row(r);
        if ui.hovered(r) {
            style::gold_edge(r, ui.line(1.6));
        }
        let pic = Rect::new(r.x + ui.s(6.0), r.y + ui.s(5.0), r.h - ui.s(10.0), r.h - ui.s(10.0));
        paint::town_icon(ui, &town.faction, pic);
        let x = pic.right() + ui.s(10.0);
        let title = town.name.split(" (").next().unwrap_or(&town.name);
        let room = r.right() - x - ui.s(112.0);
        ui.text_fit(title, x, r.y + ui.s(25.0), SMALL, CREAM, room);
        let (there, here) = (session.world.map.local(town.position), session.world.map.local(hero.position));
        let (dx, dy) = (there.x - here.x, there.y - here.y);
        let leagues = ((dx * dx + dy * dy) as f32).sqrt().round() as i32;
        let troops: u32 = town.garrison.stacks().map(|s| s.count).sum();
        let mut detail = format!("{leagues} leagues away - {troops} troops in garrison");
        if i == 0 {
            detail.push_str(" - nearest");
        }
        ui.text_fit(&detail, x, r.y + ui.s(46.0), TINY, TAN, room);
        let go = Rect::new(r.right() - ui.s(100.0), r.y + ui.s(13.0), ui.s(88.0), ui.s(32.0));
        if ui.button(go, "Go", true) || ui.take_click(r) {
            action = Some(PickAction::Go(id));
        }
    }
    let back = ui.button(ui.rect(left + PICK_W / 2.0 - 100.0, top + h - 62.0, 200.0, 42.0), "Back", true);
    if back || is_key_pressed(KeyCode::Escape) {
        action = Some(PickAction::Back);
    }
    action
}

/// A short line telling the player what a map spell just did.
pub fn cast_news(session: &GameSession, spell: &SpellDef, cast: MapCast) -> String {
    match cast {
        MapCast::Revealed { tiles: 0 } => format!("{}: nothing new comes into sight.", spell.name),
        MapCast::Revealed { tiles } => format!("{}: {tiles} new tiles come into sight.", spell.name),
        MapCast::Movement { points } => format!("{}: +{points} movement today.", spell.name),
        MapCast::Treasures { found: 0 } => format!("{}: no treasure lies within reach.", spell.name),
        MapCast::Treasures { found: 1 } => format!("{}: one treasure found and marked.", spell.name),
        MapCast::Treasures { found } => format!("{}: {found} treasures found and marked.", spell.name),
        MapCast::Teleported { town } => {
            let name = session
                .town(town)
                .map_or_else(|| "town".to_string(), |t| t.name.split(" (").next().unwrap_or(&t.name).to_string());
            format!("{}: the army arrives in {name}.", spell.name)
        }
    }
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

    #[test]
    fn a_full_book_widens_to_three_columns() {
        assert_eq!(book_columns(12).0, 2);
        assert_eq!(book_columns(17).0, 3);
    }
}
