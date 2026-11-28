//! A running game: the adventure world, the towns, pending battles and the turn flow.
//!
//! This is the one place where the rule crates meet. The UI and the computer players drive
//! the game only through [`GameSession`]'s methods.

use crate::difficulty::{percent_of, scale_count, Difficulty};
use crate::rules::Rules;
use realm_adventure::{daily_movement, generate_with_relics, AdventureEvent, Foe, MapObject, MapParams, World};
use realm_combat::{choose_action, Battle, BattleEvent, Side, SideSetup};
use realm_content::{BuildingEffect, Content};
use realm_core::{
    Army, Artifact, ArtifactId, BuildingId, Controller, FactionId, Hero, HeroId, Player, PlayerId, Resources,
    SkillKind, Tile, TownId, UnitId, MAX_ARTIFACTS,
};
use realm_town::Town;
use serde::{Deserialize, Serialize};

mod guards;
mod sites;
pub use guards::{army_power, stack_power, JoinAnswer, JoinOffer, Numbers, Odds, Reaction, DAUNTING_RATIO};
pub use sites::{LairView, RELIC_SALE_GOLD};

/// Map sizes offered when starting a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapSize {
    Small,
    Medium,
    Large,
}

impl MapSize {
    pub fn tiles(self) -> u32 {
        match self {
            MapSize::Small => 36,
            MapSize::Medium => 72,
            MapSize::Large => 108,
        }
    }
}

/// One seat at the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSetup {
    pub name: String,
    pub faction: FactionId,
    pub controller: Controller,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewGame {
    pub players: Vec<PlayerSetup>,
    pub size: MapSize,
    pub seed: u64,
    pub difficulty: Difficulty,
    /// How the game is won. Setups from before goals mean Conquest.
    #[serde(default)]
    pub goal: crate::goals::Goal,
}

/// Why a command was refused. A refused command changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameError {
    Setup(String),
    UnknownHero,
    UnknownTown,
    NotYourTurn,
    NoPath,
    BattleInProgress,
    NoBattle,
    Build(realm_town::BuildError),
    Recruit(realm_town::RecruitError),
    /// The battle engine refused an action.
    Battle(String),
    /// A stack cannot move between a hero and a garrison (empty slot, no room, or it would
    /// leave the hero with no army).
    Transfer(&'static str),
    /// A market trade was refused.
    Trade(realm_town::TradeError),
    /// The hero has no level-up choice waiting, or the choice is not on offer.
    NoSkillChoice,
    /// The hero has no opened chest to settle.
    NoChest,
    /// A spell could not be cast on the adventure map.
    Spell(crate::mapspells::SpellError),
    /// A war machine cannot be bought.
    Machine(&'static str),
}

impl std::fmt::Display for GameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameError::Setup(why) => write!(f, "cannot start game: {why}"),
            GameError::UnknownHero => f.write_str("no such hero"),
            GameError::UnknownTown => f.write_str("no such town"),
            GameError::NotYourTurn => f.write_str("not your turn"),
            GameError::NoPath => f.write_str("no path there"),
            GameError::BattleInProgress => f.write_str("a battle is in progress"),
            GameError::NoBattle => f.write_str("no battle in progress"),
            GameError::Build(e) => write!(f, "cannot build: {e:?}"),
            GameError::Recruit(e) => write!(f, "cannot recruit: {e:?}"),
            GameError::Transfer(why) => write!(f, "cannot move troops: {why}"),
            GameError::Battle(e) => write!(f, "battle: {e}"),
            GameError::NoSkillChoice => f.write_str("no such skill to choose"),
            GameError::NoChest => f.write_str("no chest to open"),
            GameError::Spell(e) => write!(f, "cannot cast: {e}"),
            GameError::Machine(why) => write!(f, "cannot buy the machine: {why}"),
            GameError::Trade(e) => f.write_str(match e {
                realm_town::TradeError::NoMarket => "you need a market to trade",
                realm_town::TradeError::SameResource => "choose two different resources",
                realm_town::TradeError::BadAmount => "choose an amount to trade",
                realm_town::TradeError::TooLittle => "that is too little to buy anything",
                realm_town::TradeError::CannotAfford => "you do not have that much",
            }),
        }
    }
}

impl std::error::Error for GameError {}

/// Who the attacking hero is fighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opponent {
    /// Neutral creatures guarding a tile.
    Guard(Tile),
    Hero(HeroId),
    /// The garrison of an enemy town (the town is captured on victory).
    Town(TownId),
}

/// A battle started on the adventure map, waiting to be fought to the end.
pub struct PendingBattle {
    pub battle: Battle,
    pub attacker: HeroId,
    pub opponent: Opponent,
    /// Which sides a human plays; the rest are played by [`choose_action`].
    pub human: [bool; 2],
}

/// What a finished battle did to the world, for the UI to report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleReport {
    pub attacker_won: bool,
    pub experience: u64,
    pub captured_town: Option<TownId>,
    pub level_ups: u32,
}

/// How a battle would go if fought by the computer for both sides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub attacker_won: bool,
    /// The attacker's dead, per creature.
    pub losses: Vec<(UnitId, u32)>,
    pub experience: u64,
}

/// Everything in a save file. Content is not saved: it is embedded in the app.
#[derive(Serialize, Deserialize)]
struct SaveData {
    world: World,
    towns: Vec<Town>,
    next_hero: u32,
    seed: u64,
    log: Vec<String>,
    /// Saves from before difficulty levels load as Normal.
    #[serde(default)]
    difficulty: Difficulty,
    /// Heroes put to sleep; saves from before sleeping load with everyone awake.
    #[serde(default)]
    sleeping: std::collections::BTreeSet<HeroId>,
    /// Goal, weekly event and turn summaries; older saves load as a plain Conquest.
    #[serde(default)]
    scenario: crate::scenario::Scenario,
}

/// Experience needed to go from `level` to `level + 1`.
pub fn experience_for_level(level: u32) -> u64 {
    500 * u64::from(level) * u64::from(level + 1)
}

const STARTING_GOLD: i64 = 7500;
/// Tier-1 creatures that arrive with a hired hero. A hero without creatures could not start
/// battles, and so would walk past every guard.
const HIRE_ESCORT: u32 = 6;

pub struct GameSession {
    pub content: Content,
    pub world: World,
    /// Indexed by `TownId.0`.
    pub towns: Vec<Town>,
    pub battle: Option<PendingBattle>,
    /// Newest last; short lines for the UI's message log.
    pub log: Vec<String>,
    next_hero: u32,
    seed: u64,
    pub difficulty: Difficulty,
    /// Sleeping heroes and the undo offer (see `orders`).
    pub(crate) orders: crate::orders::Orders,
    pub scenario: crate::scenario::Scenario,
    /// Guards offering to join the current human's hero, waiting for an answer. Not saved.
    pub guard_offer: Option<JoinOffer>,
    /// Heroes' walks since the app last took them, oldest first, so that it can show them
    /// being walked. Not saved; only the newest [`WALKS_KEPT`] are kept.
    pub walks: Vec<Walk>,
}

/// How many walks [`GameSession::walks`] holds before the oldest are dropped.
pub const WALKS_KEPT: usize = 256;

/// One hero's move as it happened: the tiles it stood on, from where it started. Two tiles
/// in a row that are not neighbours were a jump (a portal).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    pub hero: HeroId,
    pub owner: PlayerId,
    pub tiles: Vec<Tile>,
}

