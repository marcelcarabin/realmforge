//! Battlefield geometry: a 15x11 rectangle of pointy-top hexes.
//!
//! The rectangle is described in "odd rows shifted right" offset coordinates (column, row);
//! everything else uses the axial [`Hex`].

use rand::Rng;
use rand_chacha::ChaCha8Rng;
use realm_core::Hex;

/// Columns on the battlefield.
pub const WIDTH: i32 = 15;
/// Rows on the battlefield.
pub const HEIGHT: i32 = 11;
pub(crate) const CELLS: usize = (WIDTH * HEIGHT) as usize;

/// Columns that may hold obstacles, leaving both deployment zones clear.
const OBSTACLE_COLUMNS: std::ops::RangeInclusive<i32> = 3..=11;
/// Minimum hex distance between obstacles, so even two-hex creatures can always get around.
const OBSTACLE_SPACING: u32 = 3;

/// Axial coordinate of the hex at `col`, `row`.
pub fn from_offset(col: i32, row: i32) -> Hex {
    Hex::new(col - (row - (row & 1)) / 2, row)
}

/// `(col, row)` of an axial coordinate.
pub fn to_offset(hex: Hex) -> (i32, i32) {
    (hex.q + (hex.r - (hex.r & 1)) / 2, hex.r)
}

/// True when the hex is on the battlefield.
pub fn in_bounds(hex: Hex) -> bool {
    if !(0..HEIGHT).contains(&hex.r) || !(-HEIGHT..WIDTH + HEIGHT).contains(&hex.q) {
        return false;
    }
    (0..WIDTH).contains(&to_offset(hex).0)
}

/// Every hex on the field, row by row.
pub fn all_hexes() -> impl Iterator<Item = Hex> {
    (0..HEIGHT).flat_map(|row| (0..WIDTH).map(move |col| from_offset(col, row)))
}

/// Dense index of an in-bounds hex.
pub(crate) fn index(hex: Hex) -> usize {
    let (col, row) = to_offset(hex);
    (row * WIDTH + col) as usize
}

/// Rows of the fort's wall that are solid; the rest are gates.
const WALL_ROWS: [i32; 6] = [1, 2, 3, 7, 8, 9];
/// Column the fort's wall runs down, in front of the defender.
const WALL_COLUMN: i32 = 11;
/// Random obstacles this far east or further are cleared from a fortified field, so that
/// none can block a gate.
pub(crate) const CLEARED_FOR_WALLS: i32 = WALL_COLUMN - 2;

/// The wall of a fortified town.
pub(crate) fn wall_hexes() -> Vec<Hex> {
    WALL_ROWS
        .iter()
        .map(|&row| from_offset(WALL_COLUMN, row))
        .collect()
}

/// Scatters 4 to 8 spaced-out obstacles over the middle of the field.
pub(crate) fn random_obstacles(rng: &mut ChaCha8Rng) -> Vec<Hex> {
    let wanted = rng.gen_range(4..=8);
    let mut obstacles: Vec<Hex> = Vec::new();
    for _ in 0..200 {
        if obstacles.len() == wanted {
            break;
        }
        let hex = from_offset(rng.gen_range(OBSTACLE_COLUMNS), rng.gen_range(0..HEIGHT));
        if obstacles
            .iter()
            .all(|o| o.distance(hex) >= OBSTACLE_SPACING)
        {
            obstacles.push(hex);
        }
    }
    obstacles.sort();
    obstacles
}
