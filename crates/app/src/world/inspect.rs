//! Right-click inspection. While the right mouse button is held over something, a framed
//! card tells all there is to know about it; letting go removes it.
//!
//! Screens [`offer`] a card for what lies under the pointer while they draw; the last one
//! offered in a frame is drawn over everything by [`show`]. The card only draws: it takes
//! no clicks, and nothing of it outlives the frame once the button is up.

use super::adventure_panel::paint_artifact;
use super::paint;
use super::widgets::{snap, Ui, BODY, HEADING, SMALL, TINY};
use crate::style::{self, BAD, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_core::{ArtifactId, Bonus, FactionId, HeroDefId, ResourceKind, UnitId};
use std::cell::RefCell;

/// What the card shows in its picture box.
#[derive(Clone, Debug, Default)]
pub enum Picture {
    #[default]
    None,
    Unit(UnitId),
    Hero(HeroDefId),
    Artifact { id: ArtifactId, bonus: Bonus, rarity: u8 },
    Town(FactionId),
    /// A painted map object by its art key.
    Object(String),
    Resource(ResourceKind),
    /// A town building: its painting if there is one, else the creature it houses.
    Building { faction: FactionId, key: Option<String>, dweller: Option<UnitId>, name: String },
    /// A skill's initial on a medallion.
    Skill(String),
}

/// How a line of a card is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Faint,
    Good,
    Bad,
    Gold,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
}

impl Line {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), tone: Tone::Plain }
    }
    pub fn faint(text: impl Into<String>) -> Self {
        Self { text: text.into(), tone: Tone::Faint }
    }
    pub fn tinted(text: impl Into<String>, tone: Tone) -> Self {
        Self { text: text.into(), tone }
    }
}

/// A heading and its lines.
#[derive(Clone, Debug)]
pub struct Section {
    pub heading: String,
    pub lines: Vec<Line>,
}

/// Everything an inspection card says.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub picture: Picture,
    pub title: String,
    /// The gold line under the title: what kind of thing this is.
    pub kind: String,
    /// A further line or two under it.
    pub note: String,
    /// A count on the picture's corner.
    pub badge: Option<String>,
    /// Figures in a grid of cells: (label, value, tone).
    pub stats: Vec<(String, String, Tone)>,
    pub sections: Vec<Section>,
}

impl Card {
    pub fn section(&mut self, heading: impl Into<String>, lines: Vec<Line>) {
        if !lines.is_empty() {
            self.sections.push(Section { heading: heading.into(), lines });
        }
    }

    pub fn stat(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.stats.push((label.into(), value.into(), Tone::Gold));
    }
}

thread_local! {
    static OFFERED: RefCell<Option<Card>> = const { RefCell::new(None) };
    /// Self-check hooks: cards drawn every frame, and a pretended pointer.
    static PINNED: RefCell<Vec<Card>> = const { RefCell::new(Vec::new()) };
    static PRETEND: std::cell::Cell<Option<Vec2>> = const { std::cell::Cell::new(None) };
    /// Self-check hook: a pretended pointer with no button held.
    static HOVER: std::cell::Cell<Option<Vec2>> = const { std::cell::Cell::new(None) };
}

/// Whether the right button is held: the only time a card is shown.
pub fn held() -> bool {
    PRETEND.get().is_some() || is_mouse_button_down(MouseButton::Right)
}

/// The pointer, or the place a self-check pretends it is.
pub fn pointer() -> Vec2 {
    PRETEND.get().or(HOVER.get()).unwrap_or_else(|| mouse_position().into())
}

/// For self-checks: the pointer rests at `at` (window pixels) from now on, no button held.
pub fn pretend_pointer_at(at: Vec2) {
    HOVER.set(Some(at));
}

/// For self-checks: the right button is held at `at` (window pixels) from now on.
pub fn pretend_held_at(at: Vec2) {
    PRETEND.set(Some(at));
}

/// For self-checks: these cards are drawn side by side every frame.
pub fn pin(cards: Vec<Card>) {
    PINNED.with_borrow_mut(|p| *p = cards);
}

/// Offers the card `make` builds when the right button is held over `r`. `make` only runs
/// then.
pub fn offer(ui: &Ui, r: Rect, make: impl FnOnce() -> Option<Card>) {
    if held() && ui.hovered(r) {
        if let Some(card) = make() {
            offer_card(card);
        }
    }
}

/// Offers `card` for this frame, replacing any offered before it.
pub fn offer_card(card: Card) {
    OFFERED.with_borrow_mut(|o| *o = Some(card));
}

/// Draws `card` in the middle of `area`, whatever the mouse does (a card opened by a click).
pub fn draw_centred(ui: &mut Ui, card: &Card, area: Rect) {
    let size = size_of(ui, card);
    let at = area.center() - size / 2.0;
    draw_card(ui, card, vec2(at.x.max(area.x), at.y.max(area.y)));
}

