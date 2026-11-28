//! Hand-made scenarios: a painted map, what stands on it, who plays, and how the game is won
//! or lost. One RON file per scenario in `data/scenarios/`.

use crate::content::Content;
use crate::defs::BuildingEffect;
use crate::error::ContentError;
use realm_core::{ArtifactId, Attribute, BuildingId, Controller, FactionId, HeroDefId, ResourceKind, Resources, Stack, Tile, UnitId, ARMY_SLOTS};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The smallest and largest side of a scenario map.
pub const SCENARIO_SIDES: std::ops::RangeInclusive<usize> = 24..=36;
/// The characters a map is painted with: grass, forest, hills, sand, snow, swamp, water and
/// mountain, in this order.
pub const TERRAIN_KEY: &str = ".fhsnm~^";

/// A scenario as its file describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioDef {
    pub id: String,
    pub title: String,
    /// One line for the list of scenarios.
    pub summary: String,
    /// The story told before play, a few sentences.
    pub story: String,
    /// Seeds everything left to chance, so a scenario always begins the same way.
    pub seed: u64,
    /// The map, north to south, one [`TERRAIN_KEY`] character a tile.
    pub terrain: Vec<String>,
    /// Each road runs from point to point, a tile at a time.
    #[serde(default)]
    pub roads: Vec<Vec<Tile>>,
    /// In turn order. The first is the human; the rest are computer rivals.
    pub players: Vec<ScenarioPlayer>,
    pub towns: Vec<ScenarioTown>,
    #[serde(default)]
    pub sites: Vec<(Tile, Site)>,
    pub victory: Victory,
    /// Ways to lose besides being conquered.
    #[serde(default)]
    pub defeat: Vec<Defeat>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioPlayer {
    pub name: String,
    pub faction: FactionId,
    pub controller: Controller,
    pub hero: HeroDefId,
    /// Where the hero begins.
    pub start: Tile,
    pub army: Vec<Stack>,
    pub resources: Resources,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioTown {
    pub name: String,
    pub faction: FactionId,
    pub at: Tile,
    /// Index into the players; `None` for a free town.
    #[serde(default)]
    pub owner: Option<usize>,
    /// Standing from the first day besides what every town starts with, prerequisites first.
    #[serde(default)]
    pub buildings: Vec<BuildingId>,
    /// Defenders; a free town also keeps its first week of recruits.
    #[serde(default)]
    pub garrison: Vec<Stack>,
}

/// Anything else standing on the map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Site {
    Mine(ResourceKind),
    Pile(ResourceKind, i64),
    Chest(i64),
    Shrine(Attribute, i32),
    Guard(UnitId, u32),
    Relic(ArtifactId),
    Lair(UnitId),
    TradingPost,
    Observatory,
    Wellspring,
}

/// What wins the scenario for the human. Conquering every rival wins too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Victory {
    /// Own the town of this name.
    CaptureTown(String),
    /// Hold this much gold at once.
    GatherGold(i64),
    /// Beat the named guard standing on `at` before anyone else does.
    SlayGuardian { at: Tile, name: String },
}

/// What loses the scenario for the human.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Defeat {
    /// The hero the human starts with leaves the map.
    LoseHero,
    /// The victory is not won by the end of this week.
    TimeRunsOut { week: u32 },
}

const SOURCES: [(&str, &str); 3] = [
    ("saltreach_light.ron", include_str!("../data/scenarios/saltreach_light.ron")),
    ("hollowmere_ransom.ron", include_str!("../data/scenarios/hollowmere_ransom.ron")),
    ("beneath_the_cairn.ron", include_str!("../data/scenarios/beneath_the_cairn.ron")),
];

