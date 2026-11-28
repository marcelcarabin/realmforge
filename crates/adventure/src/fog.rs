//! Fog of war: what each player has explored.

use realm_core::Tile;
use serde::{Deserialize, Serialize};

/// How far a hero sees.
pub const HERO_SIGHT: i32 = 5;
/// How far an owned town sees.
pub const TOWN_SIGHT: i32 = 7;

/// How far `hero` sees: Scouting widens it.
pub fn hero_sight(hero: &realm_core::Hero) -> i32 {
    HERO_SIGHT + 2 * i32::from(hero.skill_rank(realm_core::SkillKind::Scouting))
}

/// Bitset of explored tiles. Once seen, a tile stays seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visibility {
    width: u32,
    height: u32,
    bits: Vec<u64>,
}

impl Visibility {
    pub fn new(width: u32, height: u32) -> Self {
        let words = (width as usize * height as usize).div_ceil(64);
        Self {
            width,
            height,
            bits: vec![0; words],
        }
    }

    fn index(&self, at: Tile) -> Option<usize> {
        let x = u32::try_from(at.x).ok().filter(|&x| x < self.width)?;
        let y = u32::try_from(at.y).ok().filter(|&y| y < self.height)?;
        Some(y as usize * self.width as usize + x as usize)
    }

    pub fn is_visible(&self, at: Tile) -> bool {
        self.index(at).is_some_and(|i| {
            self.bits
                .get(i / 64)
                .is_some_and(|w| w & (1 << (i % 64)) != 0)
        })
    }

    /// Uncovers a rounded disc around `center`.
    pub fn reveal(&mut self, center: Tile, radius: i32) {
        self.reveal_rows(center, radius, i32::MIN..i32::MAX);
    }

    /// Like [`Visibility::reveal`], but only within `rows`: sight does not pass from one
    /// layer of the map to another.
    pub fn reveal_rows(&mut self, center: Tile, radius: i32, rows: std::ops::Range<i32>) {
        for dy in -radius..=radius {
            if !rows.contains(&(center.y + dy)) {
                continue;
            }
            for dx in -radius..=radius {
                if dx * dx + dy * dy > radius * radius + radius {
                    continue;
                }
                if let Some(i) = self.index(Tile::new(center.x + dx, center.y + dy)) {
                    if let Some(word) = self.bits.get_mut(i / 64) {
                        *word |= 1 << (i % 64);
                    }
                }
            }
        }
    }
}
