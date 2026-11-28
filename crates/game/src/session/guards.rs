//! Neutral guards that size up the hero coming at them: weak ones may flee, some small
//! packs offer to join.

use super::{GameError, GameSession, Opponent};
use realm_adventure::MapObject;
use realm_content::Content;
use realm_core::{Army, Controller, HeroId, SkillKind, Tile, UnitId, PARLEY_JOIN_PERCENT, PARLEY_MOST_TO_JOIN};

/// A hero at least this many times the guard's strength may see it flee or join.
pub const DAUNTING_RATIO: u64 = 3;
/// At this many times the guard's strength it always runs, unless it joins.
const ROUT_RATIO: u64 = 5;
/// Below `ROUT_RATIO`, the chance in percent that a daunted guard flees.
const FLEE_PERCENT: u64 = 60;
/// The chance in percent that a daunted small pack offers to join.
const JOIN_PERCENT: u64 = 25;
/// Packs of at most this many may join: "a few" or "a pack". A hero's Parley raises both
/// this and the chance above (see [`realm_core::PARLEY_JOIN_PERCENT`]).
const MOST_TO_JOIN: u32 = 19;
/// Share of the experience a battle would bring that a guard's flight still brings.
const FLIGHT_EXPERIENCE_DIVISOR: u64 = 4;

/// Neutral creatures waiting for the human's answer to their offer to join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinOffer {
    pub hero: HeroId,
    pub tile: Tile,
    pub unit: UnitId,
    pub count: u32,
}

/// The human's answer to a [`JoinOffer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinAnswer {
    /// Take them into the army, for nothing.
    Accept,
    /// Attack them anyway.
    Fight,
    /// Leave them where they stand.
    Leave,
}

/// How many guards stand there, roughly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbers {
    Few,
    Pack,
    Horde,
}

impl Numbers {
    pub fn of(count: u32) -> Self {
        match count {
            0..=4 => Numbers::Few,
            5..=19 => Numbers::Pack,
            _ => Numbers::Horde,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Numbers::Few => "A few",
            Numbers::Pack => "A pack of",
            Numbers::Horde => "A horde of",
        }
    }
}

/// How a guard measures up to a hero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Odds {
    Weak,
    Even,
    Deadly,
}

impl Odds {
    /// The guard compared with an army of strength `hero`.
    pub fn of(hero: u64, guard: u64) -> Self {
        if hero >= guard.saturating_mul(2) {
            Odds::Weak
        } else if hero.saturating_mul(3) >= guard.saturating_mul(2) {
            Odds::Even
        } else {
            Odds::Deadly
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Odds::Weak => "looks weak",
            Odds::Even => "looks even",
            Odds::Deadly => "looks deadly",
        }
    }
}

/// Rough fighting strength of `count` creatures: `hit points * (attack + defense)` each.
pub fn stack_power(content: &Content, unit: &UnitId, count: u32) -> u64 {
    content.unit(unit).map_or(0, |u| {
        u64::try_from(u.hit_points * (u.attack + u.defense)).unwrap_or(0) * u64::from(count)
    })
}

/// Rough fighting strength of an army, see [`stack_power`].
pub fn army_power(content: &Content, army: &Army) -> u64 {
    army.stacks().map(|s| stack_power(content, &s.unit, s.count)).sum()
}

/// A number in `0..100` fixed by the guard's tile and the hero, the same every time: walking
/// off and coming back does not change the guard's mind.
fn temper(tile: Tile, hero: HeroId, salt: u8) -> u64 {
    [tile.x, tile.y, hero.0 as i32, i32::from(salt)]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
        % 100
}

/// What a guard does when a hero comes at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Fight,
    Flee,
    Join,
}

impl GameSession {
    /// The guard on `tile`, if one stands there.
    fn guard_on(&self, tile: Tile) -> Option<(UnitId, u32)> {
        match self.world.objects.get(&tile) {
            Some(MapObject::Guard { unit, count }) => Some((unit.clone(), *count)),
            _ => None,
        }
    }

