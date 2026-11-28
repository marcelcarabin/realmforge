//! Whole games between computer players. The `sim` example runs hundreds of these; the few
//! here guard against games that stall or never end.

use realm_ai::{play_turn, AiStatus};
use realm_content::Content;
use realm_core::Controller;
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

const LAST_DAY: u32 = 200;

fn play_out(players: usize, seed: u64) {
    let content = Content::load_embedded().expect("content");
    let setup = NewGame { water: Default::default(), underground: None,
        players: content
            .factions
            .iter()
            .cycle()
            .take(players)
            .map(|f| PlayerSetup {
                name: f.name.clone(),
                faction: f.id.clone(),
                controller: Controller::Computer,
            })
            .collect(),
        size: MapSize::Small,
        seed,
        difficulty: Default::default(),
        goal: Default::default(),
    };
    let mut s = GameSession::new_game(content, &setup).expect("starts");
    while s.winner().is_none() {
        assert!(
            s.world.date.day <= LAST_DAY,
            "{players} players, seed {seed}: nobody had won by day {LAST_DAY}"
        );
        assert_eq!(play_turn(&mut s), AiStatus::TurnEnded);
        assert!(
            !s.log.iter().any(|l| l.contains("could not start")),
            "{:?}",
            s.log
        );
    }
    let winner = s.winner().expect("winner");
    assert!(s
        .world
        .players
        .iter()
        .all(|p| p.defeated == (p.id != winner)));
}

#[test]
fn two_player_games_end_with_a_winner() {
    for seed in [1000, 1001, 1002] {
        play_out(2, seed);
    }
}

#[test]
fn a_four_player_game_ends_with_a_winner() {
    play_out(4, 5001);
}
