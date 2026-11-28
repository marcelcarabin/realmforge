//! The New Game choices, before they become a game.

use realm_core::{Controller, FactionId};
use realm_adventure::Water;
use realm_game::{Difficulty, Goal, MapSize, NewGame, PlayerSetup};

pub const MIN_SEATS: usize = 2;
pub const MAX_SEATS: usize = 4;
pub const SEAT_NAMES: [&str; MAX_SEATS] = ["Crimson", "Azure", "Amber", "Violet"];
/// Longest typed seed: every 19-digit number fits in a `u64`.
const SEED_DIGITS: usize = 19;

#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub controller: Controller,
    /// Index into the content's faction list; one past its end (or more) means a faction
    /// drawn at random when the game starts.
    pub faction: usize,
}

#[derive(Clone, Debug)]
pub struct NewGameForm {
    pub seats: Vec<Seat>,
    pub size: MapSize,
    pub difficulty: Difficulty,
    pub goal: Goal,
    /// How much of the map is water.
    pub water: Water,
    /// Whether a medium or large map gets an underground.
    pub underground: bool,
    /// Digits only; empty means a random seed.
    pub seed: String,
}

impl Default for NewGameForm {
    fn default() -> Self {
        Self {
            seats: vec![
                Seat { controller: Controller::Human, faction: 0 },
                Seat { controller: Controller::Computer, faction: 1 },
            ],
            size: MapSize::Small,
            difficulty: Difficulty::Normal,
            goal: Goal::Conquest,
            water: Water::Normal,
            underground: true,
            seed: String::new(),
        }
    }
}

impl NewGameForm {
    pub fn set_seat_count(&mut self, count: usize) {
        let count = count.clamp(MIN_SEATS, MAX_SEATS);
        while self.seats.len() < count {
            let faction = self.seats.len();
            self.seats.push(Seat { controller: Controller::Computer, faction });
        }
        self.seats.truncate(count);
    }

    /// Feeds one typed character to the seed field.
    pub fn type_seed(&mut self, c: char) {
        if c.is_ascii_digit() && self.seed.len() < SEED_DIGITS {
            self.seed.push(c);
        } else if c == '\u{8}' || c == '\u{7f}' {
            self.seed.pop();
        }
    }

    pub fn to_setup(&self, factions: &[FactionId], random_seed: u64) -> Result<NewGame, String> {
        if factions.is_empty() {
            return Err("No factions are available.".into());
        }
        if !self.seats.iter().any(|s| s.controller == Controller::Human) {
            return Err("At least one seat must be Human.".into());
        }
        let seed = if self.seed.is_empty() {
            random_seed
        } else {
            self.seed.parse().map_err(|_| "The seed must be a number.".to_string())?
        };
        let players = self
            .seats
            .iter()
            .zip(SEAT_NAMES)
            .enumerate()
            .map(|(i, (seat, name))| PlayerSetup {
                name: name.into(),
                faction: factions[pick_faction(seat.faction, factions.len(), seed, i)].clone(),
                controller: seat.controller,
            })
            .collect();
        Ok(NewGame { water: self.water, underground: Some(self.underground), players, size: self.size, seed, difficulty: self.difficulty, goal: self.goal })
    }
}

/// The faction index for a seat: its choice, or for "Random" one drawn from the game's seed
/// (so a typed seed brings the same factions again).
fn pick_faction(choice: usize, count: usize, seed: u64, seat: usize) -> usize {
    if choice < count {
        return choice;
    }
    let mut h = seed ^ (seat as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h % count as u64) as usize
}

#[cfg(test)]
mod tests {
    #[test]
    fn random_seats_draw_a_faction_from_the_seed() {
        assert_eq!(super::pick_faction(1, 3, 5, 0), 1);
        let drawn: Vec<usize> = (0..40).map(|s| super::pick_faction(3, 3, s, 0)).collect();
        assert!(drawn.iter().all(|&f| f < 3));
        assert!((0..3).all(|f| drawn.contains(&f)), "every faction comes up");
        assert_eq!(super::pick_faction(3, 3, 9, 1), super::pick_faction(3, 3, 9, 1));
    }

    use super::*;

    fn factions() -> Vec<FactionId> {
        vec![FactionId::new("a"), FactionId::new("b"), FactionId::new("c")]
    }

    #[test]
    fn seat_count_stays_between_two_and_four() {
        let mut f = NewGameForm::default();
        f.set_seat_count(9);
        assert_eq!(f.seats.len(), 4);
        assert_eq!(f.seats[3].controller, Controller::Computer);
        f.set_seat_count(0);
        assert_eq!(f.seats.len(), 2);
    }

    #[test]
    fn seed_field_takes_digits_and_backspace() {
        let mut f = NewGameForm::default();
        for c in "4x2 7".chars() {
            f.type_seed(c);
        }
        assert_eq!(f.seed, "427");
        f.type_seed('\u{8}');
        assert_eq!(f.seed, "42");
        for _ in 0..40 {
            f.type_seed('9');
        }
        assert_eq!(f.seed.len(), SEED_DIGITS);
    }

    #[test]
    fn typed_seed_wins_over_random() {
        let mut f = NewGameForm::default();
        assert_eq!(f.to_setup(&factions(), 99).unwrap().seed, 99);
        f.seed = "1234".into();
        assert_eq!(f.to_setup(&factions(), 99).unwrap().seed, 1234);
    }

    #[test]
    fn setup_names_seats_and_maps_factions() {
        let setup = NewGameForm::default().to_setup(&factions(), 1).unwrap();
        assert_eq!(setup.players[0].name, "Crimson");
        assert_eq!(setup.players[1].faction, FactionId::new("b"));
        assert_eq!(setup.goal, Goal::Conquest, "conquest unless another goal is chosen");
        let f = NewGameForm { goal: Goal::TreasureHunt, ..Default::default() };
        assert_eq!(f.to_setup(&factions(), 1).unwrap().goal, Goal::TreasureHunt);
    }

    #[test]
    fn needs_a_human_and_factions() {
        let mut f = NewGameForm::default();
        assert!(f.to_setup(&[], 1).is_err());
        f.seats[0].controller = Controller::Computer;
        assert!(f.to_setup(&factions(), 1).is_err());
    }
}
