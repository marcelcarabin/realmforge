//! Session state added on top of the core rules: the goal, the week's event and each ruler's
//! running account for the turn summary. All of it loads empty from older saves.

use crate::events::WeekState;
use crate::difficulty::Difficulty;
use crate::goals::GoalState;
use crate::session::{GameError, GameSession, NewGame};
use realm_content::{load_scenarios, Content};
use crate::summary::Chronicle;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scenario {
    #[serde(default)]
    pub goal: GoalState,
    #[serde(default)]
    pub week: WeekState,
    #[serde(default)]
    pub chronicle: Chronicle,
    /// Seeds the weekly events, apart from the session's own sequence.
    #[serde(default)]
    pub seed: u64,
    /// How the game was begun, so that it can be begun again. Older saves have none.
    #[serde(default)]
    pub origin: Option<Origin>,
}

/// Everything needed to rebuild a game's first day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    /// A random map with this setup.
    Random(NewGame),
    /// The shipped scenario of this id.
    Scenario { id: String, difficulty: Difficulty },
}

impl GameSession {
    /// How this game was begun; `None` for games saved before this was kept.
    pub fn origin(&self) -> Option<&Origin> {
        self.scenario.origin.as_ref()
    }

    /// The first day of the game `origin` describes, as it first was.
    pub fn from_origin(content: Content, origin: &Origin) -> Result<GameSession, GameError> {
        match origin {
            Origin::Random(setup) => GameSession::new_game(content, setup),
            Origin::Scenario { id, difficulty } => {
                let def = load_scenarios(&content)
                    .map_err(|e| GameError::Setup(e.to_string()))?
                    .into_iter()
                    .find(|d| &d.id == id)
                    .ok_or_else(|| GameError::Setup(format!("no scenario `{id}`")))?;
                GameSession::new_scenario(content, &def, *difficulty)
            }
        }
    }
}
