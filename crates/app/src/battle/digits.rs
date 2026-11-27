//! Chunky pixel numerals for stack counts. The body font's 2 and 5 are too easily misread
//! at plaque size, and a count has to be right at a glance.

use macroquad::prelude::*;

/// Source pixels per glyph.
const WIDE: usize = 4;
const TALL: usize = 6;

/// Rows of each numeral, top first, the high bit leftmost.
const GLYPHS: [[u8; TALL]; 10] = [
    [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110],
    [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0111],
    [0b1110, 0b0001, 0b0001, 0b0110, 0b1000, 0b1111],
    [0b1110, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110],
    [0b1001, 0b1001, 0b1111, 0b0001, 0b0001, 0b0001],
    [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1110],
    [0b0110, 0b1000, 0b1110, 0b1001, 0b1001, 0b0110],
    [0b1111, 0b0001, 0b0010, 0b0010, 0b0100, 0b0100],
    [0b0110, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110],
    [0b0110, 0b1001, 0b1001, 0b0111, 0b0001, 0b0110],
];

fn numerals(value: i64) -> Vec<usize> {
    value
        .max(0)
        .to_string()
        .bytes()
        .map(|b| usize::from(b - b'0'))
        .collect()
}

/// Size of `value` drawn with `pixel` screen pixels per source pixel.
pub fn size(value: i64, pixel: f32) -> Vec2 {
    let count = numerals(value).len() as f32;
    vec2(
        (count * (WIDE + 1) as f32 - 1.0) * pixel,
        TALL as f32 * pixel,
    )
}

/// Draws `value` centred on `centre`.
pub fn draw(value: i64, centre: Vec2, pixel: f32, color: Color) {
    let at = (centre - size(value, pixel) * 0.5).round();
    for (i, digit) in numerals(value).into_iter().enumerate() {
        let left = at.x + (i * (WIDE + 1)) as f32 * pixel;
        for (row, bits) in GLYPHS[digit].iter().enumerate() {
            for col in 0..WIDE {
                if bits & (1 << (WIDE - 1 - col)) != 0 {
                    draw_rectangle(
                        left + col as f32 * pixel,
                        at.y + row as f32 * pixel,
                        pixel,
                        pixel,
                        color,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_numeral_is_different() {
        for (i, glyph) in GLYPHS.iter().enumerate() {
            assert!(!GLYPHS[i + 1..].contains(glyph), "{i}");
            assert!(glyph.iter().all(|row| *row < 1 << WIDE), "{i}");
        }
    }

    #[test]
    fn numbers_grow_by_a_glyph_and_a_gap_per_digit() {
        assert_eq!(size(7, 2.0), vec2(8.0, 12.0));
        assert_eq!(size(140, 2.0), vec2(28.0, 12.0));
        assert_eq!(size(-3, 1.0), size(0, 1.0));
    }
}
