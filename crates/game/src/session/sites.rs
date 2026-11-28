//! The map's sites: creature lairs and caves, trading posts, observatories, wellsprings,
//! mills, hermits, charm fonts, signposts and relics.

use super::{GameError, GameSession};
use realm_adventure::{signpost_text, AdventureEvent, Lesson, MapObject, HERMIT_ATTRIBUTE_GAIN};
use realm_core::{Artifact, ArtifactId, HeroId, ResourceKind, Resources, Tile, UnitId, MAX_ARTIFACTS};
use realm_town::market::{self, TRADING_POST_MARKUP};
use realm_town::{RecruitError, Trade, TradeError};

/// What a relic fetches when the finder cannot keep it, per point of rarity.
pub const RELIC_SALE_GOLD: i64 = 750;

/// A lair, or a cleared cave of its owner's, that a hero stands in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LairView {
    pub tile: Tile,
    pub unit: UnitId,
    pub available: u32,
    /// What one creature costs.
    pub cost: Resources,
    /// A cleared creature cave rather than a lair.
    pub cave: bool,
}

impl GameSession {
    /// How many creatures a lair of `unit` gathers each week: half a town dwelling's growth.
    pub fn lair_growth(&self, unit: &UnitId) -> u32 {
        self.content
            .unit(unit)
            .map_or(1, |u| u32::try_from(u.weekly_growth / 2).unwrap_or(0).max(1))
    }

    /// The victor over a cave's keepers takes it, with a week of creatures waiting.
    pub(super) fn take_cave(&mut self, tile: Tile, victor: HeroId) {
        let Some(owner) = self.world.hero(victor).map(|h| h.owner) else { return };
        let Some(MapObject::Cave { unit, .. }) = self.world.objects.get(&tile) else { return };
        let unit = unit.clone();
        let stock = self.lair_growth(&unit);
        if self.world.clear_cave(tile, owner, stock) {
            let name = self.unit_name(&unit);
            self.log(format!("The cave of {name} is cleared: {stock} offer to serve for pay."));
        }
    }

    /// Lairs fill up and wellsprings refill. Run at the start of every week, and once when
    /// the game begins so that lairs are stocked from the first day.
    pub(crate) fn refresh_sites(&mut self) {
        let growth: Vec<(UnitId, u32)> =
            self.content.units.iter().map(|u| (u.id.clone(), self.lair_growth(&u.id))).collect();
        self.world.refresh_sites(|unit| growth.iter().find(|(u, _)| u == unit).map_or(1, |(_, g)| *g));
    }

    /// The lair `hero` stands in, or the cleared cave under its owner's flag, if any.
    pub fn lair_under(&self, hero: HeroId) -> Option<LairView> {
        let h = self.world.hero(hero)?;
        let at = h.position;
        let (unit, available, cave) = match self.world.objects.get(&at)? {
            MapObject::Lair { unit, available, .. } => (unit, *available, false),
            MapObject::Cave { unit, guards: 0, available, owner } if *owner == Some(h.owner) => {
                (unit, *available, true)
            }
            _ => return None,
        };
        Some(LairView {
            tile: at,
            unit: unit.clone(),
            available,
            cost: self.content.unit(unit).map(|u| u.cost).unwrap_or_default(),
            cave,
        })
    }

    /// The most of the lair's creatures `hero` could recruit now: no more than wait there
    /// and the treasury pays for, and none if the army has no room.
    pub fn lair_most(&self, hero: HeroId) -> u32 {
        let (Some(lair), Some(h)) = (self.lair_under(hero), self.world.hero(hero)) else { return 0 };
        let mut room = h.army.clone();
        if !room.add(&lair.unit, 1) {
            return 0;
        }
        let held = self.world.player(h.owner).map(|p| p.resources).unwrap_or_default();
        let affordable = ResourceKind::ALL
            .into_iter()
            .filter(|&k| lair.cost.get(k) > 0)
            .map(|k| held.get(k).max(0) / lair.cost.get(k))
            .min()
            .unwrap_or(i64::from(lair.available));
        lair.available.min(u32::try_from(affordable).unwrap_or(u32::MAX))
    }

