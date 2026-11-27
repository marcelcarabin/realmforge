//! Immediate-mode buttons, panels and text, dressed by [`super::style`].

use super::style::{self, Look};
use macroquad::prelude::*;

/// Layouts are authored for this size and scaled to the window.
pub const DESIGN_W: f32 = 1440.0;
pub const DESIGN_H: f32 = 900.0;

/// How much the design frame is scaled to fit the window.
pub fn layout_scale() -> f32 {
    (screen_width() / DESIGN_W).min(screen_height() / DESIGN_H).max(0.1)
}

/// This frame's input and the layout scale.
pub struct Ui {
    pub mouse: Vec2,
    /// An unclaimed left press. The first widget under it consumes it.
    pub click: bool,
    /// The left button is held.
    pub down: bool,
    pub scale: f32,
    /// Characters typed this frame; backspace arrives as `\u{8}`.
    pub typed: Vec<char>,
}

impl Ui {
    pub fn gather() -> Self {
        // Drain every frame so that map keys never pile up in a later text field.
        let mut typed: Vec<char> = std::iter::from_fn(get_char_pressed)
            .filter(|c| !c.is_control())
            .collect();
        if is_key_pressed(KeyCode::Backspace) {
            typed.push('\u{8}');
        }
        Self {
            mouse: mouse_position().into(),
            click: is_mouse_button_pressed(MouseButton::Left),
            down: is_mouse_button_down(MouseButton::Left),
            scale: layout_scale(),
            typed,
        }
    }

    /// A design-space length in window pixels.
    pub fn s(&self, length: f32) -> f32 {
        length * self.scale
    }

    /// A rectangle in the design frame, which is centred in the window.
    pub fn frame_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let left = (screen_width() - self.s(DESIGN_W)) / 2.0;
        let top = (screen_height() - self.s(DESIGN_H)) / 2.0;
        Rect::new(left + self.s(x), top + self.s(y), self.s(w), self.s(h))
    }

    pub fn hovered(&self, r: Rect) -> bool {
        r.contains(self.mouse)
    }

    /// Claims this frame's click if it landed in `r`.
    pub fn take_click(&mut self, r: Rect) -> bool {
        let hit = self.click && self.hovered(r);
        if hit {
            self.click = false;
        }
        hit
    }

    fn draw_button(&self, r: Rect, label: &str, lit: bool, selected: bool) {
        let look = style::button_look(lit, self.hovered(r), self.down, selected);
        style::plaque(r, look, self.scale);
        let color = if look == Look::Dull { style::PARCHMENT_SHADE } else { style::CREAM };
        let sink = if look == Look::Pressed { self.s(2.0) } else { 0.0 };
        let face = Rect::new(r.x + self.s(10.0), r.y + sink, r.w - self.s(20.0), r.h);
        self.title(label, face, 20.0, color);
    }

    /// A button that only responds while `enabled`.
    pub fn button(&mut self, r: Rect, label: &str, enabled: bool) -> bool {
        self.draw_button(r, label, enabled, false);
        enabled && self.take_click(r)
    }

    /// A button that looks unavailable when not `ready` but still responds, so that the rules
    /// can say why.
    pub fn soft_button(&mut self, r: Rect, label: &str, ready: bool) -> bool {
        self.draw_button(r, label, ready, false);
        self.take_click(r)
    }

    /// One option of a group.
    pub fn choice(&mut self, r: Rect, label: &str, selected: bool) -> bool {
        self.draw_button(r, label, true, selected);
        self.take_click(r)
    }

    pub fn panel(&self, r: Rect) {
        style::panel(r, self.scale);
    }

    /// A line or box set into parchment.
    pub fn row(&self, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, style::PARCHMENT_SHADE);
        draw_rectangle(r.x, r.y, r.w, self.s(2.0), Color { a: 0.30, ..style::BRASS_DARK });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, self.s(1.5), Color { a: 0.65, ..style::BRASS_DARK });
    }

    /// Centred text over a dark drop shadow.
    pub fn title(&self, text: &str, r: Rect, size: f32, color: Color) {
        let drop = self.s((size * 0.05).max(1.5));
        let shadow = Rect::new(r.x + drop, r.y + drop, r.w, r.h);
        self.text_centered(text, shadow, size, Color::new(0.05, 0.02, 0.0, 0.55));
        self.text_centered(text, r, size, color);
    }

    /// A left-aligned section heading with its baseline at `y`.
    pub fn heading(&self, text: &str, x: f32, y: f32, size: f32, max_width: f32) {
        let drop = self.s(1.5);
        self.text_fit(text, x + drop, y + drop, size, Color::new(0.20, 0.10, 0.02, 0.35), max_width);
        self.text_fit(text, x, y, size, style::RUBRIC, max_width);
    }

    /// Text with its baseline at `y`; `size` is in design units.
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text(text, x, y, self.s(size), color);
    }

    pub fn width_of(&self, text: &str, size: f32) -> f32 {
        measure_text(text, None, self.s(size) as u16, 1.0).width
    }

    /// Text shortened to fit `max_width` pixels.
    pub fn text_fit(&self, text: &str, x: f32, y: f32, size: f32, color: Color, max_width: f32) {
        if self.width_of(text, size) <= max_width {
            self.text(text, x, y, size, color);
            return;
        }
        let mut short: String = text.to_string();
        while !short.is_empty() && self.width_of(&format!("{short}.."), size) > max_width {
            short.pop();
        }
        self.text(&format!("{short}.."), x, y, size, color);
    }

    pub fn text_centered(&self, text: &str, r: Rect, size: f32, color: Color) {
        let width = self.width_of(text, size).min(r.w);
        let y = r.y + r.h / 2.0 + self.s(size) * 0.28;
        self.text_fit(text, r.x + (r.w - width) / 2.0, y, size, color, r.w);
    }

    /// Word-wraps `text` into lines of at most `max_width`, at most `max_lines` of them.
    pub fn text_wrapped(&self, text: &str, at: Vec2, size: f32, color: Color, max_width: f32, max_lines: usize) {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last().map_or("", String::as_str);
            let joined = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if self.width_of(&joined, size) <= max_width || line.is_empty() {
                if let Some(last) = lines.last_mut() {
                    *last = joined;
                }
            } else {
                lines.push(word.to_string());
            }
        }
        for (i, line) in lines.iter().take(max_lines).enumerate() {
            self.text_fit(line, at.x, at.y + self.s(size) * 0.95 * i as f32, size, color, max_width);
        }
    }
}
