//! The realm at a glance: every ruler's heroes and towns, and the towns nobody holds yet.

use super::inspect;
use super::paint;
use super::theme::player_color;
use super::widgets::{Ui, BODY, SMALL, TINY};
use crate::style::{self, BAD, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_core::{Controller, HeroId, PlayerId, Tile};
use realm_game::{GameSession, Goal};

/// What the reader chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealmAction {
    Close,
    /// Look at this tile; select the hero if it is one of yours.
    Show(Tile, Option<HeroId>),
}

const W: f32 = 1040.0;
const COLUMNS: usize = 4;
const CHIP_H: f32 = 54.0;
const HEADER_H: f32 = 40.0;
/// Chips shown per ruler before the rest are summed up.
const MAX_CHIPS: usize = 12;

/// One hero or town in a ruler's list.
struct Chip {
    tile: Tile,
    hero: Option<HeroId>,
    title: String,
    detail: String,
    kind: ChipKind,
}

enum ChipKind {
    Hero(realm_core::HeroDefId),
    Town(realm_core::FactionId),
}

/// A ruler, or the unowned towns, and what they hold.
struct Block {
    owner: Option<PlayerId>,
    title: String,
    summary: String,
    defeated: bool,
    chips: Vec<Chip>,
}

fn blocks(session: &GameSession) -> Vec<Block> {
    let town_chip = |t: &realm_town::Town| Chip {
        tile: t.position,
        hero: None,
        title: t.name.split(" (").next().unwrap_or(&t.name).to_string(),
        detail: {
            let troops = t.garrison.stacks().map(|s| s.count).sum::<u32>();
            if session.capital() == Some(t.id) { format!("Capital - {troops} troops") } else { format!("{troops} troops") }
        },
        kind: ChipKind::Town(t.faction.clone()),
    };
    let mut out: Vec<Block> = session
        .world
        .players
        .iter()
        .map(|p| {
            let heroes: Vec<_> = session.world.heroes.iter().filter(|h| h.owner == p.id).collect();
            let towns: Vec<_> = session.towns.iter().filter(|t| t.owner == Some(p.id)).collect();
            let mut chips: Vec<Chip> = heroes
                .iter()
                .map(|h| {
                    let name = session.hero_name(h.id);
                    Chip {
                        tile: h.position,
                        hero: Some(h.id),
                        title: name.split_whitespace().next().unwrap_or(&name).to_string(),
                        detail: format!("Lv {} - {} troops", h.level, h.army.stacks().map(|s| s.count).sum::<u32>()),
                        kind: ChipKind::Hero(h.def.clone()),
                    }
                })
                .collect();
            chips.extend(towns.iter().map(|t| town_chip(t)));
            let who = match p.controller {
                Controller::Human => "Human",
                Controller::Computer => "Computer",
            };
            Block {
                owner: Some(p.id),
                title: p.name.clone(),
                summary: format!("{who}   {}   {}{}", count(heroes.len(), "hero", "heroes"), count(towns.len(), "town", "towns"), progress(session, p.id)),
                defeated: p.defeated,
                chips,
            }
        })
        .collect();
    let free: Vec<_> = session.towns.iter().filter(|t| t.owner.is_none()).collect();
    if !free.is_empty() {
        out.push(Block {
            owner: None,
            title: "Unowned".into(),
            summary: count(free.len(), "town", "towns"),
            defeated: false,
            chips: free.iter().map(|t| town_chip(t)).collect(),
        });
    }
    out
}

