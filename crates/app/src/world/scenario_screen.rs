//! The New Game screen's scenarios: the list to pick from, and the story told on parchment
//! before the chosen one begins.

use super::widgets::{Ui, BODY, HEADING, SMALL};
use super::{paint, widgets};
use crate::style::{self, CREAM, GOLD, INK, INK_FAINT, RUBRIC, TAN};
use macroquad::prelude::*;
use realm_content::{Content, ScenarioDef};
use realm_game::{Difficulty, GameError, GameSession};

/// A scenario picked and built, waiting behind its story.
pub struct Intro {
    title: String,
    story: String,
    pub session: Box<GameSession>,
}

impl Intro {
    /// Builds `def` ready to begin.
    pub fn new(content: Content, def: &ScenarioDef, difficulty: Difficulty) -> Result<Intro, GameError> {
        let session = Box::new(GameSession::new_scenario(content, def, difficulty)?);
        Ok(Intro { title: def.title.clone(), story: def.story.clone(), session })
    }
}

/// What the player did with the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroAction {
    Back,
    Begin,
}

/// The scenarios, one to a row; returns the one clicked.
pub fn list(ui: &mut Ui, content: Option<&Content>, scenarios: &[ScenarioDef]) -> Option<usize> {
    let mut picked = None;
    for (i, def) in scenarios.iter().enumerate() {
        let y = 232.0 + i as f32 * 120.0;
        let r = ui.frame_rect(200.0, y, 1040.0, 104.0);
        ui.row(r);
        if ui.hovered(r) {
            style::gold_edge(r, ui.line(2.0));
        }
        // Their captain's people, pictured by their town.
        if let (Some(_), Some(me)) = (content, def.players.first()) {
            paint::town_icon(ui, &me.faction, ui.frame_rect(214.0, y + 10.0, 96.0, 84.0));
        }
        let at = ui.frame_rect(334.0, y + 46.0, 0.0, 0.0);
        ui.heading(&def.title, at.x, at.y, HEADING, ui.s(690.0));
        let at = ui.frame_rect(334.0, y + 80.0, 0.0, 0.0);
        ui.text_fit(&def.summary, at.x, at.y, BODY, CREAM, ui.s(690.0));
        if ui.button(ui.frame_rect(1060.0, y + 30.0, 150.0, 44.0), "Choose", true) || ui.take_click(r) {
            picked = Some(i);
        }
    }
    if scenarios.is_empty() {
        ui.text_centered("No scenarios are available.", ui.frame_rect(200.0, 300.0, 1040.0, 30.0), BODY, TAN);
    }
    picked
}

/// The story on a sheet of parchment, with what it takes to win.
pub fn intro(ui: &mut Ui, intro: &Intro) -> Option<IntroAction> {
    let sheet = ui.frame_rect(330.0, 70.0, 780.0, 670.0);
    style::panel(widgets::snap(sheet), ui.scale);
    ui.ink_title(&intro.title, ui.frame_rect(370.0, 110.0, 700.0, 60.0), 42.0, RUBRIC);
    let rule = ui.frame_rect(520.0, 184.0, 400.0, 2.0);
    draw_rectangle(rule.x, rule.y, rule.w, rule.h, style::faded(INK_FAINT, 0.6));

    // The story, then the terms, each line centred.
    let mut y = 214.0;
    let mut block = |ui: &Ui, text: &str, size: f32, ink: Color| {
        for line in ui.wrap(text, size, ui.s(640.0)) {
            ui.ink_centered(&line, ui.frame_rect(370.0, y, 700.0, 34.0), size, ink);
            y += size * 1.45;
        }
        y += 26.0;
    };
    block(ui, &intro.story, BODY + 2.0, INK);
    block(ui, &intro.session.goal_about(), BODY, RUBRIC);
    let who = intro.session.world.heroes.first().map(|h| {
        let people = intro.session.content.faction(&intro.session.current_player().faction).map_or_else(String::new, |f| f.name.clone());
        format!("You lead the {people} as {}.", intro.session.hero_name(h.id))
    });
    if let Some(who) = who {
        block(ui, &who, SMALL, INK_FAINT);
    }

    let back = ui.button(ui.frame_rect(440.0, 770.0, 240.0, 54.0), "Back", true);
    let begin = ui.button(ui.frame_rect(760.0, 770.0, 240.0, 54.0), "Begin", true);
    style::gold_edge(ui.frame_rect(760.0, 770.0, 240.0, 54.0), ui.line(1.6));
    ui.text_centered("Enter begins, Escape goes back.", ui.frame_rect(440.0, 836.0, 560.0, 24.0), SMALL, GOLD);
    if back || is_key_pressed(KeyCode::Escape) {
        Some(IntroAction::Back)
    } else if begin || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
        Some(IntroAction::Begin)
    } else {
        None
    }
}