/// The scenarios compiled into the binary, parsed and checked against `content`.
pub fn load_scenarios(content: &Content) -> Result<Vec<ScenarioDef>, ContentError> {
    let mut all: Vec<ScenarioDef> = Vec::new();
    for (file, text) in SOURCES {
        let def = parse_scenario(file, text)?;
        def.validate(content)?;
        if all.iter().any(|d| d.id == def.id) {
            return Err(ContentError::DuplicateId { kind: "scenario", id: def.id });
        }
        all.push(def);
    }
    Ok(all)
}

/// Parses one scenario file, without checking it.
pub fn parse_scenario(file: &'static str, text: &str) -> Result<ScenarioDef, ContentError> {
    ron::from_str(text).map_err(|e| ContentError::Parse { file, message: e.to_string() })
}

impl ScenarioDef {
    pub fn width(&self) -> usize {
        self.terrain.first().map_or(0, |row| row.chars().count())
    }

    pub fn height(&self) -> usize {
        self.terrain.len()
    }

    /// The map character on `at`, if it is on the map.
    pub fn ground(&self, at: Tile) -> Option<char> {
        let (x, y) = (usize::try_from(at.x).ok()?, usize::try_from(at.y).ok()?);
        self.terrain.get(y)?.chars().nth(x)
    }

    /// The tiles of every road, point to point in single steps.
    pub fn road_tiles(&self) -> Vec<Tile> {
        let mut tiles = Vec::new();
        for road in &self.roads {
            let Some(&first) = road.first() else { continue };
            tiles.push(first);
            let mut at = first;
            for &to in road.iter().skip(1) {
                while at != to {
                    at = Tile::new(at.x + (to.x - at.x).signum(), at.y + (to.y - at.y).signum());
                    tiles.push(at);
                }
            }
        }
        tiles
    }

