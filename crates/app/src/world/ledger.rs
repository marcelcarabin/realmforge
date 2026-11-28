//! The Whisper Ledger: what the rumours say of every ruler's realm. Bands with one Rumor Hall,
//! exact figures with two or more; medals mark the three leaders in each column.

use super::format::resource_name;
use super::theme::player_color;
use super::widgets::{Ui, BODY, SMALL, TINY};
use crate::style::{self, BAD, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_core::{Controller, PlayerId};
use realm_game::{Category, Detail, Figure, Ledger, Rival};

const W: f32 = 1040.0;
/// Width of the ruler column; the rest is split between the five figures.
const NAME_W: f32 = 230.0;
const ROW_H: f32 = 62.0;
const ROW_GAP: f32 = 6.0;
const LEADER_H: f32 = 62.0;
const MEDAL: f32 = 20.0;

/// The figure columns, left to right, with the category each one ranks.
const COLUMNS: [(&str, Category); 5] = [
    ("Gold", Category::Wealth),
    ("Army", Category::Army),
    ("Towns", Category::Towns),
    ("Heroes", Category::Champion),
    ("Explored", Category::Explored),
];

/// The strip of leaders along the bottom, with a name for each category.
const LEADERS: [(&str, Category); 5] = [
    ("Richest", Category::Wealth),
    ("Strongest army", Category::Army),
    ("Most towns", Category::Towns),
    ("Best hero", Category::Champion),
    ("Most explored", Category::Explored),
];

/// Draws the ledger over the darkened screen; `true` when the reader closes it.
pub fn overview(ui: &mut Ui, ledger: &Ledger) -> bool {
    let rows = ledger.rivals.len() as f32;
    let body = rows * (ROW_H + ROW_GAP);
    let h = 150.0 + 30.0 + body + 22.0 + LEADER_H + 84.0;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - h) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, h));
    ui.title_centered("Whisper Ledger", ui.rect(left, top + 20.0, W, 44.0), 34.0, GOLD);
    let note = match ledger.detail {
        Detail::Bands => "One Rumor Hall: rough figures and places. A second hall shows exact figures.",
        Detail::Exact => "Two or more Rumor Halls: exact figures. Medals mark the three leaders.",
    };
    ui.text_centered(note, ui.rect(left, top + 62.0, W, 24.0), SMALL, CREAM);

    let header_y = top + 100.0;
    let at = ui.rect(left + 28.0, header_y, 0.0, 0.0);
    ui.text("Ruler", at.x, at.y, TINY, TAN);
    for (i, (name, _)) in COLUMNS.iter().enumerate() {
        let at = ui.rect(column_x(left, i), header_y, 0.0, 0.0);
        ui.text(name, at.x, at.y, TINY, TAN);
    }

    let mut y = top + 124.0;
    for rival in &ledger.rivals {
        ruler_row(ui, rival, ledger.viewer, left, y);
        y += ROW_H + ROW_GAP;
    }

    leaders(ui, ledger, left, y + 10.0);

    let close = ui.button(ui.rect(left + W / 2.0 - 100.0, top + h - 60.0, 200.0, 42.0), "Close", true);
    close || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::L) || is_key_pressed(KeyCode::R)
}

/// The x where figure column `i` starts.
fn column_x(left: f32, i: usize) -> f32 {
    left + 28.0 + NAME_W + i as f32 * column_width()
}

fn column_width() -> f32 {
    (W - 56.0 - NAME_W) / COLUMNS.len() as f32
}

/// One ruler: colour, name and status, then the five figures, and the resources underneath.
fn ruler_row(ui: &mut Ui, rival: &Rival, viewer: PlayerId, left: f32, y: f32) {
    let row = ui.rect(left + 16.0, y, W - 32.0, ROW_H);
    ui.row(row);

    let colour = player_color(Some(rival.player));
    let swatch = ui.rect(left + 28.0, y + 10.0, 22.0, 22.0);
    style::round_rect(swatch, ui.s(4.0), colour, style::mix(colour, style::OUTLINE, 0.4));
    style::round_ring(swatch, ui.s(4.0), ui.line(1.5), GOLD, style::BRASS_DARK);
    let name = if rival.player == viewer && rival.name != "You" { format!("{} (you)", rival.name) } else { rival.name.clone() };
    let at = ui.rect(left + 62.0, y + 26.0, 0.0, 0.0);
    ui.heading(&name, at.x, at.y, BODY - 2.0, ui.s(NAME_W - 72.0));
    let (status, tint) = if rival.defeated {
        ("Defeated", BAD)
    } else {
        (if rival.controller == Controller::Human { "Human" } else { "Computer" }, TAN)
    };
    let at = ui.rect(left + 62.0, y + 46.0, 0.0, 0.0);
    ui.text(status, at.x, at.y, TINY, tint);

    let figures = [
        figure_text(rival.gold, ""),
        figure_text(rival.army, ""),
        rival.towns.to_string(),
        heroes_text(rival),
        figure_text(rival.explored, "%"),
    ];
    for (i, ((_, category), text)) in COLUMNS.iter().zip(&figures).enumerate() {
        let x = column_x(left, i);
        if let Some(place) = rival.place(*category).filter(|p| *p <= 3) {
            medal(ui, ui.rect(x, y + 6.0, MEDAL, MEDAL), place);
        }
        let at = ui.rect(x + 26.0, y + 24.0, 0.0, 0.0);
        ui.text_fit(text, at.x, at.y, SMALL, CREAM, ui.s(column_width() - 30.0));
    }

    let strip = rival.resources.iter().map(|(kind, figure)| format!("{} {}", resource_name(*kind), figure_text(*figure, "")));
    let line = strip.collect::<Vec<_>>().join("   ");
    let at = ui.rect(left + 28.0 + NAME_W, y + 46.0, 0.0, 0.0);
    ui.text_fit(&line, at.x, at.y, TINY, TAN, ui.s(W - 56.0 - NAME_W));
}

