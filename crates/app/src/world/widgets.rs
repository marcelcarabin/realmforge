//! Immediate-mode buttons, panels and text, dressed by [`crate::style`]. Pictures are drawn
//! through [`super::paint`].

use crate::art::Art;
use crate::audio::{cue, Sfx};
use crate::style::{self, Fonts, Look, CREAM, GOLD, TAN};
use macroquad::prelude::*;

thread_local! {
    /// The slider being dragged, by where it stands on screen.
    static SLIDING: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// Layouts are authored for this size and scaled to the window.
pub const DESIGN_W: f32 = 1440.0;
pub const DESIGN_H: f32 = 900.0;

/// Text sizes in design units (Alegreya Sans for text, its small caps for headings).
pub const TINY: f32 = 16.0;
pub const SMALL: f32 = 19.0;
pub const BODY: f32 = 23.0;
pub const HEADING: f32 = 30.0;

/// How much the design frame is scaled to fit the window.
pub fn layout_scale() -> f32 {
    (screen_width() / DESIGN_W).min(screen_height() / DESIGN_H).max(0.1) * UI_SHRINK
}

/// Everything outside battles is drawn at this share of the size that would fill the
/// window with the design frame: text and dialogs at a calmer size, with room around them.
pub const UI_SHRINK: f32 = 0.85;

/// `r` moved and sized to whole pixels.
pub fn snap(r: Rect) -> Rect {
    Rect::new(r.x.round(), r.y.round(), r.w.round(), r.h.round())
}

/// Splits `text` into at most two lines of at most `width` pixels where words allow.
pub fn two_lines(ui: &Ui, text: &str, size: f32, width: f32) -> (String, String) {
    let mut first = String::new();
    let mut rest = String::new();
    for word in text.split_whitespace() {
        let joined = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
        if rest.is_empty() && (first.is_empty() || ui.width_of(&joined, size) <= width) {
            first = joined;
        } else {
            if !rest.is_empty() {
                rest.push(' ');
            }
            rest.push_str(word);
        }
    }
    (first, rest)
}

#[derive(Clone, Copy)]
enum Face {
    Body,
    Title,
}

/// The pointer set aside while a dialog covers the screen.
pub struct Pointer {
    mouse: Vec2,
    click: bool,
}

/// This frame's input, the layout scale and the art.
pub struct Ui<'a> {
    /// The painted art.
    pub art: &'a Art,
    fonts: Fonts,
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
    pub fn gather(art: &'a Art) -> Self {
        // Drain every frame so that map keys never pile up in a later text field.
        let mut typed: Vec<char> = std::iter::from_fn(get_char_pressed)
            .filter(|c| !c.is_control())
            .collect();
        if is_key_pressed(KeyCode::Backspace) {
            typed.push('\u{8}');
        }
        Self {
            art,
            fonts: style::fonts(),
            mouse: super::inspect::pointer(),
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

    /// `design` units as a whole number of screen pixels, at least one: for fine lines.
    pub fn line(&self, design: f32) -> f32 {
        (design * self.scale).round().max(1.0)
    }

    /// The window's size in design units: at least the design frame, larger along one axis
    /// when the window has another shape.
    pub fn window(&self) -> Vec2 {
        vec2(screen_width(), screen_height()) / self.scale
    }

    /// A rectangle given in design units from the window's top-left corner.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        snap(Rect::new(self.s(x), self.s(y), self.s(w), self.s(h)))
    }

    /// A rectangle in the design frame, which is centred in the window.
    pub fn frame_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let left = (screen_width() - self.s(DESIGN_W)) / 2.0;
        let top = (screen_height() - self.s(DESIGN_H)) / 2.0;
        snap(Rect::new(left + self.s(x), top + self.s(y), self.s(w), self.s(h)))
    }

    /// Hides the pointer and its click from whatever is drawn until [`Ui::unshield`], so
    /// that nothing under a dialog responds.
    pub fn shield(&mut self) -> Pointer {
        let held = Pointer { mouse: self.mouse, click: self.click };
        self.mouse = vec2(-10_000.0, -10_000.0);
        self.click = false;
        held
    }

    pub fn unshield(&mut self, pointer: Pointer) {
        self.mouse = pointer.mouse;
        self.click = pointer.click;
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

    // --- Surfaces --------------------------------------------------------------------------

    /// A framed walnut panel.
    pub fn panel(&self, r: Rect) {
        style::wood_panel(snap(r), self.scale);
    }

    /// A box recessed into a panel.
    pub fn row(&self, r: Rect) {
        style::well(snap(r), self.line(2.0));
    }

    // --- Buttons ---------------------------------------------------------------------------

    /// A button's face without a label; returns the colour its label should have and how
    /// far the label sinks.
    fn face(&self, r: Rect, lit: bool, selected: bool) -> (Color, f32) {
        let hover = lit && self.hovered(r);
        let held = hover && self.down;
        let look = style::button_look(lit, hover, held, selected);
        style::plaque(snap(r), look, self.scale);
        let sink = if held { self.s(2.0).round() } else { 0.0 };
        let ink = match look {
            Look::Dull => Color { a: 0.55, ..TAN },
            Look::Hover | Look::Chosen => Color::new(1.0, 0.97, 0.86, 1.0),
            _ => CREAM,
        };
        (ink, sink)
    }

    fn draw_button(&self, r: Rect, label: &str, lit: bool, selected: bool, size: f32) {
        let (ink, sink) = self.face(r, lit, selected);
        let face = Rect::new(r.x + self.s(6.0), r.y + sink - self.s(1.0), r.w - self.s(12.0), r.h);
        self.centered(label, face, size, ink, true);
    }

    fn label_size(&self, r: Rect) -> f32 {
        if r.h < self.s(30.0) {
            TINY
        } else if r.h < self.s(42.0) {
            SMALL
        } else {
            BODY
        }
    }

    /// A button that only responds while `enabled`.
    pub fn button(&mut self, r: Rect, label: &str, enabled: bool) -> bool {
        self.draw_button(r, label, enabled, false, self.label_size(r));
        let pressed = enabled && self.take_click(r);
        self.clicked(pressed)
    }

    /// A small square button with a speaker on it, struck through while sound is muted.
    /// A click asks for sound to be toggled.
    pub fn sound_button(&mut self, r: Rect) {
        self.draw_button(r, "", true, false, self.label_size(r));
        let muted = crate::audio::muted();
        let (c, u) = (r.center(), r.w / 28.0);
        let ink = if muted { TAN } else { CREAM };
        let body = c + vec2(-5.0 * u, 0.0);
        draw_rectangle(body.x - 3.0 * u, body.y - 3.0 * u, 4.0 * u, 6.0 * u, ink);
        draw_triangle(body + vec2(0.0, -3.0 * u), body + vec2(5.0 * u, -7.0 * u), body + vec2(5.0 * u, 7.0 * u), ink);
        draw_triangle(body + vec2(0.0, -3.0 * u), body + vec2(5.0 * u, 7.0 * u), body + vec2(0.0, 3.0 * u), ink);
        let right = c + vec2(4.0 * u, 0.0);
        if muted {
            let red = Color::new(0.85, 0.25, 0.18, 1.0);
            draw_line(right.x - 1.0 * u, right.y - 4.0 * u, right.x + 7.0 * u, right.y + 4.0 * u, 1.8 * u, red);
            draw_line(right.x - 1.0 * u, right.y + 4.0 * u, right.x + 7.0 * u, right.y - 4.0 * u, 1.8 * u, red);
        } else {
            for radius in [3.0, 6.5] {
                draw_arc(right.x - 2.0 * u, right.y, 16, radius * u, -50.0, 1.6 * u, 100.0, ink);
            }
        }
        if self.take_click(r) {
            crate::audio::request_mute_toggle();
            self.clicked(true);
        }
    }

    fn clicked(&self, pressed: bool) -> bool {
        if pressed {
            cue(Sfx::Click);
        }
        pressed
    }

    /// A button that looks unavailable when not `ready` but still responds, so that the rules
    /// can say why.
    pub fn soft_button(&mut self, r: Rect, label: &str, ready: bool) -> bool {
        self.draw_button(r, label, ready, false, self.label_size(r));
        let pressed = self.take_click(r);
        self.clicked(pressed)
    }

    /// One option of a group.
    pub fn choice(&mut self, r: Rect, label: &str, selected: bool) -> bool {
        self.draw_button(r, label, true, selected, self.label_size(r));
        let pressed = self.take_click(r);
        self.clicked(pressed)
    }

    /// A [`choice`](Self::choice) with its label at `size`.
    pub fn choice_sized(&mut self, r: Rect, label: &str, selected: bool, size: f32) -> bool {
        self.draw_button(r, label, true, selected, size);
        let pressed = self.take_click(r);
        self.clicked(pressed)
    }

    /// A slider from 0 to 1: a recessed groove filled with gold up to `value`, and a brass
    /// knob. Press anywhere on it and drag; returns the value as it now stands.
    pub fn slider(&mut self, r: Rect, value: f32) -> f32 {
        let key = (r.x.round() as i32, r.y.round() as i32);
        if self.take_click(r) {
            SLIDING.with(|s| s.set(Some(key)));
        }
        let sliding = SLIDING.with(|s| {
            if !self.down {
                s.set(None);
            }
            s.get() == Some(key)
        });
        let knob_r = r.h * 0.42;
        let (left, right) = (r.x + knob_r, r.right() - knob_r);
        let mut value = value.clamp(0.0, 1.0);
        if sliding {
            // The real pointer: dragging may run past the slider's ends.
            let x = mouse_position().0;
            value = ((x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
        }
        let groove_h = (r.h * 0.34).round().max(4.0);
        let groove = snap(Rect::new(r.x, r.center().y - groove_h / 2.0, r.w, groove_h));
        self.row(groove);
        let inset = self.line(2.0);
        let fill_w = (left - r.x) + (right - left) * value - inset;
        if fill_w > 0.0 {
            let fill = Rect::new(groove.x + inset, groove.y + inset, fill_w, groove.h - 2.0 * inset);
            style::gradient_across(fill, style::mix(style::BRASS, style::OUTLINE, 0.35), GOLD);
        }
        let centre = vec2(left + (right - left) * value, r.center().y);
        let lit = sliding || self.hovered(r);
        style::soft_ellipse(centre + vec2(0.0, self.s(2.5)), knob_r * 1.15, knob_r * 0.9, Color::new(0.0, 0.0, 0.0, 0.45));
        draw_circle(centre.x, centre.y, knob_r, style::OUTLINE);
        draw_circle(centre.x, centre.y, knob_r - self.line(1.5), if lit { GOLD } else { style::BRASS });
        draw_circle(centre.x, centre.y, knob_r * 0.45, style::mix(style::BRASS, style::OUTLINE, 0.45));
        draw_circle(centre.x - knob_r * 0.28, centre.y - knob_r * 0.32, knob_r * 0.2, style::faded(CREAM, 0.75));
        value
    }

    /// A list entry: a button carrying a picture and a left-aligned name. `picture` draws into
    /// the square it is given.
    pub fn entry(&mut self, r: Rect, label: &str, selected: bool, picture: impl FnOnce(&Ui, Rect)) -> bool {
        let (ink, sink) = self.face(r, true, selected);
        let side = r.h - self.s(8.0);
        let square = Rect::new(r.x + self.s(5.0), r.y + self.s(4.0) + sink, side, side);
        picture(self, square);
        let x = square.right() + self.s(7.0);
        self.text_fit(label, x, r.y + r.h / 2.0 + self.s(6.0) + sink, SMALL, ink, r.right() - x - self.s(6.0));
        let pressed = self.take_click(r);
        self.clicked(pressed)
    }

    // --- Text ------------------------------------------------------------------------------

    fn font(&self, face: Face) -> Option<&Font> {
        match face {
            Face::Body => self.fonts.body.as_ref(),
            Face::Title => self.fonts.title.as_ref(),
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
        draw_text_ex(text, x.round(), y.round(), params());
    }

    /// Light text gets a drop shadow; dark text is left clean.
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

    /// Body text broken into lines of at most `max_width` pixels, `lines` at most (the last
    /// one shortened if it still does not fit). Returns how many lines were drawn.
    /// `text` broken into lines of at most `max_width` pixels where words allow.
    pub fn wrap(&self, text: &str, size: f32, max_width: f32) -> Vec<String> {
        let mut rows: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match rows.last_mut() {
                Some(row) if self.width_of(&format!("{row} {word}"), size) <= max_width => {
                    row.push(' ');
                    row.push_str(word);
                }
                _ => rows.push(word.to_string()),
            }
        }
        rows
    }

    pub fn text_wrapped(&self, text: &str, at: Vec2, size: f32, color: Color, max_width: f32, lines: usize) -> usize {
        let (x, y) = (at.x, at.y);
        let mut rows: Vec<String> = Vec::new();
        let mut words = text.split_whitespace().peekable();
        while words.peek().is_some() {
            let mut row = String::new();
            while let Some(word) = words.peek() {
                let wider = if row.is_empty() { (*word).to_string() } else { format!("{row} {word}") };
                if !row.is_empty() && self.width_of(&wider, size) > max_width {
                    break;
                }
                row = wider;
                words.next();
            }
            if rows.len() + 1 == lines {
                let rest: Vec<&str> = words.by_ref().collect();
                if !rest.is_empty() {
                    row = format!("{row} {}", rest.join(" "));
                }
            }
            rows.push(row);
        }
        let step = self.s(size) * 1.15;
        for (i, row) in rows.iter().enumerate() {
            self.text_fit(row, x, y + step * i as f32, size, color, max_width);
        }
        rows.len()
    }

    /// Body text ending at `right`.
    pub fn text_right(&self, text: &str, right: f32, y: f32, size: f32, color: Color) {
        self.text(text, right - self.width_of(text, size), y, size, color);
    }

    pub fn title_width(&self, text: &str, size: f32) -> f32 {
        self.measure(Face::Title, text, size)
    }

    /// Heading-face text centred in `r`, in any colour.
    pub fn title_centered(&self, text: &str, r: Rect, size: f32, color: Color) {
        let text = self.shortened(Face::Title, text, size, r.w);
        let x = r.x + (r.w - self.measure(Face::Title, &text, size)) / 2.0;
        self.shadowed(Face::Title, &text, x, r.y + r.h / 2.0 + self.s(size) * 0.32, size, color);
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

    /// Body text centred in `r` without a shadow, as ink lies on parchment.
    pub fn ink_centered(&self, text: &str, r: Rect, size: f32, color: Color) {
        self.centered(text, r, size, color, false);
    }

    /// Heading-face text centred in `r` without a shadow.
    pub fn ink_title(&self, text: &str, r: Rect, size: f32, color: Color) {
        let text = self.shortened(Face::Title, text, size, r.w);
        let x = r.x + (r.w - self.measure(Face::Title, &text, size)) / 2.0;
        self.put(Face::Title, &text, x, r.y + r.h / 2.0 + self.s(size) * 0.32, size, color);
    }

    pub fn text_centered(&self, text: &str, r: Rect, size: f32, color: Color) {
        self.centered(text, r, size, color, true);
    }

    /// A gold section heading in the title face, baseline at `y`.
    pub fn heading(&self, text: &str, x: f32, y: f32, size: f32, max_width: f32) {
        let text = self.shortened(Face::Title, text, size, max_width);
        self.shadowed(Face::Title, &text, x, y, size, GOLD);
    }

    /// Large centred lettering in the title face over a dark outline.
    pub fn display(&self, text: &str, r: Rect, size: f32, color: Color) {
        let text = self.shortened(Face::Title, text, size, r.w);
        let x = r.x + (r.w - self.measure(Face::Title, &text, size)) / 2.0;
        let y = r.y + r.h / 2.0 + self.s(size) * 0.28;
        let drop = self.s((size / 36.0).max(1.2));
        let outline = Color::new(0.08, 0.04, 0.03, 1.0);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.8, 0.8), (-0.8, 0.8), (0.0, 1.8)] {
            self.put(Face::Title, &text, x + dx * drop, y + dy * drop, size, outline);
        }
        self.put(Face::Title, &text, x, y, size, color);
    }

    /// Gilt lettering for the game's name and other great occasions: widely spaced capitals
    /// of the heading face, lit from above, on a deep outline over a soft shadow.
    pub fn logo(&self, text: &str, r: Rect, size: f32) {
        let tracking = self.s(size * 0.035);
        let extra = tracking * text.chars().count().saturating_sub(1) as f32;
        let x = r.x + (r.w - self.measure(Face::Title, text, size) - extra) / 2.0;
        let y = r.y + r.h / 2.0 + self.s(size) * 0.28;
        let step = self.s(size / 56.0).max(1.0);
        let rgb = |r, g, b| Color::from_rgba(r, g, b, 255);
        for (reach, alpha) in [(4.2, 0.07), (3.0, 0.10), (2.0, 0.16)] {
            self.ringed(text, vec2(x, y + step * 2.4), size, tracking, step * reach, Color::new(0.0, 0.0, 0.0, alpha));
        }
        self.ringed(text, vec2(x, y + step * 0.6), size, tracking, step * 1.9, rgb(36, 15, 6));
        self.ringed(text, vec2(x, y + step * 0.4), size, tracking, step * 0.9, rgb(122, 76, 24));
        // The bevel: a lit upper edge and a shaded lower one around the gold.
        self.spaced(text, vec2(x, y + step * 0.9), size, tracking, rgb(176, 112, 34));
        self.spaced(text, vec2(x, y - step * 0.7), size, tracking, rgb(255, 247, 208));
        self.spaced(text, vec2(x, y), size, tracking, rgb(244, 196, 90));
    }

    fn spaced(&self, text: &str, at: Vec2, size: f32, tracking: f32, color: Color) {
        let mut x = at.x;
        let mut buffer = [0u8; 4];
        for letter in text.chars() {
            let letter: &str = letter.encode_utf8(&mut buffer);
            self.put(Face::Title, letter, x, at.y, size, color);
            x += self.measure(Face::Title, letter, size) + tracking;
        }
    }

    fn ringed(&self, text: &str, at: Vec2, size: f32, tracking: f32, reach: f32, color: Color) {
        for i in 0..16 {
            let angle = i as f32 / 16.0 * std::f32::consts::TAU;
            self.spaced(text, at + vec2(angle.cos(), angle.sin()) * reach, size, tracking, color);
        }
    }

    /// A small label beside the pointer, kept inside `bounds`.
    pub fn tooltip(&self, lines: &[String], bounds: Rect) {
        // An inspection card takes the tooltip's place while the right button is held.
        if super::inspect::held() {
            return;
        }
        let Some(widest) = lines.iter().map(|l| self.width_of(l, SMALL)).reduce(f32::max) else {
            return;
        };
        let (w, h) = (widest + self.s(24.0), self.s(14.0 + 20.0 * lines.len() as f32));
        let x = (self.mouse.x + self.s(16.0)).min(bounds.right() - w).max(bounds.x);
        let y = (self.mouse.y + self.s(18.0)).min(bounds.bottom() - h).max(bounds.y);
        let r = snap(Rect::new(x, y, w, h));
        style::drop_shadow(r, self.s(6.0), self.s(8.0), 0.45);
        style::round_rect(r, self.s(6.0), Color::new(0.14, 0.09, 0.06, 0.97), Color::new(0.07, 0.045, 0.035, 0.97));
        style::round_ring(r, self.s(6.0), self.line(1.6), style::BRASS, style::BRASS_DARK);
        for (i, line) in lines.iter().enumerate() {
            let color = if i == 0 { CREAM } else { style::TAN };
            self.text(line, r.x + self.s(12.0), r.y + self.s(22.0 + 20.0 * i as f32), SMALL, color);
        }
    }
}