    /// Checks the map and every reference. Never panics on bad input.
    pub fn validate(&self, content: &Content) -> Result<(), ContentError> {
        let bad = |why: String| ContentError::Invalid(format!("scenario `{}`: {why}", self.id));
        if [&self.id, &self.title, &self.summary, &self.story].iter().any(|t| t.trim().is_empty()) {
            return Err(bad("needs an id, a title, a summary and a story".into()));
        }
        let (w, h) = (self.width(), self.height());
        if !SCENARIO_SIDES.contains(&w) || !SCENARIO_SIDES.contains(&h) {
            return Err(bad(format!("the map is {w}x{h}; sides must be {SCENARIO_SIDES:?}")));
        }
        for (y, row) in self.terrain.iter().enumerate() {
            if row.chars().count() != w {
                return Err(bad(format!("map row {y} is not {w} wide")));
            }
            if let Some(c) = row.chars().find(|c| !TERRAIN_KEY.contains(*c)) {
                return Err(bad(format!("map row {y} has unknown ground `{c}`")));
            }
        }
        let open = |at: Tile| self.ground(at).is_some_and(|c| c != '~' && c != '^');
        if let Some(t) = self.road_tiles().into_iter().find(|&t| !open(t)) {
            return Err(bad(format!("a road crosses water, mountain or the edge at {},{}", t.x, t.y)));
        }

        if !(2..=4).contains(&self.players.len()) {
            return Err(bad("needs two to four players".into()));
        }
        if self.players.iter().enumerate().any(|(i, p)| (p.controller == Controller::Human) != (i == 0)) {
            return Err(bad("the first player is the only human".into()));
        }

        // One thing to a tile.
        let mut taken = HashSet::new();
        let mut place = |at: Tile, what: &str| {
            if !open(at) {
                return Err(bad(format!("{what} at {},{} is not on open ground", at.x, at.y)));
            }
            if !taken.insert(at) {
                return Err(bad(format!("{what} at {},{} shares its tile", at.x, at.y)));
            }
            Ok(())
        };

        let unit = |id: &UnitId| content.unit(id).map(|_| ()).ok_or_else(|| bad(format!("unknown creature `{id}`")));
        let army = |stacks: &[Stack]| {
            if stacks.len() > ARMY_SLOTS || stacks.iter().any(|s| s.count == 0) {
                return Err(bad("an army has too many stacks or an empty one".into()));
            }
            stacks.iter().try_for_each(|s| unit(&s.unit))
        };

        let mut heroes = HashSet::new();
        for p in &self.players {
            let hero = content.hero(&p.hero).ok_or_else(|| bad(format!("unknown hero `{}`", p.hero)))?;
            if content.faction(&p.faction).is_none() || hero.faction != p.faction {
                return Err(bad(format!("{} cannot lead `{}`", hero.name, p.faction)));
            }
            if !heroes.insert(&p.hero) {
                return Err(bad(format!("{} is picked twice", hero.name)));
            }
            if p.army.is_empty() {
                return Err(bad(format!("{} has no army", hero.name)));
            }
            army(&p.army)?;
            place(p.start, "a hero")?;
        }

        let mut names = HashSet::new();
        for t in &self.towns {
            place(t.at, "a town")?;
            if !names.insert(&t.name) {
                return Err(bad(format!("two towns are called {}", t.name)));
            }
            if content.faction(&t.faction).is_none() {
                return Err(bad(format!("unknown faction `{}`", t.faction)));
            }
            if t.owner.is_some_and(|o| o >= self.players.len()) {
                return Err(bad(format!("{} has an unknown owner", t.name)));
            }
            army(&t.garrison)?;
            // What every town starts with: the lesser hall and the first two dwellings.
            let mut built: Vec<&BuildingId> = content
                .buildings
                .iter()
                .filter(|b| {
                    b.id.as_str() == "common.lesser_hall"
                        || (b.faction.as_ref() == Some(&t.faction) && matches!(b.effect, BuildingEffect::Dwelling { tier } if tier <= 2))
                })
                .map(|b| &b.id)
                .collect();
            for id in &t.buildings {
                let def = content.building(id).ok_or_else(|| bad(format!("unknown building `{id}`")))?;
                if def.faction.as_ref().is_some_and(|f| *f != t.faction)
                    || built.contains(&id)
                    || def.requires.iter().any(|r| !built.contains(&r))
                {
                    return Err(bad(format!("{} cannot start with `{id}` there in its list", t.name)));
                }
                built.push(id);
            }
        }
        if (0..self.players.len()).any(|i| !self.towns.iter().any(|t| t.owner == Some(i))) {
            return Err(bad("every player needs a town".into()));
        }

        for (at, site) in &self.sites {
            place(*at, "a site")?;
            match site {
                Site::Guard(id, count) => {
                    unit(id)?;
                    if *count == 0 {
                        return Err(bad("a guard of nobody".into()));
                    }
                }
                Site::Lair(id) => unit(id)?,
                Site::Relic(id) => {
                    content.artifact(id).ok_or_else(|| bad(format!("unknown artifact `{id}`")))?;
                }
                Site::Pile(_, amount) | Site::Chest(amount) if *amount <= 0 => return Err(bad("an empty pile or chest".into())),
                _ => {}
            }
        }

        match &self.victory {
            Victory::CaptureTown(name) => {
                if !self.towns.iter().any(|t| &t.name == name && t.owner != Some(0)) {
                    return Err(bad(format!("there is no town {name} to take")));
                }
            }
            Victory::GatherGold(gold) => {
                if *gold <= self.players[0].resources.gold * 2 {
                    return Err(bad("the gold to gather must be more than twice the starting purse".into()));
                }
            }
            Victory::SlayGuardian { at, name } => {
                if name.trim().is_empty() || !self.sites.iter().any(|(t, s)| t == at && matches!(s, Site::Guard(..))) {
                    return Err(bad("the guardian needs a name and a guard to stand for it".into()));
                }
            }
        }
        if self.defeat.iter().any(|d| matches!(d, Defeat::TimeRunsOut { week: 0 })) {
            return Err(bad("time cannot run out before the first week".into()));
        }
        Ok(())
    }
}
