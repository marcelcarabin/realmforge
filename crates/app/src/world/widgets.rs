//! Immediate-mode buttons, panels, text and sprites, dressed by the sprite atlas and
//! [`crate::style`].

use super::digits;
use crate::sprites::{ButtonState, SpriteRef, Sprites};
use crate::style::{self, CREAM, GOLD, INK};
use macroquad::prelude::*;

/// Layouts are authored for this size and scaled to the window.
pub const DESIGN_W: f32 = 1440.0;
pub const DESIGN_H: f32 = 900.0;

/// Text sizes in design units. Pixelify Sans is drawn on about 11 pixels per em and
/// Jacquard 12 on 21, so on a 2x display these land on (or next to) whole font pixels.
pub const SMALL: f32 = 17.0;
pub const BODY: f32 = 22.0;
pub const HEADING: f32 = 32.0;

/// How much the design frame is scaled to fit the window.
pub fn layout_scale() -> f32 {
    (screen_width() / DESIGN_W).min(screen_height() / DESIGN_H).max(0.1)
}

/// `r` moved and sized to whole pixels.
pub fn snap(r: Rect) -> Rect {
    Rect::new(r.x.round(), r.y.round(), r.w.round(), r.h.round())
}

#[derive(Clone, Copy)]
enum Face {
    Body,
    Title,
}

/// This frame's input, the layout scale and the art.
pub struct Ui<'a> {
    pub art: &'a Sprites,
    pub mouse: Vec2,
    /// An unclaimed left press. The first widget under it consumes it.
    pub click: bool,
    /// The left button is held.
    pub down: bool,
    pub scale: f32,
    /// Characters typed this frame; backspace arrives as `\u{8}`.
    pub typed: Vec<char>,
}

