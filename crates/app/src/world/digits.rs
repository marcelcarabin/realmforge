//! Numerals. The body face draws 2 and 5 as near mirror images of an S, which will not do in
//! a game full of numbers, so digits are set in these 5 x 7 pixel figures instead, spaced as
//! the face spaces its own.

use macroquad::prelude::*;

/// One row per entry, the leftmost pixel in the highest of the five bits.
const GLYPHS: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
    [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

/// The height of the body face's capitals, in ems.
const CAP_HEIGHT: f32 = 0.63;

/// Splits `text` into runs that are either all digits or have none.
pub fn runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut digits = None;
    for (i, c) in text.char_indices() {
        let digit = c.is_ascii_digit();
        if digits.is_some_and(|was| was != digit) {
            runs.push(&text[start..i]);
            start = i;
        }
        digits = Some(digit);
    }
    if start < text.len() {
        runs.push(&text[start..]);
    }
    runs
}

/// Draws one digit in a box `advance` wide with its baseline at `y`, for lettering of `size`
/// pixels. Each dot is a whole number of physical pixels.
pub fn draw(digit: u8, x: f32, y: f32, size: f32, advance: f32, color: Color) {
    let Some(glyph) = GLYPHS.get(usize::from(digit)) else { return };
    let dpi = screen_dpi_scale().max(1.0);
    let dot = (size * CAP_HEIGHT / 7.0 * dpi).round().max(1.0) / dpi;
    let left = ((x + (advance - 5.0 * dot) / 2.0) * dpi).round() / dpi;
    let top = ((y - 7.0 * dot) * dpi).round() / dpi;
    for (row, bits) in glyph.iter().enumerate() {
        for column in 0..5 {
            if bits & (0b10000 >> column) != 0 {
                draw_rectangle(left + column as f32 * dot, top + row as f32 * dot, dot, dot, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_splits_between_letters_and_digits() {
        assert_eq!(runs("Dmg 12-3x"), ["Dmg ", "12", "-", "3", "x"]);
        assert_eq!(runs("2500"), ["2500"]);
        assert_eq!(runs("none"), ["none"]);
        assert!(runs("").is_empty());
    }

    #[test]
    fn every_digit_has_its_own_five_wide_figure() {
        let distinct: std::collections::HashSet<_> = GLYPHS.iter().collect();
        assert_eq!(distinct.len(), 10);
        assert!(GLYPHS.iter().flatten().all(|&row| row < 32));
    }
}
