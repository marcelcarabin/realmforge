//! Playing a hand-made scenario: building its first day, and judging its victory and defeat.

use crate::difficulty::{percent_of, scale_count, Difficulty};
use crate::goals::{Goal, GoalState};
use crate::session::{GameError, GameSession};
use realm_adventure::{Map, MapObject, Terrain, World};
use realm_content::{Content, Defeat, ScenarioDef, Site, Victory, TERRAIN_KEY};
use realm_core::{Army, Attribute, BuildingId, Controller, HeroId, Player, PlayerId, Resources, Stack, Tile, TownId};
use realm_town::Town;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The human of every scenario.
const HERO_SEAT: PlayerId = PlayerId(0);
const DAYS_A_WEEK: u32 = 7;

/// The ground each [`TERRAIN_KEY`] character stands for, in the same order.
const GROUND: [Terrain; 8] = [
    Terrain::Grass,
    Terrain::Forest,
    Terrain::Hills,
    Terrain::Sand,
    Terrain::Snow,
    Terrain::Swamp,
    Terrain::Water,
    Terrain::Mountain,
];

/// What must be done to win a scenario.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    HoldTown(TownId),
    Gold(i64),
    /// The named guard on `at`.
    Guardian { at: Tile, name: String },
}

/// A running scenario's own rules, kept in the save with the goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Story {
    pub title: String,
    pub aim: Aim,
    /// The hero who must stay on the map.
    #[serde(default)]
    pub keep_hero: Option<HeroId>,
    /// That hero's first name, still wanted once they have fallen.
    #[serde(default)]
    pub keep_name: String,
    /// The aim must be met by the end of this week.
    #[serde(default)]
    pub last_week: Option<u32>,
    /// Who beat the guardian.
    #[serde(default)]
    pub slain_by: Option<PlayerId>,
}

/// How a scenario stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Won,
    HeroLost,
    Forestalled,
    TimeUp,
}

fn map_of(def: &ScenarioDef) -> Result<Map, GameError> {
    let mut map = Map::filled(def.width() as u32, def.height() as u32, Terrain::Grass);
    for (y, row) in def.terrain.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let ground = TERRAIN_KEY.find(c).and_then(|i| GROUND.get(i)).ok_or_else(|| GameError::Setup(format!("unknown ground `{c}`")))?;
            map.set_terrain(Tile::new(x as i32, y as i32), *ground);
        }
    }
    for tile in def.road_tiles() {
        map.set_road(tile, true);
    }
    Ok(map)
}

fn object_of(site: &Site, difficulty: Difficulty) -> MapObject {
    use realm_adventure::AttributeKind;
    match site {
        Site::Mine(kind) => MapObject::Mine { kind: *kind, owner: None },
        Site::Pile(kind, amount) => MapObject::Pile { kind: *kind, amount: *amount },
        Site::Chest(gold) => MapObject::Chest { gold: *gold },
        Site::Shrine(attribute, amount) => MapObject::Shrine {
            attribute: match attribute {
                Attribute::Might => AttributeKind::Might,
                Attribute::Ward => AttributeKind::Ward,
                Attribute::Arcana => AttributeKind::Arcana,
                Attribute::Lore => AttributeKind::Lore,
            },
            amount: *amount,
        },
        Site::Guard(unit, count) => MapObject::Guard { unit: unit.clone(), count: scale_count(*count, difficulty.guard_percent()) },
        Site::Relic(artifact) => MapObject::Relic { artifact: artifact.clone() },
        Site::Lair(unit) => MapObject::Lair { unit: unit.clone(), available: 0, owner: None },
        Site::TradingPost => MapObject::TradingPost,
        Site::Observatory => MapObject::Observatory { seen_by: Vec::new() },
        Site::Wellspring => MapObject::Wellspring { drawn: Vec::new() },
    }
}

fn add_stacks(army: &mut Army, stacks: &[Stack], percent: u32) {
    for s in stacks {
        army.add(&s.unit, scale_count(s.count, percent));
    }
}