impl<'a> Ui<'a> {
    pub fn gather(art: &'a Sprites) -> Self {
        // Drain every frame so that map keys never pile up in a later text field.
        let mut typed: Vec<char> = std::iter::from_fn(get_char_pressed)
            .filter(|c| !c.is_control())
            .collect();
        if is_key_pressed(KeyCode::Backspace) {
            typed.push('\u{8}');
        }
        Self {
            art,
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

    /// The whole-number sprite scale nearest to `design` screen pixels per art pixel.
    pub fn art_scale(&self, design: f32) -> f32 {
        (design * self.scale).round().max(1.0)
    }

    /// A rectangle in the design frame, which is centred in the window.
    pub fn frame_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let left = (screen_width() - self.s(DESIGN_W)) / 2.0;
        let top = (screen_height() - self.s(DESIGN_H)) / 2.0;
        snap(Rect::new(left + self.s(x), top + self.s(y), self.s(w), self.s(h)))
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

    // --- Sprites ---------------------------------------------------------------------------

    /// A sprite with its top-left corner at `at`, snapped to whole pixels.
    pub fn sprite(&self, sprite: &SpriteRef<'_>, at: Vec2, scale: f32, time: f32, tint: Color) {
        self.art.draw_sprite(sprite, at.x.round(), at.y.round(), scale, time, tint);
    }

    /// A sprite centred on `centre`, at `scale` design pixels per art pixel.
    pub fn icon(&self, sprite: &SpriteRef<'_>, centre: Vec2, scale: f32, time: f32) {
        let scale = self.art_scale(scale);
        self.sprite(sprite, centre - sprite.size * scale / 2.0, scale, time, WHITE);
    }

    /// A sprite standing with the middle of its foot at `foot`, over its own flat shadow.
    pub fn standing(&self, sprite: &SpriteRef<'_>, foot: Vec2, scale: f32, time: f32) {
        let scale = self.art_scale(scale);
        let size = sprite.size * scale;
        self.shadow(foot - vec2(0.0, scale), size.x * 0.42);
        self.sprite(sprite, foot - vec2(size.x / 2.0, size.y), scale, time, WHITE);
    }

    /// A soft oval on the ground.
    pub fn shadow(&self, centre: Vec2, radius: f32) {
        style::ground_shadow(centre.round(), radius);
    }

    // --- Surfaces --------------------------------------------------------------------------

    /// A wooden panel.
    pub fn panel(&self, r: Rect) {
        let r = snap(r);
        self.art.draw_panel(r);
        let edge = 6.0;
        if r.w > 2.0 * edge && r.h > 2.0 * edge {
            draw_rectangle(r.x + edge, r.y + edge, r.w - 2.0 * edge, r.h - 2.0 * edge, style::PANEL_SHADE);
        }
    }

    /// A box recessed into a panel.
    pub fn row(&self, r: Rect) {
        style::well(snap(r), self.art_scale(2.0));
    }

    // --- Buttons ---------------------------------------------------------------------------

    /// A button's face without a label; returns the colour its label should have and how
    /// far the label sinks.
    fn face(&self, r: Rect, lit: bool, selected: bool) -> (Color, f32) {
        let r = snap(r);
        let hover = lit && self.hovered(r);
        let held = hover && self.down;
        let state = match (held, hover) {
            (true, _) => ButtonState::Pressed,
            (false, true) => ButtonState::Hover,
            _ => ButtonState::Normal,
        };
        self.art.draw_button(r, state);
        let sink = if held { self.s(2.0).round() } else { 0.0 };
        if !lit {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.20, 0.12, 0.09, 0.66));
            return (Color::new(0.80, 0.72, 0.60, 0.75), sink);
        }
        if selected {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.99, 0.72, 0.18, 0.42));
            style::gold_edge(r, self.art_scale(2.0));
        } else if hover {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 0.80, 0.30, 0.20));
        }
        (INK, sink)
    }

    fn draw_button(&self, r: Rect, label: &str, lit: bool, selected: bool, size: f32) {
        let (ink, sink) = self.face(r, lit, selected);
        let face = Rect::new(r.x + self.s(6.0), r.y + sink - self.s(1.0), r.w - self.s(12.0), r.h);
        self.centered(label, face, size, ink, false);
    }

    fn label_size(&self, r: Rect) -> f32 {
        if r.h < self.s(34.0) { SMALL } else { BODY }
    }

    /// A button that only responds while `enabled`.
    pub fn button(&mut self, r: Rect, label: &str, enabled: bool) -> bool {
        self.draw_button(r, label, enabled, false, self.label_size(r));
        enabled && self.take_click(r)
    }

    /// A button that looks unavailable when not `ready` but still responds, so that the rules
    /// can say why.
    pub fn soft_button(&mut self, r: Rect, label: &str, ready: bool) -> bool {
        self.draw_button(r, label, ready, false, self.label_size(r));
        self.take_click(r)
    }

    /// One option of a group.
    pub fn choice(&mut self, r: Rect, label: &str, selected: bool) -> bool {
        self.draw_button(r, label, true, selected, self.label_size(r));
        self.take_click(r)
    }

    /// A list entry: a button carrying a sprite and a left-aligned name.
    pub fn entry(&mut self, r: Rect, sprite: &SpriteRef<'_>, label: &str, selected: bool) -> bool {
        let (ink, sink) = self.face(r, true, selected);
        let icon = self.art_scale(2.0);
        let at = vec2(r.x + self.s(4.0), r.y + (r.h - sprite.size.y * icon) / 2.0 + sink);
        self.sprite(sprite, at, icon, 0.0, WHITE);
        let x = at.x + sprite.size.x * icon + self.s(4.0);
        self.text_fit(label, x, r.y + r.h / 2.0 + self.s(5.0) + sink, SMALL, ink, r.x + r.w - x - self.s(5.0));
        self.take_click(r)
    }

    // --- Text ------------------------------------------------------------------------------

    fn font(&self, face: Face) -> Option<&Font> {
        match face {
            Face::Body => self.art.body_font(),
            Face::Title => self.art.title_font(),
        }
    }

    fn font_px(&self, size: f32) -> u16 {
        self.s(size).round().clamp(1.0, 400.0) as u16
    }

    fn measure(&self, face: Face, text: &str, size: f32) -> f32 {
        measure_text(text, self.font(face), self.font_px(size), 1.0).width
    }

    fn put(&self, face: Face, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let font_size = self.font_px(size);
        let params = || TextParams { font: self.font(face), font_size, color, ..Default::default() };
        let (mut x, y) = (x.round(), y.round());
        if matches!(face, Face::Title) {
            draw_text_ex(text, x, y, params());
            return;
        }
        for run in digits::runs(text) {
            if run.starts_with(|c: char| c.is_ascii_digit()) {
                for c in run.chars() {
                    let advance = self.measure(face, c.encode_utf8(&mut [0; 4]), size);
                    digits::draw(c as u8 - b'0', x, y, f32::from(font_size), advance, color);
                    x += advance;
                }
            } else {
                draw_text_ex(run, x, y, params());
                x += self.measure(face, run, size);
            }
        }
    }

    /// Light text gets a hard drop shadow; dark text is left clean.
    fn shadowed(&self, face: Face, text: &str, x: f32, y: f32, size: f32, color: Color) {
        if color.r + color.g + color.b > 1.4 {
            let drop = self.s((size / 20.0).round().max(1.0));
            let shade = Color::new(0.06, 0.03, 0.03, 0.85 * color.a);
            self.put(face, text, x + drop, y + drop, size, shade);
        }
        self.put(face, text, x, y, size, color);
    }

    /// `text` cut short with dots until it is at most `max_width` pixels wide.
    fn shortened(&self, face: Face, text: &str, size: f32, max_width: f32) -> String {
        if self.measure(face, text, size) <= max_width {
            return text.to_string();
        }
        let mut short: String = text.to_string();
        while !short.is_empty() && self.measure(face, &format!("{short}.."), size) > max_width {
            short.pop();
        }
        format!("{}..", short.trim_end())
    }

    /// Body text with its baseline at `y`; `size` is in design units.
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        self.shadowed(Face::Body, text, x, y, size, color);
    }

    pub fn width_of(&self, text: &str, size: f32) -> f32 {
        self.measure(Face::Body, text, size)
    }

    /// Body text shortened to fit `max_width` pixels.
    pub fn text_fit(&self, text: &str, x: f32, y: f32, size: f32, color: Color, max_width: f32) {
        let text = self.shortened(Face::Body, text, size, max_width);
        self.text(&text, x, y, size, color);
    }

    /// Body text ending at `right`.
    pub fn text_right(&self, text: &str, right: f32, y: f32, size: f32, color: Color) {
        self.text(text, right - self.width_of(text, size), y, size, color);
    }

    fn centered(&self, text: &str, r: Rect, size: f32, color: Color, shadow: bool) {
        let text = self.shortened(Face::Body, text, size, r.w);
        let x = r.x + (r.w - self.width_of(&text, size)) / 2.0;
        let y = r.y + r.h / 2.0 + self.s(size) * 0.30;
        if shadow {
            self.shadowed(Face::Body, &text, x, y, size, color);
        } else {
            self.put(Face::Body, &text, x, y, size, color);
        }
    }

    pub fn text_centered(&self, text: &str, r: Rect, size: f32, color: Color) {
        self.centered(text, r, size, color, true);
    }

    /// A gold section heading in the title face, baseline at `y`.
    pub fn heading(&self, text: &str, x: f32, y: f32, size: f32, max_width: f32) {
        let text = self.shortened(Face::Title, text, size, max_width);
        self.shadowed(Face::Title, &text, x, y, size, GOLD);
    }

    /// Large centred lettering in the title face over a thick shadow.
    pub fn display(&self, text: &str, r: Rect, size: f32, color: Color) {
        let text = self.shortened(Face::Title, text, size, r.w);
        let x = r.x + (r.w - self.measure(Face::Title, &text, size)) / 2.0;
        let y = r.y + r.h / 2.0 + self.s(size) * 0.28;
        let drop = self.s((size / 21.0).max(1.5)).round();
        let outline = Color::new(0.08, 0.04, 0.05, 1.0);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (1.0, 1.0), (0.0, 2.0)] {
            self.put(Face::Title, &text, x + dx * drop, y + dy * drop, size, outline);
        }
        self.put(Face::Title, &text, x, y, size, color);
    }

    /// A small label beside the pointer, kept inside `bounds`.
    pub fn tooltip(&self, lines: &[String], bounds: Rect) {
        let Some(widest) = lines.iter().map(|l| self.width_of(l, SMALL)).reduce(f32::max) else {
            return;
        };
        let (w, h) = (widest + self.s(24.0), self.s(14.0 + 20.0 * lines.len() as f32));
        let x = (self.mouse.x + self.s(16.0)).min(bounds.right() - w).max(bounds.x);
        let y = (self.mouse.y + self.s(18.0)).min(bounds.bottom() - h).max(bounds.y);
        let r = snap(Rect::new(x, y, w, h));
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.10, 0.06, 0.06, 0.95));
        style::gold_edge(r, self.art_scale(1.0));
        for (i, line) in lines.iter().enumerate() {
            let color = if i == 0 { CREAM } else { style::TAN };
            self.text(line, r.x + self.s(12.0), r.y + self.s(22.0 + 20.0 * i as f32), SMALL, color);
        }
    }
}
