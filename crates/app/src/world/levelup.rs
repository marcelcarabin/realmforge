//! The level-up choice: a hero that gained a level picks one of two skills to learn or raise.
//! It shows the attribute the level raised, each skill's rank names and what the next rank adds.

use super::paint;
use super::spells::numeral;
use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use crate::style::{self, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_core::{rank_name, Hero, SkillKind, MAX_SKILL_RANK};

const W: f32 = 700.0;
const H: f32 = 440.0;

/// Draws the choice over the darkened screen; returns the skill picked, by click or 1 / 2.
/// `class` is the hero's class title, e.g. "Forgemarshal".
pub fn choice(ui: &mut Ui, hero: &Hero, name: &str, class: &str) -> Option<SkillKind> {
    let offer = hero.skill_offers.first()?;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));

    let face = ui.rect(left + 28.0, top + 26.0, 84.0, 84.0);
    paint::portrait(ui, &hero.def, face);
    style::brass_frame(face, ui.line(2.0));
    let at = ui.rect(left + 132.0, top + 62.0, 0.0, 0.0);
    ui.heading(&format!("{name} grows stronger"), at.x, at.y, HEADING, ui.s(W - 160.0));
    let at = ui.rect(left + 132.0, top + 94.0, 0.0, 0.0);
    let more = hero.skill_offers.len() - 1;
    // With several levels owed, the oldest choice belongs to an earlier level.
    let level = hero.level.saturating_sub(more as u32);
    let line = match more {
        0 => format!("Level {level} {class}. Choose a skill to learn or improve."),
        n => format!("Level {level} {class}. Choose a skill ({n} more to come)."),
    };
    ui.text(&line, at.x, at.y, SMALL, TAN);
    if let Some(gain) = hero.level_gains.first().copied().flatten() {
        let at = ui.rect(left + 132.0, top + 118.0, 0.0, 0.0);
        ui.text(&format!("+1 {} this level", gain.name()), at.x, at.y, SMALL, GOOD);
    }

    let mut picked = None;
    let card_w = (W - 28.0 * 2.0 - 20.0) / 2.0;
    for (i, &kind) in offer.iter().enumerate().take(2) {
        let r = ui.rect(left + 28.0 + i as f32 * (card_w + 20.0), top + 140.0, card_w, 226.0);
        ui.row(r);
        if ui.hovered(r) {
            style::gold_edge(r, ui.line(1.8));
        }
        let now = hero.skill_rank(kind);
        let rank = now + 1;
        let x = r.x + ui.s(18.0);
        let width = r.w - ui.s(36.0);
        ui.heading(&format!("{} {}", kind.name(), numeral(rank)), x, r.y + ui.s(38.0), BODY + 2.0, width);
        let status = if now == 0 {
            format!("New skill: {}", rank_name(rank))
        } else {
            format!("{} to {} (rank {rank} of {MAX_SKILL_RANK})", rank_name(now), rank_name(rank))
        };
        ui.text_fit(&status, x, r.y + ui.s(62.0), TINY, TAN, width);
        ui.text_fit(kind.effect(), x, r.y + ui.s(88.0), SMALL, style::faded(CREAM, 0.85), width);
        let mut y = r.y + ui.s(116.0);
        if now > 0 {
            let rows = ui.text_wrapped(&format!("Now: {}", kind.rank_effect(now)), vec2(x, y), TINY, TAN, width, 2);
            y += ui.s(TINY) * 1.15 * rows as f32 + ui.s(6.0);
        }
        let next = format!("{}: {}", rank_name(rank), kind.rank_effect(rank));
        ui.text_wrapped(&next, vec2(x, y), SMALL, GOOD, width, 3);
        let key = format!("Press {}", i + 1);
        ui.text(&key, x, r.y + r.h - ui.s(16.0), TINY, style::faded(TAN, 0.8));
        let pressed = is_key_pressed(if i == 0 { KeyCode::Key1 } else { KeyCode::Key2 });
        if ui.take_click(r) || pressed {
            picked = Some(kind);
        }
    }
    let hint = ui.rect(left, top + H - 52.0, W, 30.0);
    ui.text_centered(
        &format!("Skills so far: {}", skills_line(hero)),
        hint,
        TINY,
        style::faded(GOLD, 0.9),
    );
    picked
}

fn skills_line(hero: &Hero) -> String {
    if hero.skills.is_empty() {
        return "none".into();
    }
    hero.skills.iter().map(|s| format!("{} {}", s.kind.name(), numeral(s.rank))).collect::<Vec<_>>().join(", ")
}
