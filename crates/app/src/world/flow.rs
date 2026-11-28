//! Turn flow: which screen comes next, and running the computer players.

use crate::app::Screen;
use realm_ai::AiStatus;
use realm_core::{Controller, PlayerId};
use realm_game::{GameError, GameSession};

/// Humans still in the game.
pub fn living_humans(session: &GameSession) -> usize {
    session.world.players.iter().filter(|p| !p.defeated && p.controller == Controller::Human).count()
}

/// The player to announce once the game is over: the winner, or, when every human has
/// fallen, the first surviving computer.
pub fn game_over(session: &GameSession) -> Option<PlayerId> {
    session.winner().or_else(|| {
        if living_humans(session) > 0 {
            return None;
        }
        session.world.players.iter().find(|p| !p.defeated).map(|p| p.id)
    })
}

/// True when the current turn needs no human input: a computer's, or a fallen player's.
pub fn needs_auto(session: &GameSession) -> bool {
    !session.is_human_turn() || session.current_player().defeated
}

/// The screen for the session as it stands, e.g. just after starting or loading.
pub fn entry_screen(session: &GameSession) -> Screen {
    if session.battle.is_some() {
        Screen::Battle
    } else if let Some(winner) = game_over(session) {
        Screen::Victory(winner)
    } else if !needs_auto(session) && living_humans(session) >= 2 {
        Screen::Handover(session.world.current_player)
    } else {
        Screen::Adventure
    }
}

/// Plays turns until a human is up, a human must fight, or the game ends.
pub fn resume(session: &mut GameSession) -> Screen {
    // A bound per call so a stalled turn cannot freeze the window; the next frame carries on.
    for _ in 0..session.world.players.len() * 2 {
        if session.battle.is_some() || game_over(session).is_some() || !needs_auto(session) {
            break;
        }
        if session.is_human_turn() {
            // A fallen human: nothing to play, just pass the turn.
            if let Err(e) = session.end_turn() {
                session.log(format!("Could not end the turn: {e}"));
                break;
            }
        } else if realm_ai::play_turn(session) == AiStatus::NeedsHumanBattle {
            return Screen::Battle;
        }
    }
    entry_screen(session)
}

/// Ends the human's turn and runs on to the next screen.
pub fn end_turn(session: &mut GameSession) -> Result<Screen, GameError> {
    session.end_turn()?;
    Ok(resume(session))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use realm_content::Content;
    use realm_game::{MapSize, NewGame, PlayerSetup};

    pub fn session(controllers: &[Controller]) -> GameSession {
        let content = Content::load_embedded().expect("content");
        let factions: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = controllers
            .iter()
            .enumerate()
            .map(|(i, &controller)| PlayerSetup {
                name: format!("P{i}"),
                faction: factions[i % factions.len()].clone(),
                controller,
            })
            .collect();
        GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 8, difficulty: Default::default(), goal: Default::default() }).expect("game")
    }

    use Controller::{Computer, Human};

    #[test]
    fn lone_human_goes_straight_to_the_map() {
        assert_eq!(entry_screen(&session(&[Human, Computer])), Screen::Adventure);
    }

    #[test]
    fn two_humans_get_a_handover() {
        assert_eq!(entry_screen(&session(&[Human, Human])), Screen::Handover(PlayerId(0)));
    }

    #[test]
    fn computer_first_starts_on_the_map_then_resumes_to_the_human() {
        let mut s = session(&[Computer, Human]);
        assert_eq!(entry_screen(&s), Screen::Adventure);
        assert!(needs_auto(&s));
        assert_eq!(resume(&mut s), Screen::Adventure);
        assert_eq!(s.world.current_player, PlayerId(1));
        assert!(!needs_auto(&s));
    }

    #[test]
    fn end_turn_runs_the_computers_back_to_the_human() {
        let mut s = session(&[Human, Computer, Computer]);
        assert_eq!(end_turn(&mut s).unwrap(), Screen::Adventure);
        assert_eq!(s.world.current_player, PlayerId(0));
        assert_eq!(s.world.date.day, 2);
    }

    #[test]
    fn end_turn_in_hot_seat_hands_over_to_the_next_human() {
        let mut s = session(&[Human, Computer, Human]);
        assert_eq!(end_turn(&mut s).unwrap(), Screen::Handover(PlayerId(2)));
    }

    #[test]
    fn sole_survivor_wins() {
        let mut s = session(&[Human, Computer]);
        s.world.players[1].defeated = true;
        assert_eq!(game_over(&s), Some(PlayerId(0)));
        assert_eq!(entry_screen(&s), Screen::Victory(PlayerId(0)));
    }

    #[test]
    fn game_ends_when_every_human_has_fallen() {
        let mut s = session(&[Human, Computer, Computer]);
        s.world.players[0].defeated = true;
        assert_eq!(game_over(&s), Some(PlayerId(1)));
        assert_eq!(resume(&mut s), Screen::Victory(PlayerId(1)));
    }

    #[test]
    fn a_human_who_fell_on_their_own_turn_is_skipped() {
        let mut s = session(&[Human, Human, Computer]);
        s.world.players[0].defeated = true;
        assert!(needs_auto(&s));
        assert_eq!(resume(&mut s), Screen::Adventure);
        assert_eq!(s.world.current_player, PlayerId(1));
    }
}