impl GameSession {
    /// Generates a map and seats the players, each with a town, a hero and a small army.
    pub fn new_game(content: Content, setup: &NewGame) -> Result<GameSession, GameError> {
        let mut pool: Vec<&realm_core::UnitStats> = content.units.iter().collect();
        pool.sort_by_key(|u| (u.tier, u.id.clone()));
        let pool: Vec<UnitId> = pool.into_iter().map(|u| u.id.clone()).collect();
        let size = setup.size.tiles();
        let players = u8::try_from(setup.players.len()).map_err(|_| GameError::Setup("too many players".into()))?;
        let relics: Vec<(ArtifactId, u8)> = content.artifacts.iter().map(|a| (a.id.clone(), a.rarity)).collect();
        let generated = generate_with_relics(MapParams { width: size, height: size, players, seed: setup.seed }, &pool, &relics)
            .map_err(|e| GameError::Setup(e.to_string()))?;

        let mut seated = Vec::new();
        for (i, p) in setup.players.iter().enumerate() {
            if content.faction(&p.faction).is_none() {
                return Err(GameError::Setup(format!("unknown faction {}", p.faction)));
            }
            seated.push(Player {
                id: PlayerId(i as u8),
                name: p.name.clone(),
                faction: p.faction.clone(),
                controller: p.controller,
                resources: percent_of(
                    Resources { gold: STARTING_GOLD, timber: 20, stone: 20, aether: 5, glimmer: 5, brimsalt: 5 },
                    setup.difficulty.start_percent(p.controller == Controller::Human),
                ),
                defeated: false,
            });
        }

        let mut session = GameSession {
            world: World::new(generated.map, generated.objects, seated),
            towns: Vec::new(),
            battle: None,
            log: Vec::new(),
            next_hero: 0,
            seed: setup.seed,
            difficulty: setup.difficulty,
            scenario: crate::scenario::Scenario { seed: setup.seed, ..Default::default() },
            content,
            orders: Default::default(),
            guard_offer: None,
            walks: Vec::new(),
        };
        let guards = setup.difficulty.guard_percent();
        for object in session.world.objects.values_mut() {
            if let MapObject::Guard { count, .. } = object {
                *count = scale_count(*count, guards);
            }
        }
        session.refresh_sites();

        for (i, tile) in generated.town_tiles.iter().enumerate() {
            let player = setup.players.get(i);
            let faction = player
                .map(|p| p.faction.clone())
                .or_else(|| session.content.factions.get(i % session.content.factions.len()).map(|f| f.id.clone()))
                .ok_or_else(|| GameError::Setup("no factions".into()))?;
            let name = session.town_name(&faction, i);
            let owner = player.map(|_| PlayerId(i as u8));
            let mut town = Town::new(TownId(i as u32), name, faction.clone(), *tile, owner);
            session.grant_start_buildings(&mut town);
            if owner.is_none() {
                // Unowned towns defend themselves with their first week of recruits.
                for (unit, count) in std::mem::take(&mut town.available) {
                    town.garrison.add(&unit, scale_count(count, setup.difficulty.guard_percent()));
                }
            }
            session.towns.push(town);
        }

        for (i, start) in generated.start_tiles.iter().enumerate() {
            let player = PlayerId(i as u8);
            let faction = setup.players[i].faction.clone();
            session.spawn_hero(player, &faction, *start, true)?;
        }
        let towns = session.towns.clone();
        session.world.reveal_towns(|id| owner_of(&towns, id));
        session.setup_goal(setup.goal);
        session.open_chronicle();
        session.log("Day 1. The realm awaits.");
        Ok(session)
    }

    fn town_name(&self, faction: &FactionId, index: usize) -> String {
        const NAMES: [&str; 8] = ["Ashmere", "Saltwick", "Brackenholt", "Emberfall", "Gullhaven", "Thornridge", "Cindervale", "Mossbarrow"];
        let base = NAMES[index % NAMES.len()];
        match self.content.faction(faction) {
            Some(f) => format!("{base} ({})", f.name),
            None => base.to_string(),
        }
    }

    /// A town starts with its lesser hall and its first two dwellings, stocked for week one.
    pub(crate) fn grant_start_buildings(&self, town: &mut Town) {
        let rules = Rules::new(&self.content);
        let mut wanted: Vec<BuildingId> = vec![BuildingId::new("common.lesser_hall")];
        for b in &self.content.buildings {
            if b.faction.as_ref() == Some(&town.faction)
                && matches!(b.effect, BuildingEffect::Dwelling { tier } if tier <= 2)
            {
                wanted.push(b.id.clone());
            }
        }
        wanted.retain(|b| self.content.building(b).is_some());
        let free = Resources { gold: i64::MAX / 4, timber: i64::MAX / 4, stone: i64::MAX / 4, aether: i64::MAX / 4, glimmer: i64::MAX / 4, brimsalt: i64::MAX / 4 };
        for b in wanted {
            town.built_today = false;
            let _ = realm_town::build(town, &b, &free, &rules);
        }
        town.built_today = false;
        let _ = rules;
    }

    /// Places a new hero of `faction` at `tile`; `starter` heroes come with a small army,
    /// others with a small escort.
    pub fn spawn_hero(&mut self, owner: PlayerId, faction: &FactionId, tile: Tile, starter: bool) -> Result<HeroId, GameError> {
        let def = self
            .next_hero_def(faction)
            .ok_or_else(|| GameError::Setup(format!("no heroes for {faction}")))?
            .clone();
        let human = self.world.player(owner).is_some_and(|p| p.controller == Controller::Human);
        let army_percent = self.difficulty.army_percent(human);
        let mut army = Army::default();
        let mut units: Vec<_> = self.content.units_of(faction).collect();
        units.sort_by_key(|u| u.tier);
        if let Some(u) = units.first() {
            army.add(&u.id, scale_count(if starter { 14 } else { HIRE_ESCORT }, army_percent));
        }
        if let Some(u) = units.get(1).filter(|_| starter) {
            army.add(&u.id, scale_count(6, army_percent));
        }
        let id = HeroId(self.next_hero);
        self.next_hero += 1;
        let mut hero = Hero {
            id,
            def: def.id.clone(),
            owner,
            position: tile,
            attributes: def.attributes,
            level: 1,
            experience: 0,
            focus: 0,
            movement: 0,
            army,
            spells: def.starting_spells.clone(),
            artifacts: Vec::new(),
            skills: Vec::new(),
            skill_offers: Vec::new(),
            chest: None,
            perk: None,
            cast_today: Vec::new(),
            machines: Vec::new(),
        };
        crate::specialty::grant(&mut hero, &def);
        self.difficulty.boost(&mut hero.attributes, human);
        hero.focus = hero.max_focus();
        hero.movement = daily_movement(&hero);
        if !self.world.add_hero(hero) {
            return Err(GameError::Setup("hero tile is blocked".into()));
        }
        Ok(id)
    }