impl GameSession {
    /// Begins the scenario `def`. The same scenario and difficulty give the same first day.
    pub fn new_scenario(content: Content, def: &ScenarioDef, difficulty: Difficulty) -> Result<GameSession, GameError> {
        def.validate(&content).map_err(|e| GameError::Setup(e.to_string()))?;
        let human = |i: usize| def.players.get(i).is_some_and(|p| p.controller == Controller::Human);
        let players = def
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| Player {
                id: PlayerId(i as u8),
                name: p.name.clone(),
                faction: p.faction.clone(),
                controller: p.controller,
                resources: percent_of(p.resources, difficulty.start_percent(human(i))),
                defeated: false,
            })
            .collect();
        let mut objects: HashMap<Tile, MapObject> = def.sites.iter().map(|(at, site)| (*at, object_of(site, difficulty))).collect();
        objects.extend(def.towns.iter().enumerate().map(|(i, t)| (t.at, MapObject::Town(TownId(i as u32)))));
        let world = World::new(map_of(def)?, objects, players);
        let mut session = GameSession::blank(content, world, def.seed, difficulty);
        session.refresh_sites();

        for (i, t) in def.towns.iter().enumerate() {
            let owner = t.owner.map(|o| PlayerId(o as u8));
            let mut town = Town::new(TownId(i as u32), t.name.clone(), t.faction.clone(), t.at, owner);
            session.grant_start_buildings(&mut town);
            session.grant_buildings(&mut town, &t.buildings)?;
            if owner.is_none() {
                for (unit, count) in std::mem::take(&mut town.available) {
                    town.garrison.add(&unit, scale_count(count, difficulty.guard_percent()));
                }
            }
            // A rival's defenders grow with the difficulty as its armies do.
            let percent = t.owner.map_or(difficulty.guard_percent(), |o| difficulty.army_percent(human(o)));
            add_stacks(&mut town.garrison, &t.garrison, percent);
            session.towns.push(town);
        }

        let mut first_hero = None;
        for (i, p) in def.players.iter().enumerate() {
            let mut army = Army::default();
            add_stacks(&mut army, &p.army, difficulty.army_percent(human(i)));
            let hero = session
                .content
                .hero(&p.hero)
                .cloned()
                .ok_or_else(|| GameError::Setup(format!("unknown hero {}", p.hero)))?;
            let id = session.place_hero(PlayerId(i as u8), hero, p.start, army)?;
            first_hero.get_or_insert(id);
        }

