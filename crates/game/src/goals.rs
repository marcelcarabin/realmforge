//! Scenario goals: how a game is won. Conquest (defeat every rival) always wins; the other
//! goals add a second way.

use crate::session::GameSession;
use realm_adventure::MapObject;
use realm_core::{PlayerId, Tile, TownId};
use serde::{Deserialize, Serialize};

/// Consecutive dawns a ruler must hold the capital for.
pub const HOLD_DAYS: u32 = 7;
/// Treasures a ruler's heroes must carry between them.
pub const TREASURES: usize = 5;
/// The day on which a Survival game is scored, at dawn: the end of week eight.
pub const SURVIVAL_DAY: u32 = 57;

/// How the game is won.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Goal {
    /// Defeat every rival.
    #[default]
    Conquest,
    /// Hold the capital, the town nearest the middle of the map, for [`HOLD_DAYS`] dawns.
    HoldCapital,
    /// Be first to have heroes carrying [`TREASURES`] treasures.
    TreasureHunt,
    /// Have the best score when day [`SURVIVAL_DAY`] dawns.
    Survival,
    /// A hand-made scenario's own victory and defeat (see [`crate::story`]). Not offered for
    /// random maps, so it is not in [`Goal::ALL`].
    Story,
}

impl Goal {
    pub const ALL: [Goal; 4] = [Goal::Conquest, Goal::HoldCapital, Goal::TreasureHunt, Goal::Survival];

    pub fn name(self) -> &'static str {
        match self {
            Goal::Conquest => "Conquest",
            Goal::HoldCapital => "Capital",
            Goal::TreasureHunt => "Treasure",
            Goal::Survival => "Survival",
            Goal::Story => "Scenario",
        }
    }

    /// What it takes to win, in one sentence.
    pub fn about(self) -> String {
        match self {
            Goal::Conquest => "Conquest: defeat every rival's heroes and take their towns.".into(),
            Goal::HoldCapital => format!("Hold the Capital: own the town at the heart of the map for {HOLD_DAYS} days running."),
            Goal::TreasureHunt => format!("Treasure Hunt: be first to have your heroes carry {TREASURES} treasures."),
            Goal::Survival => format!(
                "Survival: lead the realm when week {} ends. Towns count 3, heroes 1.",
                (SURVIVAL_DAY - 1) / 7
            ),
            Goal::Story => "Scenario: meet the story's own goal.".into(),
        }
    }
}

/// The goal and how far along it everyone is. Saves from before goals load as Conquest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalState {
    #[serde(default)]
    pub goal: Goal,
    /// The town to hold, for [`Goal::HoldCapital`].
    #[serde(default)]
    pub capital: Option<TownId>,
    /// Who holds the capital, and for how many dawns in a row.
    #[serde(default)]
    pub held: Option<(PlayerId, u32)>,
    /// Set once the goal has been met; it does not change after.
    #[serde(default)]
    pub won: Option<PlayerId>,
    /// The scenario's rules, for [`Goal::Story`].
    #[serde(default)]
    pub story: Option<crate::story::Story>,
}

/// One ruler's standing towards the goal, for the overview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub player: PlayerId,
    /// Progress so far, e.g. 3 of 7 days.
    pub value: u32,
    pub target: u32,
}

/// The unowned town nearest the middle of the map, or failing that any town.
pub(crate) fn central_town(session: &GameSession) -> Option<TownId> {
    let centre = Tile::new(session.world.map.width as i32 / 2, session.world.map.floor_height() as i32 / 2);
    let distance = |t: &realm_town::Town| (t.position.x - centre.x).pow(2) + (t.position.y - centre.y).pow(2);
    let free = session.towns.iter().filter(|t| t.owner.is_none()).min_by_key(|t| distance(t));
    free.or_else(|| session.towns.iter().min_by_key(|t| distance(t))).map(|t| t.id)
}

impl GameSession {
    pub fn goal(&self) -> Goal {
        self.scenario.goal.goal
    }

    /// What it takes to win this game, in a sentence or two.
    pub fn goal_about(&self) -> String {
        match self.goal() {
            Goal::Story => self.story_about(),
            goal => goal.about(),
        }
    }

    /// The capital of a Hold the Capital game.
    pub fn capital(&self) -> Option<TownId> {
        self.scenario.goal.capital.filter(|_| self.goal() == Goal::HoldCapital)
    }