    pub fn rules(&self) -> Rules<'_> {
        Rules::new(&self.content)
    }

    pub fn log(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub fn current_player(&self) -> &Player {
        self.world
            .player(self.world.current_player)
            .unwrap_or(&self.world.players[0])
    }

    pub fn is_human_turn(&self) -> bool {
        self.current_player().controller == Controller::Human
    }

    pub fn town(&self, id: TownId) -> Option<&Town> {
        self.towns.get(id.0 as usize)
    }

    pub fn town_at(&self, tile: Tile) -> Option<&Town> {
        self.towns.iter().find(|t| t.position == tile)
    }

    pub fn hero_name(&self, id: HeroId) -> String {
        self.world
            .hero(id)
            .and_then(|h| self.content.hero(&h.def))
            .map_or_else(|| format!("Hero {}", id.0), |d| d.name.clone())
    }

    /// The winner, once every other player is defeated.
    pub fn winner(&self) -> Option<PlayerId> {
        if let Some(won) = self.goal_winner() {
            return Some(won);
        }
        let alive: Vec<_> = self.world.players.iter().filter(|p| !p.defeated).collect();
        match alive.as_slice() {
            [only] if self.world.players.len() > 1 => Some(only.id),
            _ => None,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Adventure map
    // -----------------------------------------------------------------------------------------

    /// Moves a hero of the current player towards `to`, handling whatever it runs into.
    pub fn move_hero(&mut self, hero: HeroId, to: Tile) -> Result<Vec<AdventureEvent>, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let (owner, start) = (h.owner, h.position);
        let path = realm_adventure::path(&self.world, h.position, to, hero).ok_or(GameError::NoPath)?;
        let before = self.before_move(hero);
        let events = self.world.move_hero(hero, &path);
        self.record_walk(hero, owner, start, &events);
        for event in &events {
            self.handle_event(hero, event);
        }
        self.week_sight(hero);
        self.after_move(before, &events);
        Ok(events)
    }

    /// Keeps the tiles `hero` walked over, for the app to show.
    fn record_walk(&mut self, hero: HeroId, owner: PlayerId, start: Tile, events: &[AdventureEvent]) {
        let mut tiles = vec![start];
        for event in events {
            match event {
                AdventureEvent::Moved { hero: h, to, .. } | AdventureEvent::Teleported { hero: h, to, .. } if *h == hero => tiles.push(*to),
                _ => {}
            }
        }
        if tiles.len() < 2 {
            return;
        }
        self.walks.push(Walk { hero, owner, tiles });
        let extra = self.walks.len().saturating_sub(WALKS_KEPT);
        self.walks.drain(..extra);
    }

    fn handle_event(&mut self, hero: HeroId, event: &AdventureEvent) {
        match event {
            AdventureEvent::PileCollected { kind, amount, .. } => self.log(format!("Picked up {amount} {kind:?}.")),
            AdventureEvent::ChestOpened { player, gold } => {
                if self.controller(*player) == Controller::Human {
                    // The player decides: keep the gold, or share it out for experience.
                    if let Some(p) = self.world.player_mut(*player) {
                        p.resources.gold -= gold;
                    }
                    if let Some(h) = self.world.hero_mut(hero) {
                        *h.chest.get_or_insert(0) += gold;
                    }
                    self.log(format!("Found a chest with {gold} gold."));
                } else {
                    self.log(format!("Found a chest with {gold} gold."));
                }
                // One chest in three also holds a treasure.
                if self.roll(3) == 0 {
                    let rarity = self.roll_rarity(0);
                    self.find_artifact(hero, rarity);
                }
            }
            AdventureEvent::MineClaimed { kind, .. } => self.log(format!("Claimed a {kind:?} mine.")),
            AdventureEvent::ShrineVisited { attribute, amount, .. } => {
                self.log(format!("A shrine grants +{amount} {attribute:?}."))
            }
            AdventureEvent::BattleRequested { attacker, tile, foe } => {
                if *foe == Foe::Guard && self.guard_reacts(*attacker, *tile) {
                    return;
                }
                let opponent = match foe {
                    Foe::Guard => Opponent::Guard(*tile),
                    Foe::Hero(id) => Opponent::Hero(*id),
                };
                if let Err(e) = self.start_battle(*attacker, opponent) {
                    self.log(format!("Battle could not start: {e}"));
                }
            }
            AdventureEvent::EnterTown { hero, town } => self.enter_town(*hero, *town),
            _ => self.site_event(event),
        }
    }

    fn enter_town(&mut self, hero: HeroId, town: TownId) {
        let Some(owner) = self.world.hero(hero).map(|h| h.owner) else { return };
        let Some(t) = self.towns.get(town.0 as usize) else { return };
        if t.owner == Some(owner) {
            self.teach_at(town);
            return;
        }
        if t.garrison.is_empty() {
            self.capture_town(town, owner);
            self.teach_at(town);
        } else if let Err(e) = self.start_battle(hero, Opponent::Town(town)) {
            self.log(format!("Siege could not start: {e}"));
        }
    }

    fn capture_town(&mut self, town: TownId, owner: PlayerId) {
        if let Some(t) = self.towns.get_mut(town.0 as usize) {
            t.owner = Some(owner);
            let name = t.name.clone();
            self.log(format!("{name} has been captured."));
        }
        let towns = self.towns.clone();
        self.world.reveal_towns(|id| owner_of(&towns, id));
        self.check_defeats();
    }

    /// Marks and announces players who have just lost their last hero and town.
    fn check_defeats(&mut self) {
        let towns = self.towns.clone();
        for event in self.world.update_defeats(|id| owner_of(&towns, id)) {
            self.handle_defeat(&event);
        }
    }

    fn handle_defeat(&mut self, event: &AdventureEvent) {
        if let AdventureEvent::PlayerDefeated { player } = event {
            let name = self.world.player(*player).map(|p| p.name.clone()).unwrap_or_default();
            self.log(format!("{name} has been defeated."));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Towns
    // -----------------------------------------------------------------------------------------

    pub fn build(&mut self, town: TownId, building: &BuildingId) -> Result<(), GameError> {
        let owner = self.owned_town_check(town)?;
        let stock = self.world.player(owner).map(|p| p.resources).unwrap_or_default();
        let town_faction = self.town(town).ok_or(GameError::UnknownTown)?.faction.clone();
        match self.content.building(building).map(|b| b.faction.as_ref()) {
            None => return Err(GameError::Build(realm_town::BuildError::Unknown)),
            Some(Some(f)) if *f != town_faction => return Err(GameError::Build(realm_town::BuildError::Unknown)),
            _ => {}
        }
        let rules = Rules::new(&self.content);
        let t = self.towns.get_mut(town.0 as usize).ok_or(GameError::UnknownTown)?;
        let left = realm_town::build(t, building, &stock, &rules).map_err(GameError::Build)?;
        if let Some(p) = self.world.player_mut(owner) {
            p.resources = left;
        }
        let name = self.content.building(building).map_or_else(|| building.to_string(), |b| b.name.clone());
        self.note_built(owner, &name);
        self.log(format!("Built {name}."));
        self.teach_at(town);
        Ok(())
    }

    /// Recruits into the hero standing in the town, or into the garrison when none is there.
    pub fn recruit(&mut self, town: TownId, unit: &UnitId, count: u32) -> Result<(), GameError> {
        if self.content.base_of(unit).is_some() {
            return self.recruit_upgraded(town, unit, count);
        }
        let owner = self.owned_town_check(town)?;
        let position = self.town(town).ok_or(GameError::UnknownTown)?.position;
        let visitor = self.world.heroes.iter().position(|h| h.position == position && h.owner == owner);
        let mut stock = self.world.player(owner).map(|p| p.resources).unwrap_or_default();
        let rules = Rules::new(&self.content);
        let t = self.towns.get_mut(town.0 as usize).ok_or(GameError::UnknownTown)?;
        match visitor {
            Some(i) => realm_town::recruit(t, unit, count, &mut stock, &mut self.world.heroes[i].army, &rules),
            None => {
                let mut garrison = std::mem::take(&mut t.garrison);
                let r = realm_town::recruit(t, unit, count, &mut stock, &mut garrison, &rules);
                t.garrison = garrison;
                r
            }
        }
        .map_err(GameError::Recruit)?;
        if let Some(p) = self.world.player_mut(owner) {
            p.resources = stock;
        }
        self.note_recruited(owner, unit, count);
        Ok(())
    }

    /// Hires a new hero at a town with a tavern, for 2500 gold.
    pub fn hire_hero(&mut self, town: TownId) -> Result<HeroId, GameError> {
        const HERO_COST: i64 = 2500;
        let owner = self.owned_town_check(town)?;
        let t = self.town(town).ok_or(GameError::UnknownTown)?;
        let (position, faction) = (t.position, t.faction.clone());
        let has_tavern = t.built.iter().any(|b| matches!(self.content.building(b).map(|d| d.effect), Some(BuildingEffect::Tavern)));
        if !has_tavern {
            return Err(GameError::Build(realm_town::BuildError::MissingRequirement(BuildingId::new("common.tavern"))));
        }
        if self.world.player(owner).map_or(0, |p| p.resources.gold) < HERO_COST {
            return Err(GameError::Recruit(realm_town::RecruitError::CannotAfford));
        }
        if self.world.hero_at(position).is_some() {
            return Err(GameError::Setup("the town gate is occupied".into()));
        }
        let id = self.spawn_hero(owner, &faction, position, false)?;
        if let Some(p) = self.world.player_mut(owner) {
            p.resources.gold -= HERO_COST;
        }
        let name = self.hero_name(id);
        self.log(format!("{name} joins your cause."));
        self.teach_at(town);
        Ok(id)
    }

    /// Moves the garrison of the town the hero stands in into the hero's army, as far as
    /// slots allow; what does not fit stays in the garrison.
    pub fn take_garrison(&mut self, hero: HeroId) -> Result<(), GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let (position, owner) = (h.position, h.owner);
        let index = self
            .towns
            .iter()
            .position(|t| t.position == position && t.owner == Some(owner))
            .ok_or(GameError::UnknownTown)?;
        let garrison = std::mem::take(&mut self.towns[index].garrison);
        let h = self.world.hero_mut(hero).ok_or(GameError::UnknownHero)?;
        for slot in garrison.slots.into_iter().flatten() {
            if !h.army.add(&slot.unit, slot.count) {
                self.towns[index].garrison.add(&slot.unit, slot.count);
            }
        }
        Ok(())
    }

    /// Moves the stack in `slot` of the hero's army into the garrison of the town the hero
    /// stands in (`to_garrison`), or the garrison's stack in `slot` into the hero's army.
    /// Stacks of the same creature merge. A hero always keeps at least one stack.
    pub fn move_stack(&mut self, hero: HeroId, slot: usize, to_garrison: bool) -> Result<(), GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let (position, owner) = (h.position, h.owner);
        let index = self
            .towns
            .iter()
            .position(|t| t.position == position && t.owner == Some(owner))
            .ok_or(GameError::UnknownTown)?;
        if slot >= realm_core::ARMY_SLOTS {
            return Err(GameError::Transfer("no such slot"));
        }
        let h = self.world.hero_mut(hero).ok_or(GameError::UnknownHero)?;
        let town = &mut self.towns[index];
        let (from, to) = if to_garrison { (&mut h.army, &mut town.garrison) } else { (&mut town.garrison, &mut h.army) };
        let stack = from.slots[slot].clone().ok_or(GameError::Transfer("that slot is empty"))?;
        if to_garrison && from.stacks().count() == 1 {
            return Err(GameError::Transfer("a hero must keep at least one stack"));
        }
        if !to.add(&stack.unit, stack.count) {
            return Err(GameError::Transfer("no free slot"));
        }
        from.slots[slot] = None;
        Ok(())
    }

    fn owned_town_check(&self, town: TownId) -> Result<PlayerId, GameError> {
        let t = self.town(town).ok_or(GameError::UnknownTown)?;
        match t.owner {
            Some(o) if o == self.world.current_player => Ok(o),
            _ => Err(GameError::NotYourTurn),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Turns
    // -----------------------------------------------------------------------------------------

    /// Ends the current player's turn. Runs the start of the next day and week as needed.
    pub fn end_turn(&mut self) -> Result<Vec<AdventureEvent>, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        self.orders.undo = None;
        let towns = self.towns.clone();
        let events = self.world.end_turn(|id| owner_of(&towns, id));
        // The week's event is known before the new day pays out.
        if let Some(week) = events.iter().find_map(|e| if let AdventureEvent::WeekStarted { week } = e { Some(*week) } else { None }) {
            self.begin_week_event(week);
        }
        for event in &events {
            match event {
                AdventureEvent::DayStarted { date } => {
                    self.start_day();
                    self.log(format!("Day {} (week {}).", date.day, date.week()));
                    self.goal_new_day();
                }
                AdventureEvent::WeekStarted { week } => {
                    let before = self.pools();
                    let rules = Rules::new(&self.content);
                    for t in &mut self.towns {
                        realm_town::start_of_week(t, &rules);
                    }
                    self.week_growth(&before);
                    self.refresh_sites();
                    // Guilds offer new spells each week; heroes in town learn them at once.
                    for town in 0..self.towns.len() {
                        self.teach_at(TownId(town as u32));
                    }
                    self.log(format!("Week {week} begins: creatures multiply."));
                }
                AdventureEvent::Income { player, resources } => {
                    let bonus = self.week_mine_bonus(*player, resources);
                    self.note_income(*player, *resources + bonus);
                }
                AdventureEvent::TurnStarted { player } => {
                    self.week_turn_start(*player);
                    self.chronicle_turn_start(*player);
                }
                AdventureEvent::PlayerDefeated { .. } => self.handle_defeat(event),
                _ => {}
            }
        }
        Ok(events)
    }

    fn start_day(&mut self) {
        let rules = Rules::new(&self.content);
        let mut income: Vec<(PlayerId, Resources)> = Vec::new();
        for t in &mut self.towns {
            realm_town::start_of_day(t);
            if let Some(owner) = t.owner {
                let human = self.world.player(owner).is_some_and(|p| p.controller == Controller::Human);
                let r = percent_of(realm_town::daily_income(t, &rules), self.difficulty.income_percent(human));
                income.push((owner, r));
            }
        }
        self.week_town_bonus(&mut income);
        // Artifacts and the Estates skill pay their bearer's owner.
        for h in &self.world.heroes {
            let gold = h.bonus().gold;
            if gold > 0 {
                income.push((h.owner, Resources::gold(gold)));
            }
        }
        for (owner, r) in income {
            if let Some(p) = self.world.player_mut(owner) {
                p.resources += r;
            }
            self.note_income(owner, r);
        }
        for h in &mut self.world.heroes {
            let max = h.max_focus();
            let regain = 1 + h.effective_attributes().lore + 2 * i32::from(h.skill_rank(SkillKind::Mysticism));
            h.focus = (h.focus + regain).min(max).max(h.focus.min(max));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Battles
    // -----------------------------------------------------------------------------------------

    fn hero_side(&self, hero: &Hero) -> SideSetup {
        let (morale, luck) = self.army_spirit(&hero.army, Some(hero));
        SideSetup {
            army: hero.army.clone(),
            hero: Some(self.hero_setup(hero)),
            morale,
            luck,
            machines: hero.machines.clone(),
        }
    }

    pub(crate) fn start_battle(&mut self, attacker: HeroId, opponent: Opponent) -> Result<(), GameError> {
        let hero = self.world.hero(attacker).ok_or(GameError::UnknownHero)?.clone();
        let (defender, defender_owner) = match opponent {
            Opponent::Guard(tile) => match self.world.objects.get(&tile) {
                Some(MapObject::Guard { unit, count }) => {
                    let mut army = Army::default();
                    // Large guard groups split into several stacks.
                    // Every creature fights: the remainder goes to the first stacks.
                    let stacks = (*count).clamp(1, 3);
                    for i in 0..stacks {
                        let share = *count / stacks + u32::from(i < *count % stacks);
                        if let Some(slot) = army.slots.iter_mut().find(|s| s.is_none()) {
                            *slot = Some(realm_core::Stack { unit: unit.clone(), count: share.max(1) });
                        }
                    }
                    // Wild creatures ignore morale and luck.
                    (SideSetup { army, ..SideSetup::default() }, None)
                }
                _ => return Err(GameError::Setup("no guard there".into())),
            },
            Opponent::Hero(id) => {
                let foe = self.world.hero(id).ok_or(GameError::UnknownHero)?.clone();
                if foe.army.is_empty() {
                    // A hero with no creatures cannot fight: it is captured without a battle.
                    let name = self.hero_name(id);
                    self.seize_artifacts(id, attacker);
                    self.world.remove_hero(id);
                    self.log(format!("{name} surrenders without an army."));
                    self.check_defeats();
                    return Ok(());
                }
                (self.hero_side(&foe), Some(foe.owner))
            }
            Opponent::Town(id) => {
                let t = self.town(id).ok_or(GameError::UnknownTown)?;
                let (morale, luck) = self.army_spirit(&t.garrison, None);
                (SideSetup { army: t.garrison.clone(), hero: None, morale, luck, machines: Vec::new() }, t.owner)
            }
        };
        let held = match opponent {
            Opponent::Town(id) => Some(id),
            // A hero met in its own town fights from behind the walls too.
            Opponent::Hero(id) => self
                .world
                .hero(id)
                .and_then(|foe| {
                    self.town_at(foe.position)
                        .filter(|t| t.owner == Some(foe.owner))
                })
                .map(|t| t.id),
            Opponent::Guard(_) => None,
        };
        let fort = held.map_or(0, |t| self.fort_bonus(t));
        // Stone fortifications make it a siege.
        let siege = held.map_or(0, |t| self.fortification_level(t));
        let attacker_human = self.controller(hero.owner) == Controller::Human;
        let defender_human = defender_owner.is_some_and(|o| self.controller(o) == Controller::Human);
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let battle = Battle::new(self.hero_side(&hero), defender, &Rules::new(&self.content), self.seed)
            .map_err(|e| GameError::Setup(e.to_string()))?
            .with_fort(fort)
            .with_siege(siege);
        let name = self.hero_name(attacker);
        self.log(format!("{name} enters battle!"));
        self.battle = Some(PendingBattle { battle, attacker, opponent, human: [attacker_human, defender_human] });
        Ok(())
    }

    fn controller(&self, player: PlayerId) -> Controller {
        self.world.player(player).map_or(Controller::Computer, |p| p.controller)
    }

    /// True when the battle's active stack belongs to a side a human plays.
    pub fn battle_wants_human(&self) -> bool {
        let Some(pending) = &self.battle else { return false };
        pending
            .battle
            .active()
            .and_then(|id| pending.battle.stack(id))
            .is_some_and(|s| pending.human[s.side.index()])
    }

    /// Applies one action in the pending battle.
    pub fn battle_action(&mut self, action: realm_combat::Action) -> Result<Vec<BattleEvent>, GameError> {
        let pending = self.battle.as_mut().ok_or(GameError::NoBattle)?;
        pending.battle.apply(action).map_err(|e| GameError::Battle(format!("{e:?}")))
    }

    /// Lets the computer play one action for its side.
    pub fn battle_ai_step(&mut self) -> Result<Vec<BattleEvent>, GameError> {
        let pending = self.battle.as_mut().ok_or(GameError::NoBattle)?;
        let action = choose_action(&pending.battle);
        pending.battle.apply(action).map_err(|e| GameError::Battle(format!("{e:?}")))
    }

    /// Plays the rest of the battle with the computer for both sides.
    pub fn auto_resolve(&mut self) -> Result<BattleReport, GameError> {
        let mut guard = 0;
        while self.battle.as_ref().is_some_and(|b| b.battle.outcome().is_none()) && guard < 100_000 {
            self.battle_ai_step()?;
            guard += 1;
        }
        self.finish_battle()
    }

    /// Once the battle has an outcome, applies it to the world and clears it.
    pub fn finish_battle(&mut self) -> Result<BattleReport, GameError> {
        let pending = self.battle.as_ref().ok_or(GameError::NoBattle)?;
        let outcome = pending.battle.outcome().ok_or(GameError::BattleInProgress)?.clone();
        let pending = self.battle.take().ok_or(GameError::NoBattle)?;
        let note = self.battle_note(&pending);
        let attacker_won = outcome.winner == Side::Attacker;
        let mut report = BattleReport { attacker_won, experience: outcome.experience, captured_town: None, level_ups: 0 };
        let retreated = outcome.ending == realm_combat::Ending::Retreated;

        // Survivors go back to their owners.
        if let Some(h) = self.world.hero_mut(pending.attacker) {
            h.army = outcome.survivors[0].clone();
            h.machines = outcome.machines_left[0].clone();
            if let Some(f) = outcome.focus_left[0] {
                h.focus = f;
            }
        }
        match pending.opponent {
            Opponent::Guard(tile) => {
                if attacker_won {
                    let tier = match self.world.objects.get(&tile) {
                        Some(MapObject::Guard { unit, .. }) => self.content.unit(unit).map_or(1, |u| u.tier),
                        _ => 1,
                    };
                    self.world.remove_guard(tile);
                    // Guards often sit on a hoard; stronger creatures guard rarer things.
                    if self.roll(100) < 45 {
                        let rarity = self.roll_rarity(tier);
                        self.find_artifact(pending.attacker, rarity);
                    }
                } else if let Some(MapObject::Guard { count, .. }) = self.world.objects.get_mut(&tile) {
                    let left: u32 = outcome.survivors[1].stacks().map(|s| s.count).sum();
                    *count = left.max(1);
                }
            }
            Opponent::Hero(id) => {
                if let Some(h) = self.world.hero_mut(id) {
                    h.army = outcome.survivors[1].clone();
                    h.machines = outcome.machines_left[1].clone();
                    if let Some(f) = outcome.focus_left[1] {
                        h.focus = f;
                    }
                }
                if attacker_won {
                    // Beaten or fled, the defending hero leaves the map.
                    let name = self.hero_name(id);
                    self.seize_artifacts(id, pending.attacker);
                    self.world.remove_hero(id);
                    self.log(if retreated { format!("{name} flees the field.") } else { format!("{name} is lost.") });
                }
            }
            Opponent::Town(id) => {
                if let Some(t) = self.towns.get_mut(id.0 as usize) {
                    t.garrison = outcome.survivors[1].clone();
                }
                if attacker_won {
                    if let Some(owner) = self.world.hero(pending.attacker).map(|h| h.owner) {
                        self.capture_town(id, owner);
                        report.captured_town = Some(id);
                    }
                }
            }
        }

        let winner_hero = if attacker_won {
            Some(pending.attacker)
        } else if let Opponent::Hero(id) = pending.opponent {
            Some(id)
        } else {
            None
        };
        if let Some(id) = winner_hero {
            report.level_ups = self.grant_experience(id, outcome.experience);
        }
        // A hero that fled keeps its survivors but is done for the day.
        if retreated && !attacker_won {
            if let Some(h) = self.world.hero_mut(pending.attacker) {
                h.movement = 0;
            }
        }
        // A beaten attacking hero with no army left leaves the map.
        let attacker_gone = !attacker_won && self.world.hero(pending.attacker).is_none_or(|h| h.army.is_empty());
        if attacker_gone {
            let name = self.hero_name(pending.attacker);
            if let Opponent::Hero(victor) = pending.opponent {
                self.seize_artifacts(pending.attacker, victor);
            }
            self.world.remove_hero(pending.attacker);
            self.log(format!("{name} has fallen."));
        } else {
            let name = self.hero_name(pending.attacker);
            self.log(if attacker_won { format!("{name} is victorious!") } else { format!("{name} was beaten back.") });
        }
        self.note_battle(note, attacker_won);
        self.check_defeats();
        Ok(report)
    }

    /// Adds experience and applies level-ups; returns how many levels were gained.
    fn grant_experience(&mut self, hero: HeroId, amount: u64) -> u32 {
        let Some(h) = self.world.hero(hero) else { return 0 };
        let learning = u64::from(h.skill_rank(SkillKind::Learning));
        let amount = self.week_experience(amount * (100 + 15 * learning) / 100);
        let start = h.level;
        let gained = self.raise_levels(hero, amount);
        for _ in 0..gained {
            self.offer_skills(hero);
        }
        if gained > 0 {
            let name = self.hero_name(hero);
            self.log(format!("{name} reaches level {}.", start + gained));
        }
        gained
    }

    /// Adds experience and applies the attribute cycle; returns how many levels were gained.
    fn raise_levels(&mut self, hero: HeroId, amount: u64) -> u32 {
        let Some(h) = self.world.hero_mut(hero) else { return 0 };
        h.experience += amount;
        let mut gained = 0;
        while h.experience >= experience_for_level(h.level) {
            h.level += 1;
            gained += 1;
            // Attributes rise in a fixed cycle: might, ward, arcana, lore.
            match h.level % 4 {
                0 => h.attributes.might += 1,
                1 => h.attributes.ward += 1,
                2 => h.attributes.arcana += 1,
                _ => h.attributes.lore += 1,
            }
        }
        gained
    }

    // -----------------------------------------------------------------------------------------
    // Skills and artifacts
    // -----------------------------------------------------------------------------------------

    /// A number in `0..n` from the session's seeded sequence.
    fn roll(&mut self, n: u64) -> u64 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.seed >> 33) % n.max(1)
    }

    /// Rarity of a found treasure. `tier` is the guarding creature's tier, 0 for none.
    fn roll_rarity(&mut self, tier: u8) -> u8 {
        let r = self.roll(100);
        let (rare, uncommon) = match tier {
            0..=2 => (4, 30),
            3..=4 => (12, 50),
            _ => (30, 75),
        };
        if r < rare {
            3
        } else if r < uncommon {
            2
        } else {
            1
        }
    }

    /// Gives `hero` a random treasure of `rarity` it does not already carry. A hero whose
    /// packs are full sells the find for gold instead.
    fn find_artifact(&mut self, hero: HeroId, rarity: u8) {
        let Some(h) = self.world.hero(hero) else { return };
        let carried: Vec<ArtifactId> = h.artifacts.iter().map(|a| a.id.clone()).collect();
        let full = h.artifacts.len() >= MAX_ARTIFACTS;
        let owner = h.owner;
        // Prefer the rolled rarity; failing that, anything the hero does not carry yet.
        let unseen = |a: &&realm_core::ArtifactDef| !carried.contains(&a.id);
        let mut pool: Vec<_> = self.content.artifacts.iter().filter(unseen).filter(|a| a.rarity == rarity).collect();
        if pool.is_empty() {
            pool = self.content.artifacts.iter().filter(unseen).collect();
        }
        let pool: Vec<_> = pool.into_iter().map(|a| (a.id.clone(), a.name.clone(), a.bonus, a.rarity)).collect();
        if pool.is_empty() {
            let gold = 750 * i64::from(rarity);
            if let Some(p) = self.world.player_mut(owner) {
                p.resources.gold += gold;
            }
            let hero_name = self.hero_name(hero);
            self.log(format!("{hero_name} finds a treasure already owned: sold for {gold} gold."));
            return;
        }
        let (id, name, bonus, rarity) = pool[self.roll(pool.len() as u64) as usize].clone();
        let hero_name = self.hero_name(hero);
        if full {
            let gold = 750 * i64::from(rarity);
            if let Some(p) = self.world.player_mut(owner) {
                p.resources.gold += gold;
            }
            self.log(format!("{hero_name} finds the {name}, but has no room: sold for {gold} gold."));
            return;
        }
        if let Some(h) = self.world.hero_mut(hero) {
            h.artifacts.push(Artifact { id, bonus });
        }
        self.log(format!("{hero_name} finds the {name}!"));
    }

    /// The victor takes what the beaten hero carried, as far as there is room.
    fn seize_artifacts(&mut self, loser: HeroId, victor: HeroId) {
        let Some(spoils) = self.world.hero_mut(loser).map(|h| std::mem::take(&mut h.artifacts)) else { return };
        let rarity_of = |a: &Artifact| self.content.artifact(&a.id).map_or(1, |d| i64::from(d.rarity));
        let prices: Vec<i64> = spoils.iter().map(rarity_of).collect();
        let (mut taken, mut sold) = (0, 0i64);
        let mut owner = None;
        if let Some(v) = self.world.hero_mut(victor) {
            owner = Some(v.owner);
            for (a, rarity) in spoils.into_iter().zip(prices) {
                if v.artifacts.len() < MAX_ARTIFACTS && !v.artifacts.iter().any(|c| c.id == a.id) {
                    v.artifacts.push(a);
                    taken += 1;
                } else {
                    sold += 750 * rarity;
                }
            }
        }
        if let (Some(owner), true) = (owner, sold > 0) {
            if let Some(p) = self.world.player_mut(owner) {
                p.resources.gold += sold;
            }
            let name = self.hero_name(victor);
            self.log(format!("{name} sells spoils with no room for them: {sold} gold."));
        }
        if taken > 0 {
            let name = self.hero_name(victor);
            self.log(format!("{name} claims {taken} treasure{} from the fallen.", if taken == 1 { "" } else { "s" }));
        }
    }

    /// Queues a level-up choice of two skills. Computer heroes choose at once.
    fn offer_skills(&mut self, hero: HeroId) {
        let Some(h) = self.world.hero(hero) else { return };
        let mut pool = h.learnable();
        // Raising a known skill and learning a new one are both usually on offer.
        let known: Vec<SkillKind> = pool.iter().copied().filter(|&k| h.skill_rank(k) > 0).collect();
        let fresh: Vec<SkillKind> = pool.iter().copied().filter(|&k| h.skill_rank(k) == 0).collect();
        let owner = h.owner;
        let mut offer = Vec::new();
        if !known.is_empty() && !fresh.is_empty() && self.roll(3) != 0 {
            offer.push(known[self.roll(known.len() as u64) as usize]);
            offer.push(fresh[self.roll(fresh.len() as u64) as usize]);
        } else {
            while offer.len() < 2 && !pool.is_empty() {
                let i = self.roll(pool.len() as u64) as usize;
                offer.push(pool.remove(i));
            }
        }
        if offer.is_empty() {
            return;
        }
        if self.controller(owner) == Controller::Computer {
            // Prefer what makes armies hit harder, then whatever comes first.
            let pick = offer
                .iter()
                .copied()
                .max_by_key(|k| matches!(k, SkillKind::Swordcraft | SkillKind::Bulwark | SkillKind::Pathfinding))
                .unwrap_or(offer[0]);
            self.apply_skill(hero, pick);
        } else if let Some(h) = self.world.hero_mut(hero) {
            h.skill_offers.push(offer);
        }
    }

    fn apply_skill(&mut self, hero: HeroId, kind: SkillKind) {
        let Some(h) = self.world.hero_mut(hero) else { return };
        if !h.learn(kind) {
            return;
        }
        let rank = h.skill_rank(kind);
        let (owner, at, sight) = (h.owner, h.position, realm_adventure::hero_sight(h));
        if kind == SkillKind::Scouting {
            self.world.reveal(owner, at, sight);
        }
        let name = self.hero_name(hero);
        self.log(format!("{name} {} {}.", if rank == 1 { "learns" } else { "improves" }, kind.name()));
    }

    /// Experience a chest of `gold` is worth instead.
    pub fn chest_experience(gold: i64) -> u64 {
        u64::try_from(gold.max(0)).unwrap_or(0) * 4 / 5
    }

    /// Settles an opened chest: keep the gold, or turn it into experience for the hero.
    pub fn open_chest(&mut self, hero: HeroId, keep_gold: bool) -> Result<u32, GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let owner = h.owner;
        let gold = self.world.hero_mut(hero).and_then(|h| h.chest.take()).ok_or(GameError::NoChest)?;
        if keep_gold {
            if let Some(p) = self.world.player_mut(owner) {
                p.resources.gold += gold;
            }
            return Ok(0);
        }
        let name = self.hero_name(hero);
        let experience = Self::chest_experience(gold);
        self.log(format!("{name} shares out the gold and gains {experience} experience."));
        Ok(self.grant_experience(hero, experience))
    }

    /// What the pending battle will end like if the computer plays both sides: the same
    /// result a quick battle gives. `None` without a battle.
    pub fn forecast(&self) -> Option<Forecast> {
        let pending = self.battle.as_ref()?;
        let mut battle = pending.battle.clone();
        let mut steps = 0;
        while battle.outcome().is_none() && steps < 100_000 {
            battle.apply(choose_action(&battle)).ok()?;
            steps += 1;
        }
        let outcome = battle.outcome()?;
        let before = self.world.hero(pending.attacker)?.army.clone();
        let mut losses = Vec::new();
        for stack in before.stacks() {
            let left: u32 = outcome.survivors[0].stacks().filter(|s| s.unit == stack.unit).map(|s| s.count).sum();
            if left < stack.count && !losses.iter().any(|(u, _)| u == &stack.unit) {
                let had: u32 = before.stacks().filter(|s| s.unit == stack.unit).map(|s| s.count).sum();
                losses.push((stack.unit.clone(), had.saturating_sub(left)));
            }
        }
        Some(Forecast { attacker_won: outcome.winner == Side::Attacker, losses, experience: outcome.experience })
    }

    /// Settles the hero's oldest level-up choice with `kind`, which must be on offer.
    pub fn choose_skill(&mut self, hero: HeroId, kind: SkillKind) -> Result<(), GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        if !h.skill_offers.first().is_some_and(|o| o.contains(&kind)) {
            return Err(GameError::NoSkillChoice);
        }
        let later = match self.world.hero_mut(hero) {
            Some(h) => {
                h.skill_offers.remove(0);
                std::mem::take(&mut h.skill_offers).len()
            }
            None => 0,
        };
        self.apply_skill(hero, kind);
        // Later choices were rolled before this one; roll them again against what the hero
        // knows now, so none offers a skill it can no longer take.
        for _ in 0..later {
            self.offer_skills(hero);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Saving
    // -----------------------------------------------------------------------------------------

    pub fn save_json(&self) -> Result<String, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let data = SaveData { world: self.world.clone(), towns: self.towns.clone(), next_hero: self.next_hero, seed: self.seed, log: self.log.clone(), difficulty: self.difficulty, sleeping: self.orders.sleeping.clone(), scenario: self.scenario.clone() };
        serde_json::to_string(&data).map_err(|e| GameError::Setup(e.to_string()))
    }

    pub fn load_json(content: Content, json: &str) -> Result<GameSession, GameError> {
        let data: SaveData = serde_json::from_str(json).map_err(|e| GameError::Setup(e.to_string()))?;
        let mut session = GameSession { content, world: data.world, towns: data.towns, battle: None, log: data.log, next_hero: data.next_hero, seed: data.seed, difficulty: data.difficulty, orders: crate::orders::Orders { sleeping: data.sleeping, ..Default::default() }, scenario: data.scenario, guard_offer: None, walks: Vec::new() };
        session.restore_perks();
        Ok(session)
    }
}

/// Owner of a town, for the adventure crate's ownership callbacks.
pub fn owner_of(towns: &[Town], id: TownId) -> Option<PlayerId> {
    towns.get(id.0 as usize).and_then(|t| t.owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_player(controllers: [Controller; 2]) -> GameSession {
        at_level(controllers, Difficulty::Normal)
    }

    fn at_level(controllers: [Controller; 2], level: Difficulty) -> GameSession {
        let content = Content::load_embedded().expect("content");
        let factions: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame {
            players: vec![
                PlayerSetup { name: "Red".into(), faction: factions[0].clone(), controller: controllers[0] },
                PlayerSetup { name: "Blue".into(), faction: factions[1].clone(), controller: controllers[1] },
            ],
            size: MapSize::Small,
            seed: 7,
            difficulty: level,
            goal: Default::default(),
        };
        GameSession::new_game(content, &setup).expect("game starts")
    }

    fn guard_total(s: &GameSession) -> u32 {
        s.world.objects.values().map(|o| if let MapObject::Guard { count, .. } = o { *count } else { 0 }).sum()
    }

    fn army_size(s: &GameSession, owner: PlayerId) -> u32 {
        s.world.heroes.iter().filter(|h| h.owner == owner).flat_map(|h| h.army.stacks()).map(|st| st.count).sum()
    }

    #[test]
    fn easy_favours_the_human_and_hard_the_computer() {
        let seats = [Controller::Human, Controller::Computer];
        let normal = at_level(seats, Difficulty::Normal);
        let easy = at_level(seats, Difficulty::Easy);
        let hard = at_level(seats, Difficulty::Hard);
        let gold = |s: &GameSession, p: u8| s.world.player(PlayerId(p)).unwrap().resources.gold;
        assert_eq!(gold(&easy, 0), 2 * gold(&normal, 0));
        assert!(gold(&easy, 1) < gold(&normal, 1));
        assert!(gold(&hard, 1) > gold(&normal, 1));
        assert!(guard_total(&easy) < guard_total(&normal));
        assert!(guard_total(&hard) > guard_total(&normal));
        assert!(army_size(&easy, PlayerId(0)) > army_size(&normal, PlayerId(0)));
        assert!(army_size(&easy, PlayerId(1)) < army_size(&normal, PlayerId(1)));
    }

    #[test]
    fn a_move_is_recorded_as_a_walk_from_where_the_hero_stood() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap();
        let (id, at) = (hero.id, hero.position);
        let to = at
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.step_cost(at, t).is_some() && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
            .unwrap();
        s.move_hero(id, to).unwrap();
        assert_eq!(s.walks, vec![Walk { hero: id, owner: PlayerId(0), tiles: vec![at, to] }]);
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &s.save_json().unwrap()).unwrap();
        assert!(loaded.walks.is_empty(), "walks are not saved");
    }

    #[test]
    fn difficulty_survives_a_save() {
        let s = at_level([Controller::Human, Controller::Computer], Difficulty::Easy);
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &s.save_json().unwrap()).unwrap();
        assert_eq!(loaded.difficulty, Difficulty::Easy);
    }

    #[test]
    fn new_game_seats_players_with_towns_and_heroes() {
        let s = two_player([Controller::Human, Controller::Human]);
        assert_eq!(s.world.players.len(), 2);
        assert_eq!(s.world.heroes.len(), 2);
        assert!(s.towns.iter().filter(|t| t.owner.is_some()).count() >= 2);
        for t in s.towns.iter().filter(|t| t.owner.is_some()) {
            assert!(!t.available.is_empty(), "{} has recruits", t.name);
        }
        assert!(s.world.heroes.iter().all(|h| !h.army.is_empty() && h.movement > 0));
    }

    #[test]
    fn build_recruit_and_end_turn() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().id;
        s.build(town, &BuildingId::new("common.tavern")).expect("tavern");
        assert!(s.build(town, &BuildingId::new("common.fort")).is_err(), "one build per day");
        let foreign = s.content.buildings.iter().find(|b| b.faction.as_ref().is_some_and(|f| *f != s.town(town).unwrap().faction)).unwrap().id.clone();
        assert!(s.build(town, &foreign).is_err(), "no other faction's buildings");
        let (unit, _) = s.town(town).unwrap().available[0].clone();
        let gold = s.current_player().resources.gold;
        s.recruit(town, &unit, 2).expect("recruit");
        assert!(s.current_player().resources.gold < gold);
        s.end_turn().unwrap();
        assert_eq!(s.world.current_player, PlayerId(1));
        s.end_turn().unwrap();
        assert_eq!(s.world.date.day, 2);
        assert!(s.build(town, &BuildingId::new("common.fort")).is_ok(), "new day, new build");
    }

    #[test]
    fn heroes_walk_and_battles_resolve() {
        let mut s = two_player([Controller::Computer, Controller::Computer]);
        let hero = s.world.heroes[0].id;
        // Walk towards every guard until one battle happens.
        let guards: Vec<Tile> = s
            .world
            .objects
            .iter()
            .filter(|(_, o)| matches!(o, MapObject::Guard { .. }))
            .map(|(t, _)| *t)
            .collect();
        let mut fought = false;
        'outer: for _day in 0..20 {
            for g in &guards {
                let _ = s.move_hero(hero, *g);
                if s.battle.is_some() {
                    s.auto_resolve().expect("resolves");
                    fought = true;
                    break 'outer;
                }
            }
            s.end_turn().unwrap();
            while s.world.current_player != PlayerId(0) {
                s.end_turn().unwrap();
            }
        }
        assert!(fought, "hero reached a guard within 20 days");
        assert!(s.battle.is_none());
    }

    #[test]
    fn take_garrison_moves_troops_to_hero() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().clone();
        let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let (unit, _) = town.available[0].clone();
        s.recruit(town.id, &unit, 1).unwrap();
        assert!(!s.town(town.id).unwrap().garrison.is_empty(), "no hero in town: recruits garrison");
        s.world.hero_mut(hero).unwrap().position = town.position;
        let before: u32 = s.world.hero(hero).unwrap().army.stacks().map(|x| x.count).sum();
        s.take_garrison(hero).unwrap();
        let after: u32 = s.world.hero(hero).unwrap().army.stacks().map(|x| x.count).sum();
        assert_eq!(after, before + 1);
        assert!(s.town(town.id).unwrap().garrison.is_empty());
    }

    #[test]
    fn level_ups_offer_skills_to_humans_and_computers_choose() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        let red = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let blue = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
        assert_eq!(s.grant_experience(red, 1000), 1);
        let offer = s.world.hero(red).unwrap().skill_offers[0].clone();
        assert_eq!(offer.len(), 2);
        assert_ne!(offer[0], offer[1]);
        let not_offered = SkillKind::ALL.into_iter().find(|k| !offer.contains(k)).unwrap();
        assert_eq!(s.choose_skill(red, not_offered), Err(GameError::NoSkillChoice));
        s.choose_skill(red, offer[1]).unwrap();
        let h = s.world.hero(red).unwrap();
        assert!(h.skill_offers.is_empty());
        assert_eq!(h.skill_rank(offer[1]), 1);

        s.grant_experience(blue, 5000);
        let b = s.world.hero(blue).unwrap();
        assert!(b.level >= 3);
        assert!(b.skill_offers.is_empty(), "the computer chooses at once");
        // One skill a level, besides the specialty's starting skill.
        assert_eq!(b.skills.iter().map(|k| u32::from(k.rank)).sum::<u32>(), b.level);
    }

    #[test]
    fn artifacts_strengthen_and_change_hands() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let red = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let blue = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
        let might = s.world.hero(red).unwrap().effective_attributes().might;
        s.find_artifact(red, 3);
        s.find_artifact(red, 1);
        let h = s.world.hero(red).unwrap();
        assert_eq!(h.artifacts.len(), 2);
        let side = s.hero_side(h);
        assert_eq!(side.hero.unwrap().attributes, h.effective_attributes(), "battles see the bonuses");
        assert!(h.effective_attributes().might >= might);
        s.seize_artifacts(red, blue);
        assert!(s.world.hero(red).unwrap().artifacts.is_empty());
        assert_eq!(s.world.hero(blue).unwrap().artifacts.len(), 2);
    }

    #[test]
    fn later_offers_follow_earlier_choices() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let red = s.world.heroes[0].id;
        {
            let h = s.world.hero_mut(red).unwrap();
            for k in [SkillKind::Swordcraft, SkillKind::Bulwark, SkillKind::Sorcery, SkillKind::Estates] {
                h.learn(k);
            }
            h.learn(SkillKind::Swordcraft);
            h.skill_offers = vec![vec![SkillKind::Swordcraft, SkillKind::Learning], vec![SkillKind::Swordcraft, SkillKind::Scouting]];
        }
        s.choose_skill(red, SkillKind::Swordcraft).unwrap();
        let h = s.world.hero(red).unwrap();
        assert_eq!(h.skill_rank(SkillKind::Swordcraft), 3);
        assert_eq!(h.skill_offers.len(), 1, "the second choice is still owed");
        assert!(!h.skill_offers[0].contains(&SkillKind::Swordcraft), "re-rolled without the capped skill");
        assert!(h.skill_offers[0].iter().all(|k| h.learnable().contains(k)));
    }

    #[test]
    fn humans_choose_gold_or_experience_from_a_chest() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        let red = s.world.heroes[0].id;
        let gold = s.current_player().resources.gold;
        s.handle_event(red, &AdventureEvent::ChestOpened { player: PlayerId(0), gold: 1000 });
        // The adventure crate pays the gold before the session hears of it; here it did not.
        assert_eq!(s.current_player().resources.gold, gold - 1000);
        assert_eq!(s.world.hero(red).unwrap().chest, Some(1000));
        assert_eq!(s.open_chest(red, false), Ok(0));
        assert_eq!(s.world.hero(red).unwrap().experience, 800);
        assert_eq!(s.open_chest(red, true), Err(GameError::NoChest));

        s.world.hero_mut(red).unwrap().chest = Some(500);
        s.open_chest(red, true).unwrap();
        assert_eq!(s.current_player().resources.gold, gold - 500);
        assert!(s.world.hero(red).unwrap().chest.is_none());
    }

    #[test]
    fn the_forecast_is_what_a_quick_battle_gives() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        let hero = s.world.heroes[0].id;
        let guard = *s.world.objects.iter().find(|(_, o)| matches!(o, MapObject::Guard { .. })).unwrap().0;
        s.start_battle(hero, Opponent::Guard(guard)).unwrap();
        let forecast = s.forecast().unwrap();
        let before = s.world.hero(hero).unwrap().army.clone();
        let report = s.auto_resolve().unwrap();
        assert_eq!(forecast.attacker_won, report.attacker_won);
        assert_eq!(forecast.experience, report.experience);
        if let Some(after) = s.world.hero(hero) {
            for (unit, lost) in &forecast.losses {
                let count = |a: &Army| a.stacks().filter(|st| &st.unit == unit).map(|st| st.count).sum::<u32>();
                assert_eq!(count(&before) - count(&after.army), *lost);
            }
        }
    }

    #[test]
    fn full_packs_sell_the_find() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let red = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        for _ in 0..MAX_ARTIFACTS {
            s.find_artifact(red, 1);
        }
        assert_eq!(s.world.hero(red).unwrap().artifacts.len(), MAX_ARTIFACTS);
        let gold = s.current_player().resources.gold;
        s.find_artifact(red, 2);
        assert_eq!(s.world.hero(red).unwrap().artifacts.len(), MAX_ARTIFACTS);
        assert_eq!(s.current_player().resources.gold, gold + 1500);
    }

    #[test]
    fn estates_pay_each_morning() {
        let mut s = two_player([Controller::Human, Controller::Human]);
        let red = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let base = {
            let mut t = two_player([Controller::Human, Controller::Human]);
            t.end_turn().unwrap();
            t.end_turn().unwrap();
            t.world.player(PlayerId(0)).unwrap().resources.gold
        };
        s.world.hero_mut(red).unwrap().learn(SkillKind::Estates);
        s.end_turn().unwrap();
        s.end_turn().unwrap();
        assert_eq!(s.world.player(PlayerId(0)).unwrap().resources.gold, base + 250);
    }

    #[test]
    fn skills_and_artifacts_survive_a_save() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        let red = s.world.heroes[0].id;
        s.find_artifact(red, 2);
        s.grant_experience(red, 1000);
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &s.save_json().unwrap()).unwrap();
        assert_eq!(loaded.world.hero(red), s.world.hero(red));
    }

    #[test]
    fn old_saves_load_without_skills() {
        let mut s = two_player([Controller::Human, Controller::Computer]);
        for h in &mut s.world.heroes {
            h.skills.clear();
        }
        let json = s.save_json().unwrap().replace(",\"artifacts\":[],\"skills\":[],\"skill_offers\":[]", "");
        assert!(!json.contains("skill_offers"));
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).unwrap();
        assert!(loaded.world.heroes.iter().all(|h| h.skills.is_empty()));
    }

    #[test]
    fn old_saves_load_without_map_spell_casts() {
        let s = two_player([Controller::Human, Controller::Computer]);
        let json = s.save_json().unwrap().replace(",\"cast_today\":[]", "");
        assert!(!json.contains("cast_today"));
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).unwrap();
        assert!(loaded.world.heroes.iter().all(|h| h.cast_today.is_empty()));
    }

    #[test]
    fn save_round_trip() {
        let s = two_player([Controller::Human, Controller::Computer]);
        let json = s.save_json().unwrap();
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).unwrap();
        assert_eq!(loaded.world, s.world);
        assert_eq!(loaded.towns, s.towns);
    }
}
