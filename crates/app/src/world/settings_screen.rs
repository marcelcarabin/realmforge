//! The settings: sound, map scrolling, animations, rival turns and the window. Shown over
//! the title screen or over the map; every change is kept at once.

use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use crate::app::save_dir;
use crate::settings::{AnimationSpeed, ScrollSpeed, Settings};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;

thread_local! {
    /// A change not yet written to the settings file.
    static UNSAVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The panel's left edge and width, in design units.
const LEFT: f32 = 380.0;
const WIDTH: f32 = 680.0;
/// Where labels and controls begin.
const LABEL_X: f32 = 424.0;
const CONTROL_X: f32 = 630.0;
const CONTROL_W: f32 = 390.0;

/// A caption over a group of rows.
fn section(ui: &Ui, text: &str, y: f32) {
    let r = ui.frame_rect(LABEL_X, y, WIDTH - 2.0 * (LABEL_X - LEFT), 22.0);
    ui.text(text, r.x, r.y + ui.s(15.0), SMALL, style::faded(GOLD, 0.85));
    let rule = Rect::new(r.x + ui.width_of(text, SMALL) + ui.s(12.0), r.y + ui.s(10.0), 0.0, ui.line(1.0));
    let rule = Rect::new(rule.x, rule.y, r.right() - rule.x, rule.h);
    style::gradient_across(rule, style::faded(style::BRASS, 0.7), style::faded(style::BRASS, 0.0));
}

/// A row's name, level with a 40-high control at `y`.
fn label(ui: &Ui, text: &str, y: f32) {
    let at = ui.frame_rect(LABEL_X, y + 28.0, 0.0, 0.0);
    ui.text_fit(text, at.x, at.y, BODY, CREAM, ui.s(CONTROL_X - LABEL_X - 12.0));
}

/// A volume row: its name, a slider and the share in per cent.
fn volume(ui: &mut Ui, text: &str, y: f32, value: &mut f32) {
    label(ui, text, y);
    let r = ui.frame_rect(CONTROL_X, y + 4.0, CONTROL_W - 76.0, 32.0);
    *value = ui.slider(r, *value);
    let percent = format!("{:.0}%", *value * 100.0);
    let right = ui.frame_rect(CONTROL_X + CONTROL_W, y + 28.0, 0.0, 0.0);
    ui.text_right(&percent, right.x, right.y, BODY - 2.0, TAN);
}

/// A row of options, one of them chosen. Returns the option clicked.
fn options<T: Copy + PartialEq>(ui: &mut Ui, text: &str, y: f32, all: &[(T, &str)], chosen: T) -> Option<T> {
    label(ui, text, y);
    let gap = 8.0;
    let w = (CONTROL_W - gap * (all.len() - 1) as f32) / all.len() as f32;
    let mut picked = None;
    for (i, &(value, name)) in all.iter().enumerate() {
        let r = ui.frame_rect(CONTROL_X + i as f32 * (w + gap), y, w, 40.0);
        if ui.choice(r, name, value == chosen) {
            picked = Some(value);
        }
    }
    picked
}

/// What a row means, for the line at the foot of the panel.
fn about(row: usize, s: &Settings) -> &'static str {
    match row {
        0..=2 => "Master scales both music and effects.",
        3 => "M mutes and unmutes at any time, as does the speaker button.",
        4 => "How fast the arrow keys and the window's edges move the map.",
        5 => match s.animation_speed {
            AnimationSpeed::Instant => "Instant: battle blows and heroes' marches are not played out.",
            _ => "How quickly battle blows and heroes' marches are played out.",
        },
        6 => match s.watch_rivals {
            true => "Watch: the map follows the rivals' heroes as they march.",
            false => "Skip: the rivals' turns pass at once, the map left where it was.",
        },
        7 => "Full screen hides the menu bar and the Dock.",
        _ => "Settings are kept between games.",
    }
}

/// Draws the settings panel and handles its controls. Returns true once it is closed.
pub fn panel(ui: &mut Ui, settings: &mut Settings) -> bool {
    let before = settings.clone();
    ui.panel(ui.frame_rect(LEFT, 118.0, WIDTH, 712.0));
    ui.display("Settings", ui.frame_rect(LEFT, 134.0, WIDTH, 52.0), HEADING + 8.0, GOLD);

    // Which row the pointer is over, for the explanation at the foot.
    let row_at = |ui: &Ui, y: f32| ui.hovered(ui.frame_rect(LABEL_X - 12.0, y - 4.0, WIDTH - 2.0 * (LABEL_X - LEFT) + 24.0, 48.0));
    let mut hovered = None;
    let mut track = |ui: &Ui, row: usize, y: f32| {
        if row_at(ui, y) {
            hovered = Some(row);
        }
    };

    section(ui, "Audio", 204.0);
    let rows = [234.0, 284.0, 334.0];
    volume(ui, "Master", rows[0], &mut settings.master_volume);
    volume(ui, "Music", rows[1], &mut settings.music_volume);
    volume(ui, "Effects", rows[2], &mut settings.effects_volume);
    for (i, &y) in rows.iter().enumerate() {
        track(ui, i, y);
    }
    if let Some(muted) = options(ui, "Sound", 384.0, &[(false, "On"), (true, "Muted")], settings.muted) {
        settings.muted = muted;
    }
    track(ui, 3, 384.0);

    section(ui, "Play", 448.0);
    let scrolls: Vec<(ScrollSpeed, &str)> = ScrollSpeed::ALL.iter().map(|&s| (s, s.name())).collect();
    if let Some(speed) = options(ui, "Map scrolling", 478.0, &scrolls, settings.scroll_speed) {
        settings.scroll_speed = speed;
    }
    track(ui, 4, 478.0);
    let speeds: Vec<(AnimationSpeed, &str)> = AnimationSpeed::ALL.iter().map(|&s| (s, s.name())).collect();
    if let Some(speed) = options(ui, "Animations", 528.0, &speeds, settings.animation_speed) {
        settings.animation_speed = speed;
    }
    track(ui, 5, 528.0);
    if let Some(watch) = options(ui, "Rival turns", 578.0, &[(true, "Watch"), (false, "Skip")], settings.watch_rivals) {
        settings.watch_rivals = watch;
    }
    track(ui, 6, 578.0);

    section(ui, "Display", 642.0);
    if let Some(full) = options(ui, "Window", 672.0, &[(true, "Full screen"), (false, "Window")], settings.fullscreen) {
        settings.fullscreen = full;
    }
    track(ui, 7, 672.0);

    let foot = ui.frame_rect(LEFT + 30.0, 724.0, WIDTH - 60.0, 26.0);
    let line = hovered.map_or("Settings are kept between games.", |row| about(row, settings));
    ui.text_centered(line, foot, TINY + 1.0, TAN);

    // Written once a change has settled: not on every frame of a slider's drag.
    if *settings != before {
        UNSAVED.set(true);
    }
    if UNSAVED.get() && !is_mouse_button_down(MouseButton::Left) {
        UNSAVED.set(false);
        let _ = settings.save(&save_dir());
    }
    let back = ui.button(ui.frame_rect(620.0, 762.0, 200.0, 44.0), "Back", true);
    back || is_key_pressed(KeyCode::Escape)
}
