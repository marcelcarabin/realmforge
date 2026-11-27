//! Immediate-mode buttons, panels and text, plus the shared colour theme.

use macroquad::prelude::*;

/// Layouts are authored for this size and scaled to the window.
pub const DESIGN_W: f32 = 1440.0;
pub const DESIGN_H: f32 = 900.0;

pub const BACKDROP: Color = Color::new(0.07, 0.07, 0.11, 1.0);
pub const PANEL: Color = Color::new(0.13, 0.12, 0.17, 1.0);
pub const PANEL_LIGHT: Color = Color::new(0.20, 0.18, 0.25, 1.0);
pub const TRIM: Color = Color::new(0.62, 0.49, 0.28, 1.0);
pub const INK: Color = Color::new(0.93, 0.89, 0.78, 1.0);
pub const FAINT: Color = Color::new(0.60, 0.57, 0.52, 1.0);
pub const ACCENT: Color = Color::new(0.97, 0.76, 0.30, 1.0);
pub const GOOD: Color = Color::new(0.45, 0.85, 0.40, 1.0);
pub const BAD: Color = Color::new(0.90, 0.45, 0.38, 1.0);

/// How much the design frame is scaled to fit the window.
pub fn layout_scale() -> f32 {
    (screen_width() / DESIGN_W).min(screen_height() / DESIGN_H).max(0.1)
}

/// This frame's input and the layout scale.
pub struct Ui {
    pub mouse: Vec2,
    /// An unclaimed left press. The first widget under it consumes it.
    pub click: bool,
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
        let fill = match (selected, lit && self.hovered(r)) {
            (true, _) => Color::new(0.42, 0.31, 0.16, 1.0),
            (false, true) => Color::new(0.31, 0.27, 0.36, 1.0),
            (false, false) => PANEL_LIGHT,
        };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        let trim = if selected { ACCENT } else if lit { TRIM } else { Color::new(0.32, 0.30, 0.30, 1.0) };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, self.s(2.0), trim);
        self.text_centered(label, r, 20.0, if lit || selected { INK } else { FAINT });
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
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, self.s(2.0), TRIM);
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