/// Draws the card offered this frame, if the button is still held, and forgets it.
pub fn show(ui: &mut Ui) {
    let card = OFFERED.with_borrow_mut(Option::take);
    let pinned = PINNED.with_borrow(Clone::clone);
    if !pinned.is_empty() {
        let gap = ui.s(24.0);
        let sizes: Vec<Vec2> = pinned.iter().map(|c| size_of(ui, c)).collect();
        let total = sizes.iter().map(|s| s.x).sum::<f32>() + gap * (sizes.len() - 1) as f32;
        let mut x = (screen_width() - total) / 2.0;
        let tallest = sizes.iter().map(|s| s.y).fold(0.0, f32::max);
        let y = ((screen_height() - tallest) / 2.0).max(ui.s(8.0));
        for (card, size) in pinned.iter().zip(sizes) {
            draw_card(ui, card, vec2(x, y));
            x += size.x + gap;
        }
        return;
    }
    if let Some(card) = card.filter(|_| held()) {
        let size = size_of(ui, &card);
        let margin = ui.s(8.0);
        let at = pointer() - size / 2.0;
        let at = vec2(
            at.x.min(screen_width() - size.x - margin).max(margin),
            at.y.min(screen_height() - size.y - margin).max(margin),
        );
        draw_card(ui, &card, at);
    }
}

// --- Drawing -------------------------------------------------------------------------------

/// The card's width and its parts, in design units.
const W: f32 = 520.0;
const PAD: f32 = 28.0;
const PICTURE: f32 = 132.0;
const CELL_H: f32 = 52.0;
const CELL_GAP: f32 = 6.0;
const LINE_STEP: f32 = 23.0;
const SECTION_GAP: f32 = 12.0;

fn columns(stats: usize) -> usize {
    match stats {
        0 => 1,
        n if n % 4 == 0 => 4,
        n if n <= 3 => n,
        _ => 3,
    }
}

/// Where the parts of `card` go, as offsets from its top in design units.
struct Plan {
    note: Vec<String>,
    stats_top: f32,
    /// Each section's heading baseline and its wrapped lines.
    sections: Vec<(f32, Vec<(String, Tone)>)>,
    height: f32,
}

fn plan(ui: &Ui, card: &Card) -> Plan {
    let inner = W - 2.0 * PAD;
    let beside = inner - PICTURE - 18.0;
    let note = if card.note.is_empty() { Vec::new() } else { ui.wrap(&card.note, SMALL, ui.s(beside)) };
    let note: Vec<String> = note.into_iter().take(3).collect();
    let text_bottom = PAD + 96.0 + note.len() as f32 * 21.0;
    let mut y = (PAD + PICTURE).max(text_bottom) + 16.0;
    let stats_top = y;
    let stat_rows = card.stats.len().div_ceil(columns(card.stats.len()));
    if stat_rows > 0 {
        y += stat_rows as f32 * (CELL_H + CELL_GAP) + 8.0;
    }
    let mut sections = Vec::new();
    for section in &card.sections {
        y += 24.0;
        let heading = y;
        y += 8.0;
        let mut lines = Vec::new();
        for line in &section.lines {
            for row in ui.wrap(&line.text, SMALL, ui.s(inner - 14.0)) {
                y += LINE_STEP;
                lines.push((row, line.tone));
            }
        }
        sections.push((heading, lines));
        y += SECTION_GAP;
    }
    Plan { note, stats_top, sections, height: y + PAD - 6.0 }
}

fn size_of(ui: &Ui, card: &Card) -> Vec2 {
    vec2(ui.s(W), ui.s(plan(ui, card).height))
}

fn ink(tone: Tone) -> Color {
    match tone {
        Tone::Plain => CREAM,
        Tone::Faint => TAN,
        Tone::Good => GOOD,
        Tone::Bad => BAD,
        Tone::Gold => GOLD,
    }
}

