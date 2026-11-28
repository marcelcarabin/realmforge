//! What greets a ruler at the start of a turn: the week's event, the summary of what happened
//! since their last turn, and the short line on the map about the week and the goal.

use super::format::resource_name;
use super::paint;
use super::widgets::{snap, Ui, BODY, SMALL, TINY};
use crate::style::{self, BAD, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_core::ResourceKind;
use realm_game::{GameSession, TurnSummary};

/// Lines shown per column of the summary before the rest are counted.
const COLUMN_LINES: usize = 7;

fn dim() {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
}

fn continued(ui: &mut Ui, r: Rect) -> bool {
    let pressed = ui.button(r, "Continue  (Enter)", true);
    pressed || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || is_key_pressed(KeyCode::Escape)
}

/// The announcement of the week's event; true once it is dismissed.
pub fn week_news(ui: &mut Ui, session: &GameSession) -> bool {
    let Some(event) = session.week_news() else { return true };
    const W: f32 = 700.0;
    const H: f32 = 300.0;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    dim();
    ui.panel(ui.rect(left, top, W, H));
    let week = session.world.date.week();
    ui.text_centered(&format!("Week {week} begins"), ui.rect(left, top + 22.0, W, 28.0), SMALL, TAN);
    ui.title_centered(&event.name(), ui.rect(left, top + 50.0, W, 48.0), 38.0, GOLD);
    ui.text_centered(event.flavour(), ui.rect(left, top + 104.0, W, 26.0), SMALL, TAN);
    let well = ui.rect(left + 40.0, top + 142.0, W - 80.0, 64.0);
    ui.row(well);
    ui.text_centered(&event.effect(&session.week_event_subject()), well, BODY, CREAM);
    ui.text_centered("It lasts until the week is out.", ui.rect(left, top + 210.0, W, 24.0), TINY, style::faded(TAN, 0.8));
    continued(ui, ui.rect(left + W / 2.0 - 130.0, top + H - 62.0, 260.0, 42.0))
}

/// What a summary shows, column by column.
fn columns(summary: &TurnSummary) -> [Vec<(String, Color)>; 2] {
    let mut doings: Vec<(String, Color)> = Vec::new();
    doings.extend(summary.built.iter().map(|b| (format!("Built {b}"), CREAM)));
    doings.extend(summary.recruited.iter().map(|r| (format!("Recruited {r}"), CREAM)));
    let mut news: Vec<(String, Color)> = Vec::new();
    news.extend(summary.gained.iter().map(|t| (format!("{t} is now yours"), GOOD)));
    news.extend(summary.lost.iter().map(|t| (format!("{t} was lost"), BAD)));
    news.extend(summary.battles.iter().map(|b| (b.clone(), CREAM)));
    news.extend(summary.sighted.iter().map(|s| (format!("Sighted: {s}"), BAD)));
    [doings, news]
}

/// The turn summary; `Some(for_good)` once it is dismissed, where `for_good` asks for no
/// more summaries this game. `hide` is the state of that checkbox.
pub fn summary(ui: &mut Ui, session: &GameSession, hide: &mut bool) -> Option<bool> {
    let summary = session.turn_summary()?;
    const W: f32 = 860.0;
    let cols = columns(summary);
    let rows = cols.iter().map(|c| c.len().clamp(1, COLUMN_LINES)).max().unwrap_or(1) as f32;
    let column_h = 60.0 + rows * 26.0;
    let h = 164.0 + column_h + 84.0;
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - h) / 2.0).max(8.0));
    dim();
    ui.panel(ui.rect(left, top, W, h));
    let name = session.world.player(summary.player).map_or(String::new(), |p| p.name.clone());
    let date = session.world.date;
    ui.title_centered(&format!("Dawn, Day {} of Week {}", date.day_of_week(), date.week()), ui.rect(left, top + 18.0, W, 44.0), 34.0, GOLD);
    ui.text_centered(&format!("{name}, here is what passed since your last turn."), ui.rect(left, top + 60.0, W, 24.0), SMALL, TAN);

    // This morning's income, every resource.
    let strip = ui.rect(left + 32.0, top + 94.0, W - 64.0, 56.0);
    ui.row(strip);
    ui.text("Income", strip.x + ui.s(16.0), strip.y + ui.s(35.0), BODY, GOLD);
    let slot = (strip.w - ui.s(120.0)) / ResourceKind::ALL.len() as f32;
    let mut hovered = None;
    for (i, kind) in ResourceKind::ALL.into_iter().enumerate() {
        let x = strip.x + ui.s(116.0) + i as f32 * slot;
        let amount = summary.income.get(kind);
        paint::resource(ui, kind, vec2(x + ui.s(18.0), strip.y + strip.h / 2.0), ui.s(32.0));
        let (text, ink) = if amount > 0 { (format!("+{amount}"), CREAM) } else { ("0".to_string(), style::faded(TAN, 0.6)) };
        ui.text(&text, x + ui.s(40.0), strip.y + ui.s(35.0), SMALL, ink);
        if ui.hovered(Rect::new(x, strip.y, slot, strip.h)) {
            hovered = Some(resource_name(kind));
        }
    }

    let col_w = (W - 64.0 - 20.0) / 2.0;
    for (c, (title, lines)) in [("Your doings", &cols[0]), ("News of the realm", &cols[1])].into_iter().enumerate() {
        let x = left + 32.0 + c as f32 * (col_w + 20.0);
        let r = ui.rect(x, top + 164.0, col_w, column_h);
        ui.row(r);
        ui.heading(title, r.x + ui.s(16.0), r.y + ui.s(32.0), BODY, r.w - ui.s(32.0));
        if lines.is_empty() {
            let quiet = if c == 0 { "Nothing built or recruited." } else { "All quiet." };
            ui.text(quiet, r.x + ui.s(16.0), r.y + ui.s(62.0), SMALL, style::faded(TAN, 0.7));
        }
        let more = lines.len().saturating_sub(COLUMN_LINES);
        for (i, (line, ink)) in lines.iter().take(COLUMN_LINES).enumerate() {
            let text = if i + 1 == COLUMN_LINES && more > 0 { format!("... and {} more", more + 1) } else { line.clone() };
            ui.text_fit(&text, r.x + ui.s(16.0), r.y + ui.s(62.0 + 26.0 * i as f32), SMALL, *ink, r.w - ui.s(32.0));
        }
    }

    // "Do not show again" and Continue.
    let bottom = top + h - 62.0;
    let tick = ui.rect(left + 36.0, bottom + 10.0, 22.0, 22.0);
    ui.row(tick);
    if *hide {
        let inner = Rect::new(tick.x + ui.s(5.0), tick.y + ui.s(5.0), tick.w - ui.s(10.0), tick.h - ui.s(10.0));
        style::round_rect(inner, ui.s(2.0), GOLD, style::BRASS);
    }
    let label = ui.rect(left + 36.0, bottom + 4.0, 330.0, 34.0);
    ui.text("Do not show again this game", tick.right() + ui.s(10.0), tick.y + ui.s(17.0), SMALL, TAN);
    if ui.take_click(label) {
        *hide = !*hide;
        crate::audio::cue(crate::audio::Sfx::Click);
    }
    let done = continued(ui, ui.rect(left + W - 32.0 - 260.0, bottom, 260.0, 42.0));
    if let Some(name) = hovered {
        ui.tooltip(&[name.to_string()], Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
    done.then_some(*hide)
}

/// The week's event and the goal, in a small plaque at the map's top-left corner. Hovering
/// shows what the week does.
pub fn status(ui: &Ui, session: &GameSession, view: Rect) {
    let me = session.world.current_player;
    let goal = session.goal_line(me);
    let event = session.week_event().map(|e| (e.name(), e.effect(&session.week_event_subject())));
    let lines: Vec<(String, Color, f32)> = match &event {
        Some((name, _)) => vec![(name.clone(), GOLD, SMALL), (goal, TAN, TINY)],
        None => vec![(goal, TAN, TINY)],
    };
    let w = lines.iter().map(|(t, _, s)| ui.width_of(t, *s)).fold(0.0, f32::max) + ui.s(28.0);
    let h = ui.s(12.0 + 22.0 * lines.len() as f32);
    let r = snap(Rect::new(view.x + ui.s(18.0), view.y + ui.s(16.0), w, h));
    style::round_rect(r, ui.s(6.0), Color::new(0.14, 0.09, 0.06, 0.86), Color::new(0.07, 0.045, 0.035, 0.86));
    style::round_ring(r, ui.s(6.0), ui.line(1.4), style::BRASS, style::BRASS_DARK);
    for (i, (text, ink, size)) in lines.iter().enumerate() {
        ui.text(text, r.x + ui.s(14.0), r.y + ui.s(26.0 + 22.0 * i as f32), *size, *ink);
    }
    if ui.hovered(r) {
        let mut tip = Vec::new();
        if let Some((name, effect)) = &event {
            tip.push(name.clone());
            tip.push(effect.clone());
        }
        tip.push(session.goal_about());
        ui.tooltip(&tip, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_columns_hold_every_report() {
        let s = TurnSummary {
            player: realm_core::PlayerId(0),
            day: 2,
            income: Default::default(),
            built: vec!["Tavern".into()],
            recruited: vec!["4 Sparks".into()],
            battles: vec!["A beat B.".into()],
            gained: vec!["Saltwick".into()],
            lost: vec![],
            sighted: vec!["X near Y".into()],
        };
        let [doings, news] = columns(&s);
        assert_eq!(doings.len(), 2);
        assert_eq!(news.len(), 3);
        assert!(news[0].0.contains("Saltwick"));
    }
}