/// How far a ruler has come towards the goal, e.g. "   Capital 3/7 days".
fn progress(session: &GameSession, player: PlayerId) -> String {
    let Some(standing) = session.goal_standings().into_iter().find(|s| s.player == player) else { return String::new() };
    match session.goal() {
        Goal::Conquest => String::new(),
        Goal::HoldCapital => format!("   Capital {}/{} days", standing.value, standing.target),
        Goal::TreasureHunt => format!("   Treasures {}/{}", standing.value, standing.target),
        Goal::Survival => format!("   Score {}", standing.value),
        Goal::Story => format!("   Gold {}/{}", standing.value, standing.target),
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn chip_rows(block: &Block) -> usize {
    block.chips.len().min(MAX_CHIPS).div_ceil(COLUMNS)
}

/// Draws the overview over the darkened screen.
pub fn overview(ui: &mut Ui, session: &GameSession) -> Option<RealmAction> {
    let me = session.current_player().id;
    let blocks = blocks(session);
    let body: f32 = blocks
        .iter()
        .map(|b| HEADER_H + chip_rows(b) as f32 * (CHIP_H + 6.0) + 14.0)
        .sum();
    let h = 124.0 + body + 70.0;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - h) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, h));
    ui.title_centered("The Realm", ui.rect(left, top + 20.0, W, 44.0), 34.0, GOLD);
    ui.text_centered(&session.goal_about(), ui.rect(left, top + 62.0, W, 24.0), SMALL, CREAM);
    let week = match session.week_event() {
        Some(e) => format!("This week: {} - {}  Click an entry to look at it.", e.name(), e.effect(&session.week_event_subject())),
        None => "Click an entry to look at it.".to_string(),
    };
    ui.text_centered(&week, ui.rect(left, top + 88.0, W, 24.0), TINY, TAN);

    let mut action = None;
    let mut y = top + 128.0;
    let chip_w = (W - 56.0 - (COLUMNS - 1) as f32 * 8.0) / COLUMNS as f32;
    for block in &blocks {
        let colour = player_color(block.owner);
        let swatch = ui.rect(left + 28.0, y + 8.0, 22.0, 22.0);
        style::round_rect(swatch, ui.s(4.0), colour, style::mix(colour, style::OUTLINE, 0.4));
        style::round_ring(swatch, ui.s(4.0), ui.line(1.5), GOLD, style::BRASS_DARK);
        let name = if block.owner == Some(me) && block.title != "You" { format!("{} (you)", block.title) } else { block.title.clone() };
        let at = ui.rect(left + 62.0, y + 28.0, 0.0, 0.0);
        ui.heading(&name, at.x, at.y, BODY, ui.s(300.0));
        let (summary, tint) = if block.defeated { ("Defeated".to_string(), BAD) } else { (block.summary.clone(), TAN) };
        let at = ui.rect(left + 380.0, y + 27.0, 0.0, 0.0);
        ui.text(&summary, at.x, at.y, SMALL, tint);
        y += HEADER_H;

        let hidden = block.chips.len().saturating_sub(MAX_CHIPS);
        for (i, chip) in block.chips.iter().take(MAX_CHIPS).enumerate() {
            let (column, line) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let r = ui.rect(left + 28.0 + column * (chip_w + 8.0), y + line * (CHIP_H + 6.0), chip_w, CHIP_H);
            ui.row(r);
            if ui.hovered(r) {
                style::gold_edge(r, ui.line(1.6));
            }
            inspect::offer(ui, r, || match chip.kind {
                ChipKind::Town(_) => session.town_at(chip.tile).map(|t| super::cards::town(session, t, me)),
                ChipKind::Hero(_) => session.world.hero_at(chip.tile).map(|h| super::cards::hero(session, h, me)),
            });
            let pic = Rect::new(r.x + ui.s(6.0), r.y + ui.s(6.0), r.h - ui.s(12.0), r.h - ui.s(12.0));
            match &chip.kind {
                ChipKind::Hero(def) => {
                    paint::portrait(ui, def, pic);
                    style::round_ring(pic, ui.s(3.0), ui.line(1.5), GOLD, style::BRASS_DARK);
                }
                ChipKind::Town(faction) => paint::town_icon(ui, faction, pic),
            }
            let x = pic.right() + ui.s(8.0);
            let room = r.right() - x - ui.s(6.0);
            let mut title = chip.title.clone();
            if i == MAX_CHIPS - 1 && hidden > 0 {
                title = format!("{title} (+{hidden} more)");
            }
            ui.text_fit(&title, x, r.y + ui.s(23.0), SMALL, CREAM, room);
            ui.text_fit(&chip.detail, x, r.y + ui.s(44.0), TINY, TAN, room);
            if ui.take_click(r) {
                let mine = block.owner == Some(me);
                action = Some(RealmAction::Show(chip.tile, chip.hero.filter(|_| mine)));
            }
        }
        y += chip_rows(block) as f32 * (CHIP_H + 6.0) + 14.0;
    }

    let close = ui.button(ui.rect(left + W / 2.0 - 100.0, top + h - 60.0, 200.0, 42.0), "Close", true);
    if close || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::R) {
        action = Some(RealmAction::Close);
    }
    action
}