/// "3 · Lv 5": the hero count and the best hero's level.
fn heroes_text(rival: &Rival) -> String {
    if rival.heroes == 0 {
        "None".to_string()
    } else {
        format!("{}  ·  Lv {}", rival.heroes, rival.best_level)
    }
}

/// A figure as text: exact, a single rung, or a band such as "2k-5k" or "40-50%".
fn figure_text(figure: Figure, suffix: &str) -> String {
    match figure {
        Figure::Exact(value) => format!("{}{suffix}", thousands(value)),
        Figure::Band { low, high } if low == high => format!("{}{suffix}", thousands(low)),
        Figure::Band { low, high: u64::MAX } => format!("{}+{suffix}", short(low)),
        Figure::Band { low, high } => format!("{}-{}{suffix}", short(low), short(high)),
    }
}

/// Bands are clean multiples of a thousand or a million past 999, so they read as "5k" or "2M".
fn short(value: u64) -> String {
    match value {
        v if v >= 1_000_000 && v % 1_000_000 == 0 => format!("{}M", v / 1_000_000),
        v if v >= 1_000 && v % 1_000 == 0 => format!("{}k", v / 1_000),
        v => v.to_string(),
    }
}

/// Exact numbers with a thousands separator, e.g. "12,405".
fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A medal: gold, silver or bronze for places 1, 2 and 3.
fn medal(ui: &Ui, r: Rect, place: u32) {
    let (top, bottom) = match place {
        1 => (Color::new(0.98, 0.84, 0.40, 1.0), Color::new(0.72, 0.52, 0.16, 1.0)),
        2 => (Color::new(0.90, 0.92, 0.95, 1.0), Color::new(0.56, 0.60, 0.66, 1.0)),
        _ => (Color::new(0.80, 0.54, 0.34, 1.0), Color::new(0.45, 0.26, 0.14, 1.0)),
    };
    style::round_rect(r, r.w / 2.0, top, bottom);
    style::round_ring(r, r.w / 2.0, ui.line(1.2), style::OUTLINE, style::BRASS_DARK);
    ui.text_centered(&place.to_string(), r, TINY, style::INK);
}

/// The five categories with their leader, or "Nobody yet" for a category nobody has.
fn leaders(ui: &mut Ui, ledger: &Ledger, left: f32, y: f32) {
    let gap = 8.0;
    let card_w = (W - 32.0 - gap * (LEADERS.len() as f32 - 1.0)) / LEADERS.len() as f32;
    for (i, (label, category)) in LEADERS.iter().enumerate() {
        let card = ui.rect(left + 16.0 + i as f32 * (card_w + gap), y, card_w, LEADER_H);
        ui.row(card);
        let at = ui.rect(left + 16.0 + i as f32 * (card_w + gap) + 10.0, y + 8.0, 0.0, 0.0);
        ui.text(label, at.x, at.y, TINY, TAN);
        let x = left + 26.0 + i as f32 * (card_w + gap);
        match ledger.medallists(*category).first() {
            Some(&(player, place)) => {
                let name = ledger.rivals.iter().find(|r| r.player == player).map_or("", |r| r.name.as_str());
                medal(ui, ui.rect(x, y + 28.0, MEDAL, MEDAL), place);
                let at = ui.rect(x + MEDAL + 8.0, y + 28.0, 0.0, 0.0);
                ui.text_fit(name, at.x, at.y, SMALL, CREAM, ui.s(card_w - MEDAL - 46.0));
            }
            None => {
                let at = ui.rect(x, y + 28.0, 0.0, 0.0);
                ui.text("Nobody yet", at.x, at.y, TINY, TAN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_read_in_short_form() {
        assert_eq!(figure_text(Figure::Band { low: 1000, high: 2000 }, ""), "1k-2k");
        assert_eq!(figure_text(Figure::Band { low: 2, high: 5 }, ""), "2-5");
        assert_eq!(figure_text(Figure::Band { low: 1_000_000, high: 2_000_000 }, ""), "1M-2M");
        assert_eq!(figure_text(Figure::Band { low: 30, high: 40 }, "%"), "30-40%");
        assert_eq!(figure_text(Figure::Band { low: 100, high: 100 }, "%"), "100%");
        assert_eq!(figure_text(Figure::Band { low: 5, high: u64::MAX }, ""), "5+");
    }

    #[test]
    fn exact_figures_group_thousands() {
        assert_eq!(figure_text(Figure::Exact(0), ""), "0");
        assert_eq!(figure_text(Figure::Exact(999), ""), "999");
        assert_eq!(figure_text(Figure::Exact(12_405), ""), "12,405");
        assert_eq!(figure_text(Figure::Exact(1_234_567), "%"), "1,234,567%");
    }
}