fn draw_card(ui: &mut Ui, card: &Card, at: Vec2) {
    // Too tall for the window: the whole card is drawn smaller.
    let full = ui.scale;
    let tall = plan(ui, card).height * full;
    let room = screen_height() - full * 16.0;
    if tall > room {
        ui.scale = full * room / tall;
    }
    let p = plan(ui, card);
    let at = vec2(at.x.max(0.0), at.y.min(screen_height() - ui.s(p.height)).max(0.0));
    let r = snap(Rect::new(at.x, at.y, ui.s(W), ui.s(p.height)));
    let x = |d: f32| r.x + ui.s(d);
    let y = |d: f32| r.y + ui.s(d);
    style::drop_shadow(r, ui.s(8.0), ui.s(22.0), 0.55);
    ui.panel(r);
    style::gold_edge(r, ui.line(1.2));

    // The picture in a recessed, gilt-framed box.
    let frame = snap(Rect::new(x(PAD), y(PAD), ui.s(PICTURE), ui.s(PICTURE)));
    ui.row(frame);
    let inside = Rect::new(frame.x + ui.s(8.0), frame.y + ui.s(8.0), frame.w - ui.s(16.0), frame.h - ui.s(16.0));
    picture(ui, &card.picture, inside);
    style::brass_frame(frame, ui.line(2.0));
    if let Some(badge) = &card.badge {
        let w = ui.width_of(badge, SMALL) + ui.s(16.0);
        let plate = snap(Rect::new(frame.right() - w - ui.s(6.0), frame.bottom() - ui.s(30.0), w, ui.s(24.0)));
        let dark = Color::new(0.06, 0.035, 0.025, 0.94);
        style::round_rect(plate, ui.s(6.0), dark, dark);
        style::round_ring(plate, ui.s(6.0), ui.line(1.4), GOLD, style::BRASS_DARK);
        ui.text_centered(badge, plate, SMALL, CREAM);
    }

    // Title, kind and note beside it.
    let tx = PAD + PICTURE + 18.0;
    let room = ui.s(W - tx - PAD);
    ui.heading(&card.title, x(tx), y(PAD + 34.0), HEADING, room);
    ui.text_fit(&card.kind, x(tx), y(PAD + 64.0), SMALL, GOLD, room);
    let rule = Rect::new(x(tx), y(PAD + 78.0), room, ui.line(1.2));
    style::gradient_across(rule, style::faded(GOLD, 0.6), style::faded(GOLD, 0.0));
    for (i, row) in p.note.iter().enumerate() {
        ui.text_fit(row, x(tx), y(PAD + 100.0 + i as f32 * 21.0), SMALL, TAN, room);
    }

    // The figures.
    let cols = columns(card.stats.len());
    let inner = W - 2.0 * PAD;
    let cell_w = (inner - CELL_GAP * (cols as f32 - 1.0)) / cols as f32;
    for (i, (label, value, tone)) in card.stats.iter().enumerate() {
        let (col, line) = ((i % cols) as f32, (i / cols) as f32);
        let cell = snap(Rect::new(
            x(PAD + col * (cell_w + CELL_GAP)),
            y(p.stats_top + line * (CELL_H + CELL_GAP)),
            ui.s(cell_w),
            ui.s(CELL_H),
        ));
        ui.row(cell);
        let value_box = Rect::new(cell.x, cell.y + ui.s(3.0), cell.w, cell.h * 0.54);
        let size = if ui.width_of(value, BODY) > cell.w - ui.s(10.0) { SMALL } else { BODY };
        ui.text_centered(value, value_box, size, ink(*tone));
        ui.text_centered(label, Rect::new(cell.x, cell.y + cell.h * 0.52, cell.w, cell.h * 0.44), TINY, TAN);
    }

    // The sections.
    for ((heading, lines), section) in p.sections.iter().zip(&card.sections) {
        ui.heading(&section.heading, x(PAD), y(*heading), BODY, ui.s(inner));
        let under = Rect::new(x(PAD), y(*heading + 6.0), ui.s(inner), ui.line(1.0));
        style::gradient_across(under, style::faded(style::BRASS, 0.55), style::faded(style::BRASS, 0.0));
        for (i, (row, tone)) in lines.iter().enumerate() {
            let base = y(*heading + 8.0 + (i + 1) as f32 * LINE_STEP - 4.0);
            ui.text_fit(row, x(PAD + 14.0), base, SMALL, ink(*tone), ui.s(inner - 14.0));
        }
    }
    ui.scale = full;
}

fn picture(ui: &Ui, picture: &Picture, r: Rect) {
    match picture {
        Picture::None => {}
        Picture::Unit(id) => {
            style::round_rect(r, ui.s(6.0), Color::new(0.42, 0.31, 0.21, 0.9), Color::new(0.13, 0.08, 0.06, 0.9));
            style::ground_shadow(vec2(r.center().x, r.bottom() - ui.s(10.0)), r.w * 0.32);
            paint::unit(ui, id, r);
        }
        Picture::Hero(def) => paint::portrait(ui, def, r),
        Picture::Artifact { id, bonus, rarity } => paint_artifact(ui, id, *bonus, *rarity, r),
        Picture::Town(faction) => paint::town_icon(ui, faction, r),
        Picture::Object(key) => paint::fit(ui, ui.art.object(key), key, r),
        Picture::Resource(kind) => paint::resource(ui, *kind, r.center(), r.w * 0.8),
        Picture::Building { faction, key, dweller, name } => {
            let painted = key.as_deref().and_then(|k| ui.art.building(faction, k));
            match (painted, dweller) {
                (None, Some(unit)) => paint::unit(ui, unit, r),
                (painted, _) => paint::fit(ui, painted, name, r),
            }
        }
        Picture::Skill(name) => paint::stand_in(ui, name, r),
    }
}