    /// How the guard on `tile` would meet `hero`.
    pub fn guard_reaction(&self, hero: HeroId, tile: Tile) -> Reaction {
        let (Some(h), Some((unit, count))) = (self.world.hero(hero), self.guard_on(tile)) else {
            return Reaction::Fight;
        };
        let own = army_power(&self.content, &h.army);
        let theirs = stack_power(&self.content, &unit, count).max(1);
        if own < theirs.saturating_mul(DAUNTING_RATIO) {
            return Reaction::Fight;
        }
        // Parley talks bigger packs round, and more often.
        let parley = usize::from(h.skill_rank(SkillKind::Parley).min(3));
        let most = MOST_TO_JOIN.max(PARLEY_MOST_TO_JOIN[parley]);
        if count <= most && temper(tile, hero, 0) < JOIN_PERCENT + PARLEY_JOIN_PERCENT[parley] {
            return Reaction::Join;
        }
        if own >= theirs.saturating_mul(ROUT_RATIO) || temper(tile, hero, 1) < FLEE_PERCENT {
            Reaction::Flee
        } else {
            Reaction::Fight
        }
    }

    /// Lets the guard on `tile` react to `hero`'s approach. True if it settled things
    /// without a battle: it fled, it joined a computer's hero, or it waits for a human's
    /// answer in [`GameSession::guard_offer`].
    pub(super) fn guard_reacts(&mut self, hero: HeroId, tile: Tile) -> bool {
        // A scenario's guardian neither flees nor changes sides.
        if self.guardian_at(tile).is_some() {
            return false;
        }
        let Some((unit, count)) = self.guard_on(tile) else { return false };
        let mut reaction = self.guard_reaction(hero, tile);
        let Some(owner) = self.world.hero(hero).map(|h| h.owner) else { return false };
        let human = self.controller(owner) == Controller::Human;
        if reaction == Reaction::Join && !human {
            if self.join_army(hero, tile) {
                return true;
            }
            // No room in the army: they run off instead.
            reaction = Reaction::Flee;
        }
        match reaction {
            Reaction::Fight => false,
            Reaction::Join => {
                self.guard_offer = Some(JoinOffer { hero, tile, unit, count });
                true
            }
            Reaction::Flee => {
                self.world.remove_guard(tile);
                let each = self.content.unit(&unit).map_or(1, |u| u64::try_from(u.hit_points).unwrap_or(1));
                let experience = each * u64::from(count) / FLIGHT_EXPERIENCE_DIVISOR;
                let (hero_name, name) = (self.hero_name(hero), self.unit_name(&unit));
                self.log(format!("The {name} flee before {hero_name}."));
                self.grant_experience(hero, experience);
                true
            }
        }
    }

    /// Moves the guard on `tile` into `hero`'s army. False, changing nothing, without room.
    fn join_army(&mut self, hero: HeroId, tile: Tile) -> bool {
        let Some((unit, count)) = self.guard_on(tile) else { return false };
        let Some(h) = self.world.hero_mut(hero) else { return false };
        if !h.army.add(&unit, count) {
            return false;
        }
        self.world.remove_guard(tile);
        let (hero_name, name) = (self.hero_name(hero), self.unit_name(&unit));
        self.log(format!("{count} {name} join {hero_name}."));
        true
    }

    /// Settles the guards' offer to join. Accepting needs room in the army: without it the
    /// offer stands and an error is returned.
    pub fn answer_offer(&mut self, answer: JoinAnswer) -> Result<(), GameError> {
        let offer = self.guard_offer.clone().ok_or(GameError::NoBattle)?;
        match answer {
            JoinAnswer::Accept => {
                if !self.join_army(offer.hero, offer.tile) {
                    return Err(GameError::Recruit(realm_town::RecruitError::ArmyFull));
                }
            }
            JoinAnswer::Fight => {
                self.guard_offer = None;
                return self.start_battle(offer.hero, Opponent::Guard(offer.tile));
            }
            JoinAnswer::Leave => {}
        }
        self.guard_offer = None;
        Ok(())
    }
}