    pub(crate) fn setup_goal(&mut self, goal: Goal) {
        self.scenario.goal = GoalState { goal, ..GoalState::default() };
        if goal == Goal::HoldCapital {
            let free = self.towns.iter().any(|t| t.owner.is_none());
            self.scenario.goal.capital = if free { central_town(self) } else { self.found_capital() };
        }
    }

    /// Raises an unowned town near the middle of the map, on open ground every hero can
    /// reach, garrisoned with two weeks of its creatures. Everyone knows where it stands.
    fn found_capital(&mut self) -> Option<TownId> {
        // The capital stands on the surface.
        let (w, h) = (self.world.map.width as i32, self.world.map.floor_height() as i32);
        let centre = Tile::new(w / 2, h / 2);
        // Without guards in the way, every hero must be able to walk to its gate: boats do
        // not count.
        let mut open = self.world.clone();
        open.objects.retain(|_, o| !matches!(o, MapObject::Guard { .. } | MapObject::Boat));
        let heroes: Vec<_> = self.world.heroes.iter().map(|h| (h.id, h.position)).collect();
        let world = &self.world;
        let clear = |t: Tile| world.map.passable(t) && !world.objects.contains_key(&t) && world.hero_at(t).is_none();
        let mut sites: Vec<Tile> = (0..h).flat_map(|y| (0..w).map(move |x| Tile::new(x, y))).collect();
        sites.sort_by_key(|t| ((t.x - centre.x).pow(2) + (t.y - centre.y).pow(2), t.y, t.x));
        let site = sites.into_iter().take(400).find(|&t| {
            clear(t)
                && !world.map.has_road(t)
                && t.neighbors().iter().all(|&n| clear(n))
                && heroes.iter().all(|&(id, from)| realm_adventure::path(&open, from, t, id).is_some())
        })?;
        let id = TownId(self.towns.len() as u32);
        let faction = self.content.factions.get(id.0 as usize % self.content.factions.len().max(1))?.id.clone();
        let people = self.content.faction(&faction).map_or_else(String::new, |f| f.name.clone());
        let mut town = realm_town::Town::new(id, format!("Heartstone ({people})"), faction, site, None);
        self.grant_start_buildings(&mut town);
        for (unit, count) in std::mem::take(&mut town.available) {
            town.garrison.add(&unit, crate::difficulty::scale_count(2 * count, self.difficulty.guard_percent()));
        }
        self.towns.push(town);
        self.world.objects.insert(site, MapObject::Town(id));
        let players: Vec<_> = self.world.players.iter().map(|p| p.id).collect();
        for p in players {
            self.world.reveal(p, site, 2);
        }
        Some(id)
    }

    /// Treasures carried by `player`'s heroes.
    pub fn treasures_of(&self, player: PlayerId) -> usize {
        self.world.heroes.iter().filter(|h| h.owner == player).map(|h| h.artifacts.len()).sum()
    }

    /// Survival score: three per town, one per hero.
    pub fn score_of(&self, player: PlayerId) -> u32 {
        let towns = self.towns.iter().filter(|t| t.owner == Some(player)).count() as u32;
        let heroes = self.world.heroes.iter().filter(|h| h.owner == player).count() as u32;
        3 * towns + heroes
    }

    /// Who has met the goal, other than by conquest.
    pub(crate) fn goal_winner(&self) -> Option<PlayerId> {
        if let Some(won) = self.scenario.goal.won {
            return Some(won);
        }
        if self.goal() == Goal::Story {
            return self.story_winner();
        }
        if self.goal() == Goal::TreasureHunt {
            return self
                .world
                .players
                .iter()
                .filter(|p| !p.defeated)
                .find(|p| self.treasures_of(p.id) >= TREASURES)
                .map(|p| p.id);
        }
        None
    }

    /// Counts the dawn for the capital and scores a Survival game when its day comes.
    pub(crate) fn goal_new_day(&mut self) {
        if self.scenario.goal.won.is_some() {
            return;
        }
        match self.goal() {
            Goal::HoldCapital => {
                let owner = self.capital().and_then(|id| self.town(id)).and_then(|t| t.owner);
                let held = match (owner, self.scenario.goal.held) {
                    (Some(p), Some((q, days))) if p == q => Some((p, days + 1)),
                    (Some(p), _) => Some((p, 1)),
                    (None, _) => None,
                };
                self.scenario.goal.held = held;
                if let Some((p, days)) = held {
                    if days >= HOLD_DAYS {
                        self.scenario.goal.won = Some(p);
                        let name = self.world.player(p).map(|p| p.name.clone()).unwrap_or_default();
                        self.log(format!("{name} has held the capital for {HOLD_DAYS} days!"));
                    }
                }
            }
            Goal::Survival if self.world.date.day >= SURVIVAL_DAY => {
                let best = self
                    .world
                    .players
                    .iter()
                    .filter(|p| !p.defeated)
                    .max_by_key(|p| (self.score_of(p.id), p.resources.gold, std::cmp::Reverse(p.id.0)))
                    .map(|p| p.id);
                self.scenario.goal.won = best;
                if let Some(p) = best {
                    let name = self.world.player(p).map(|p| p.name.clone()).unwrap_or_default();
                    self.log(format!("The time is up: {name} leads the realm."));
                }
            }
            _ => {}
        }
    }