        let aim = match &def.victory {
            Victory::CaptureTown(name) => Aim::HoldTown(
                session.towns.iter().find(|t| &t.name == name).map(|t| t.id).ok_or(GameError::UnknownTown)?,
            ),
            Victory::GatherGold(gold) => Aim::Gold(*gold),
            Victory::SlayGuardian { at, name } => Aim::Guardian { at: *at, name: name.clone() },
        };
        let keep_name = first_hero.map_or_else(String::new, |id| session.hero_name(id));
        let keep_name = keep_name.split_whitespace().next().unwrap_or_default().to_string();
        let story = Story {
            title: def.title.clone(),
            aim,
            keep_hero: first_hero.filter(|_| def.defeat.contains(&Defeat::LoseHero)),
            keep_name,
            last_week: def.defeat.iter().find_map(|d| match d {
                Defeat::TimeRunsOut { week } => Some(*week),
                Defeat::LoseHero => None,
            }),
            slain_by: None,
        };
        session.scenario.goal = GoalState { goal: Goal::Story, story: Some(story), ..GoalState::default() };
        session.scenario.origin = Some(crate::scenario::Origin::Scenario { id: def.id.clone(), difficulty });
        session.begin_day_one(format!("Day 1. {}.", def.title));
        Ok(session)
    }

    /// Stands `buildings` in `town` at no cost, in order.
    fn grant_buildings(&self, town: &mut Town, buildings: &[BuildingId]) -> Result<(), GameError> {
        let rules = self.rules();
        let free = Resources { gold: i64::MAX / 4, timber: i64::MAX / 4, stone: i64::MAX / 4, aether: i64::MAX / 4, glimmer: i64::MAX / 4, brimsalt: i64::MAX / 4 };
        for b in buildings {
            town.built_today = false;
            realm_town::build(town, b, &free, &rules).map_err(GameError::Build)?;
        }
        town.built_today = false;
        Ok(())
    }

    /// The running scenario's rules, if this game is one.
    pub fn story(&self) -> Option<&Story> {
        self.scenario.goal.story.as_ref().filter(|_| self.goal() == Goal::Story)
    }

    /// The named guardian standing on `tile`, while it lives.
    pub fn guardian_at(&self, tile: Tile) -> Option<&str> {
        match self.story() {
            Some(Story { aim: Aim::Guardian { at, name }, slain_by: None, .. }) if *at == tile => Some(name),
            _ => None,
        }
    }

    /// Notes who beat the guard on `tile`, should it be the guardian.
    pub(crate) fn note_guard_slain(&mut self, tile: Tile, by: PlayerId) {
        if self.guardian_at(tile).is_none() {
            return;
        }
        if let Some(story) = self.scenario.goal.story.as_mut() {
            story.slain_by = Some(by);
        }
    }

    fn verdict(&self) -> Option<Verdict> {
        let story = self.story()?;
        if story.keep_hero.is_some_and(|id| self.world.hero(id).is_none()) {
            return Some(Verdict::HeroLost);
        }
        if story.slain_by.is_some_and(|p| p != HERO_SEAT) {
            return Some(Verdict::Forestalled);
        }
        let late = story.last_week.is_some_and(|week| self.world.date.day > week * DAYS_A_WEEK);
        let met = match &story.aim {
            Aim::HoldTown(id) => self.town(*id).is_some_and(|t| t.owner == Some(HERO_SEAT)),
            Aim::Gold(gold) => self.world.player(HERO_SEAT).is_some_and(|p| p.resources.gold >= *gold),
            Aim::Guardian { .. } => story.slain_by == Some(HERO_SEAT),
        };
        match (late, met) {
            (true, _) => Some(Verdict::TimeUp),
            (false, true) => Some(Verdict::Won),
            (false, false) => None,
        }
    }

    /// Who the scenario has been decided for: the human on victory, a rival on defeat.
    pub(crate) fn story_winner(&self) -> Option<PlayerId> {
        match self.verdict()? {
            Verdict::Won => Some(HERO_SEAT),
            _ => {
                // With every rival beaten there is nobody to lose to: conquest decides.
                let rival = self.world.players.iter().find(|p| p.id != HERO_SEAT && !p.defeated)?;
                let claimant = self.story().and_then(|s| s.slain_by).filter(|&p| p != HERO_SEAT);
                Some(claimant.unwrap_or(rival.id))
            }
        }
    }

    /// What it takes to win, and how it can be lost.
    pub(crate) fn story_about(&self) -> String {
        let Some(story) = self.story() else { return String::new() };
        let mut line = match &story.aim {
            Aim::HoldTown(id) => format!("Take {}.", self.town(*id).map_or("the town", |t| t.name.as_str())),
            Aim::Gold(gold) => format!("Hold {gold} gold at once."),
            Aim::Guardian { name, .. } => format!("Defeat {name} before any rival does."),
        };
        let hero = story.keep_hero.map(|_| &story.keep_name);
        match (hero, story.last_week) {
            (Some(hero), Some(week)) => line.push_str(&format!(" Lost if {hero} falls or week {week} ends first.")),
            (Some(hero), None) => line.push_str(&format!(" Lost if {hero} falls.")),
            (None, Some(week)) => line.push_str(&format!(" Lost if week {week} ends first.")),
            (None, None) => {}
        }
        line
    }

    /// The adventure screen's short line on the scenario's aim.
    pub(crate) fn story_line(&self) -> String {
        let Some(story) = self.story() else { return String::new() };
        let mut line = match &story.aim {
            Aim::HoldTown(id) => {
                let name = self.town(*id).map_or("the town", |t| t.name.as_str());
                format!("Goal: take {name}")
            }
            Aim::Gold(gold) => {
                let have = self.world.player(HERO_SEAT).map_or(0, |p| p.resources.gold);
                format!("Goal: {gold} gold - you have {have}")
            }
            Aim::Guardian { name, .. } => format!("Goal: defeat {name}"),
        };
        if let Some(week) = story.last_week {
            let left = (week * DAYS_A_WEEK + 1).saturating_sub(self.world.date.day);
            line.push_str(&format!(" - {left} day{} left", if left == 1 { "" } else { "s" }));
        }
        if story.keep_hero.is_some() {
            line.push_str(&format!(" - {} must live", story.keep_name));
        }
        line
    }

    /// How a decided scenario ended, for the victory screen.
    pub(crate) fn story_reason(&self) -> Option<String> {
        let story = self.story()?;
        Some(match self.verdict()? {
            Verdict::Won => match &story.aim {
                Aim::HoldTown(id) => format!("{} is yours.", self.town(*id).map_or("The town", |t| t.name.as_str())),
                Aim::Gold(gold) => format!("{gold} gold lies in your vaults."),
                Aim::Guardian { name, .. } => format!("{name} has fallen."),
            },
            Verdict::HeroLost => format!("{} has fallen.", story.keep_name),
            Verdict::Forestalled => match &story.aim {
                Aim::Guardian { name, .. } => format!("A rival reached {name} first."),
                _ => "A rival got there first.".into(),
            },
            Verdict::TimeUp => "Time has run out.".into(),
        })
    }
}
