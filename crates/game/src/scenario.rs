//! Session state added on top of the core rules: the goal, the week's event and each ruler's
//! running account for the turn summary. All of it loads empty from older saves.

use crate::events::WeekState;
use crate::goals::GoalState;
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
}