    /// Every ruler's progress towards the goal, in turn order. Empty for Conquest.
    pub fn goal_standings(&self) -> Vec<Standing> {
        let alive = self.world.players.iter().filter(|p| !p.defeated);
        match self.goal() {
            Goal::Conquest => Vec::new(),
            Goal::HoldCapital => alive
                .map(|p| Standing {
                    player: p.id,
                    value: self.scenario.goal.held.filter(|(q, _)| *q == p.id).map_or(0, |(_, d)| d),
                    target: HOLD_DAYS,
                })
                .collect(),
            Goal::TreasureHunt => alive
                .map(|p| Standing { player: p.id, value: self.treasures_of(p.id) as u32, target: TREASURES as u32 })
                .collect(),
            Goal::Survival => alive.map(|p| Standing { player: p.id, value: self.score_of(p.id), target: 0 }).collect(),
            // Only the human works towards a scenario's aim, and only gold can be counted.
            Goal::Story => match self.story().map(|s| &s.aim) {
                Some(&crate::story::Aim::Gold(gold)) => alive
                    .filter(|p| p.controller == realm_core::Controller::Human)
                    .map(|p| Standing { player: p.id, value: u32::try_from(p.resources.gold).unwrap_or(0), target: u32::try_from(gold).unwrap_or(u32::MAX) })
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    /// A short line on the goal and how `viewer` stands, for the adventure screen.
    pub fn goal_line(&self, viewer: PlayerId) -> String {
        let mine = self.goal_standings().into_iter().find(|s| s.player == viewer);
        let best_rival = self
            .goal_standings()
            .into_iter()
            .filter(|s| s.player != viewer)
            .map(|s| s.value)
            .max()
            .unwrap_or(0);
        let value = mine.map_or(0, |s| s.value);
        match self.goal() {
            Goal::Conquest => "Goal: defeat every rival".into(),
            Goal::HoldCapital => {
                let town = self.capital().and_then(|id| self.town(id)).map_or("the capital".to_string(), |t| short_name(&t.name));
                match self.scenario.goal.held {
                    Some((p, days)) if p == viewer => format!("Goal: hold {town} - yours, {days}/{HOLD_DAYS} days"),
                    Some((p, days)) => {
                        let who = self.world.player(p).map_or(String::new(), |p| p.name.clone());
                        format!("Goal: hold {town} - {who} holds it, {days}/{HOLD_DAYS} days")
                    }
                    None => format!("Goal: hold {town} for {HOLD_DAYS} days - unclaimed"),
                }
            }
            Goal::TreasureHunt => format!("Goal: {TREASURES} treasures - you {value}, best rival {best_rival}"),
            Goal::Survival => {
                let left = SURVIVAL_DAY.saturating_sub(self.world.date.day);
                format!("Goal: lead in {left} days - score {value}, best rival {best_rival}")
            }
            Goal::Story => self.story_line(),
        }
    }

    /// Why the game was won, for the victory screen.
    pub fn victory_reason(&self) -> Option<String> {
        if self.goal() == Goal::Story {
            return self.story_reason();
        }
        let won = self.scenario.goal.won.or_else(|| self.goal_winner())?;
        let name = self.world.player(won).map_or(String::new(), |p| p.name.clone());
        Some(match self.goal() {
            Goal::Conquest | Goal::Story => return None,
            Goal::HoldCapital => format!("{name} held the capital for {HOLD_DAYS} days."),
            Goal::TreasureHunt => format!("{name} gathered {TREASURES} treasures."),
            Goal::Survival => format!("{name} led the realm when time ran out."),
        })
    }

    /// The tile of the capital, for the computer players.
    pub fn capital_tile(&self) -> Option<Tile> {
        self.capital().and_then(|id| self.town(id)).map(|t| t.position)
    }
}

/// "Name (Faction)" without the faction.
fn short_name(name: &str) -> String {
    name.split(" (").next().unwrap_or(name).to_string()
}