    /// Recruits `count` creatures from the lair `hero` stands in, at their full price.
    pub fn recruit_from_lair(&mut self, hero: HeroId, count: u32) -> Result<(), GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let owner = h.owner;
        let lair = self.lair_under(hero).ok_or(GameError::Recruit(RecruitError::NotAvailable))?;
        if count == 0 {
            return Err(GameError::Recruit(RecruitError::NotAvailable));
        }
        if count > lair.available {
            return Err(GameError::Recruit(RecruitError::NotEnoughInPool));
        }
        let price = lair.cost.scaled(i64::from(count));
        let held = self.world.player(owner).map(|p| p.resources).unwrap_or_default();
        if !held.covers(&price) {
            return Err(GameError::Recruit(RecruitError::CannotAfford));
        }
        let h = self.world.hero_mut(hero).ok_or(GameError::UnknownHero)?;
        if !h.army.add(&lair.unit, count) {
            return Err(GameError::Recruit(RecruitError::ArmyFull));
        }
        if let Some(p) = self.world.player_mut(owner) {
            p.resources = held - price;
        }
        if let Some(MapObject::Lair { available, .. } | MapObject::Cave { available, .. }) =
            self.world.objects.get_mut(&lair.tile)
        {
            *available -= count;
        }
        let name = self.unit_name(&lair.unit);
        let place = if lair.cave { "cave" } else { "lair" };
        self.log(format!("Recruited {count} {name} from the {place}."));
        Ok(())
    }

    pub(super) fn unit_name(&self, unit: &UnitId) -> String {
        self.content.unit(unit).map_or_else(|| unit.to_string(), |u| u.name.clone())
    }

    /// Whether `hero` stands at a trading post.
    pub fn at_trading_post(&self, hero: HeroId) -> bool {
        self.world
            .hero(hero)
            .is_some_and(|h| matches!(self.world.objects.get(&h.position), Some(MapObject::TradingPost)))
    }

    /// What offering `amount` of `give` brings at a trading post.
    pub fn post_quote(&self, give: ResourceKind, get: ResourceKind, amount: i64) -> Result<Trade, GameError> {
        market::quote_at(TRADING_POST_MARKUP, give, get, amount).map_err(GameError::Trade)
    }

    /// The least of `give` that buys `wanted` of `get` at a trading post.
    pub fn post_price(&self, give: ResourceKind, get: ResourceKind, wanted: i64) -> Result<i64, GameError> {
        market::price_at(TRADING_POST_MARKUP, give, get, wanted).map_err(GameError::Trade)
    }

    /// Trades at the trading post `hero` stands on, for the hero's owner. Only what buys
    /// whole units is taken.
    pub fn post_trade(&mut self, hero: HeroId, give: ResourceKind, get: ResourceKind, amount: i64) -> Result<Trade, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let owner = self.world.hero(hero).ok_or(GameError::UnknownHero)?.owner;
        if owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        if !self.at_trading_post(hero) {
            return Err(GameError::Trade(TradeError::NoMarket));
        }
        let trade = self.post_quote(give, get, amount)?;
        let trader = self.world.player_mut(owner).ok_or(GameError::NotYourTurn)?;
        if trader.resources.get(give) < amount {
            return Err(GameError::Trade(TradeError::CannotAfford));
        }
        *trader.resources.get_mut(give) -= trade.paid;
        *trader.resources.get_mut(get) += trade.received;
        self.log(format!("Traded {} {give:?} for {} {get:?} at the trading post.", trade.paid, trade.received));
        Ok(trade)
    }

    /// Hands `hero` the artifact `id`. A hero who already carries one, or whose packs are
    /// full, sells it instead.
    pub(super) fn give_artifact(&mut self, hero: HeroId, id: &ArtifactId) {
        let Some(def) = self.content.artifact(id).cloned() else { return };
        let Some(h) = self.world.hero(hero) else { return };
        let owner = h.owner;
        let keeps = h.artifacts.len() < MAX_ARTIFACTS && !h.artifacts.iter().any(|a| &a.id == id);
        let hero_name = self.hero_name(hero);
        if !keeps {
            let gold = RELIC_SALE_GOLD * i64::from(def.rarity);
            if let Some(p) = self.world.player_mut(owner) {
                p.resources.gold += gold;
            }
            self.log(format!("{hero_name} finds the {}, but has no room for it: sold for {gold} gold.", def.name));
            return;
        }
        if let Some(h) = self.world.hero_mut(hero) {
            h.artifacts.push(Artifact { id: def.id.clone(), bonus: def.bonus });
        }
        self.log(format!("{hero_name} finds the {}!", def.name));
    }

    /// Writes down a hermit's lesson. A new skill may leave a waiting level-up choice
    /// offering what the hero has no room for now.
    fn hermit_lesson(&mut self, hero: HeroId, lesson: Lesson) {
        let name = self.hero_name(hero);
        match lesson {
            Lesson::Skill(kind) => {
                self.log(format!("The hermit teaches {name} {}.", kind.name()));
                self.mend_skill_offers(hero);
            }
            Lesson::Attribute(attribute) => self.log(format!(
                "The hermit's teaching gives {name} +{HERMIT_ATTRIBUTE_GAIN} {}.",
                format!("{attribute:?}").to_lowercase()
            )),
        }
    }

    /// Reacts to what a hero found at a site.
    pub(super) fn site_event(&mut self, event: &AdventureEvent) {
        match event {
            AdventureEvent::RelicFound { hero, artifact, .. } => self.give_artifact(*hero, artifact),
            AdventureEvent::LairVisited { tile, unit, claimed: true, .. } => {
                let name = self.unit_name(unit);
                let cave = matches!(self.world.objects.get(tile), Some(MapObject::Cave { .. }));
                let place = if cave { "cave" } else { "lair" };
                self.log(format!("Claimed a {place} of {name}."));
            }
            AdventureEvent::MillCollected { hero, tile, yielded } => {
                let wind = matches!(self.world.objects.get(tile), Some(MapObject::Windmill { .. }));
                let mill = if wind { "windmill" } else { "watermill" };
                let name = self.hero_name(*hero);
                self.log(format!("{name} collects {} at the {mill}.", yield_words(yielded)));
            }
            AdventureEvent::HermitLesson { hero, lesson, .. } => self.hermit_lesson(*hero, *lesson),
            AdventureEvent::FontDrunk { hero, .. } => {
                let name = self.hero_name(*hero);
                self.log(format!("{name} tosses a coin into the charm font: luck for the next battle."));
            }
            AdventureEvent::SignRead { line, .. } => {
                self.log(format!("The signpost reads: \"{}\"", signpost_text(*line)));
            }
            AdventureEvent::ObservatoryUsed { .. } => self.log("From the observatory, distant lands come into view."),
            AdventureEvent::WellspringDrawn { hero, restored, .. } => {
                let name = self.hero_name(*hero);
                self.log(format!("{name} drinks from the wellspring: +{restored} focus."));
            }
            _ => {}
        }
    }
}

/// What a mill handed out, e.g. `600 gold and 3 timber`.
fn yield_words(yielded: &Resources) -> String {
    ResourceKind::ALL
        .into_iter()
        .filter(|&k| yielded.get(k) != 0)
        .map(|k| format!("{} {}", yielded.get(k), format!("{k:?}").to_lowercase()))
        .collect::<Vec<_>>()
        .join(" and ")
}
