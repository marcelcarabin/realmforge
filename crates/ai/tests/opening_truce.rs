//! On a small four-player map every neighbour is a day's march away: the computer must still
//! leave a passive human alone through the opening days.

use realm_ai::{play_turn, AiStatus};
use realm_content::Content;
use realm_core::Controller;
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

fn four_players(seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = (0..4)
        .map(|i| {
            let f = &content.factions[i % content.factions.len()];
            let controller = if i == 0 { Controller::Human } else { Controller::Computer };
            PlayerSetup { name: format!("P{i}"), faction: f.id.clone(), controller }
        })
        .collect();
    let setup = NewGame {
        water: Default::default(),
        underground: None,
        players,
        size: MapSize::Small,
        seed,
        difficulty: Default::default(),
        goal: Default::default(),
    };
    GameSession::new_game(content, &setup).expect("game starts")
}

#[test]
fn a_passive_human_is_not_attacked_in_the_opening() {
    for seed in 0..6 {
        let mut s = four_players(seed);
        while s.world.date.day <= 14 {
            if s.is_human_turn() {
                s.end_turn().expect("end turn");
                continue;
            }
            let status = play_turn(&mut s);
            assert_eq!(status, AiStatus::TurnEnded, "seed {seed}: attacked on day {}", s.world.date.day);
        }
    }
}
