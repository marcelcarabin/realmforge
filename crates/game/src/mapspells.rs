//! Spells cast on the adventure map: far sight, extra movement, finding treasure and the
//! road home.
//!
//! A hero casts a map spell it knows by paying its focus cost, at most once a day for each
//! spell (the day's casts are forgotten when its owner's next turn begins). Nothing here is
//! random: the same cast on the same map always does the same thing.

use crate::session::{GameError, GameSession};
use realm_adventure::{Map, MapObject};
use realm_core::{HeroId, MapEffect, SpellId, Tile, TownId};

/// Why a map spell could not be cast. A refused cast changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellError {
    /// No such spell in the content.
    UnknownSpell,
    /// The hero has not learnt it.
    NotKnown,
    /// A battle spell: it is cast in battle, not on the map.
    BattleOnly,
    NotEnoughFocus,
    /// The hero has already cast it today.
    CastToday,
    /// No town of the hero's owner it could go to.
    NoTown,
    /// The town named is not the owner's, is where the hero already stands, holds another
    /// hero, or this spell does not let the caster choose it.
    BadTown,
}

impl std::fmt::Display for SpellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SpellError::UnknownSpell => "there is no such spell",
            SpellError::NotKnown => "the hero does not know that spell",
            SpellError::BattleOnly => "that spell is cast in battle",
            SpellError::NotEnoughFocus => "not enough focus",
            SpellError::CastToday => "already cast today",
            SpellError::NoTown => "no free town of yours to go to",
            SpellError::BadTown => "the spell cannot lead there",
        })
    }
}

/// What a map spell did, for the UI to report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapCast {
    /// The fog lifted from this many tiles.
    Revealed { tiles: u32 },
    /// This many movement points were added for today.
    Movement { points: i32 },
    /// This many treasures were found.
    Treasures { found: u32 },
    /// The hero now stands in this town.
    Teleported { town: TownId },
}

/// Treasure Sense lifts the fog this far round each treasure it finds.
const TREASURE_GLIMPSE: i32 = 1;

/// Whether `b` lies in the same rounded disc of `radius` round `a` that the fog uses.
fn within(a: Tile, b: Tile, radius: i32) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    dx * dx + dy * dy <= radius * radius + radius
}

/// How far apart two spots are on the chart, whichever layer each lies on.
fn squared_distance(map: &Map, a: Tile, b: Tile) -> i32 {
    let (a, b) = (map.local(a), map.local(b));
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    dx * dx + dy * dy
}

impl GameSession {
    /// The current player's free towns that `hero` could be carried to, nearest first (ties
    /// by town). A town holding another hero is not free, nor the one the hero stands in.
    pub fn homeward_towns(&self, hero: HeroId) -> Vec<TownId> {
        let Some(h) = self.world.hero(hero) else {
            return Vec::new();
        };
        let mut towns: Vec<(i32, TownId)> = self
            .towns
            .iter()
            .filter(|t| t.owner == Some(h.owner) && t.position != h.position)
            .filter(|t| self.world.hero_at(t.position).is_none())
            .map(|t| (squared_distance(&self.world.map, h.position, t.position), t.id))
            .collect();
        towns.sort();
        towns.into_iter().map(|(_, id)| id).collect()
    }

    /// Why `hero` cannot cast `spell` on the map right now, if it cannot; a town still has to
    /// be found for the road home.
    pub fn map_spell_refusal(&self, hero: HeroId, spell: &SpellId) -> Option<GameError> {
        self.map_spell_check(hero, spell).err()
    }

    fn map_spell_check(&self, hero: HeroId, spell: &SpellId) -> Result<(MapEffect, i32), GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let def = self.content.spell(spell).ok_or(GameError::Spell(SpellError::UnknownSpell))?;
        if !h.spells.contains(spell) {
            return Err(GameError::Spell(SpellError::NotKnown));
        }
        let effect = def.map_effect().ok_or(GameError::Spell(SpellError::BattleOnly))?;
        if h.cast_today.contains(spell) {
            return Err(GameError::Spell(SpellError::CastToday));
        }
        if h.focus < def.focus_cost {
            return Err(GameError::Spell(SpellError::NotEnoughFocus));
        }
        if let MapEffect::Homeward { .. } = effect {
            if self.homeward_towns(hero).is_empty() {
                return Err(GameError::Spell(SpellError::NoTown));
            }
        }
        Ok((effect, def.focus_cost))
    }

    /// `hero` casts the map spell `spell`. `town` names where a Homeward spell that lets the
    /// caster choose goes; without one, and for the plain Homeward, it goes to the nearest
    /// free town. Other spells ignore `town`. Logged to the chronicle.
    pub fn cast_adventure_spell(
        &mut self,
        hero: HeroId,
        spell: &SpellId,
        town: Option<TownId>,
    ) -> Result<MapCast, GameError> {
        let (effect, cost) = self.map_spell_check(hero, spell)?;
        // Where a Homeward goes is settled before anything is paid.
        let destination = match effect {
            MapEffect::Homeward { chosen } => {
                let towns = self.homeward_towns(hero);
                let nearest = towns.first().copied().ok_or(GameError::Spell(SpellError::NoTown))?;
                Some(match town {
                    None => nearest,
                    Some(t) if t == nearest || (chosen && towns.contains(&t)) => t,
                    Some(_) => return Err(GameError::Spell(SpellError::BadTown)),
                })
            }
            _ => None,
        };
        self.orders.undo = None;
        let h = self.world.hero_mut(hero).ok_or(GameError::UnknownHero)?;
        h.focus -= cost;
        h.cast_today.push(spell.clone());
        let arcana = h.effective_attributes().arcana;
        let (owner, at) = (h.owner, h.position);
        let name = self.hero_name(hero);
        let spell_name = self.content.spell(spell).map_or_else(|| spell.to_string(), |s| s.name.clone());
        let cast = match effect {
            MapEffect::FarSight { radius } => {
                let before = self.explored(owner);
                self.world.reveal(owner, at, radius);
                let tiles = self.explored(owner).saturating_sub(before);
                self.log(format!("{name} casts {spell_name}: the land lies open far around."));
                MapCast::Revealed { tiles }
            }
            MapEffect::Stride { base, per_arcana } => {
                let points = (base + per_arcana * arcana).max(0);
                if let Some(h) = self.world.hero_mut(hero) {
                    h.movement += points;
                }
                self.log(format!("{name} casts {spell_name}: the army can march further today."));
                MapCast::Movement { points }
            }
            MapEffect::TreasureSense { radius } => {
                let mut found: Vec<Tile> = self
                    .world
                    .objects
                    .iter()
                    .filter(|(_, o)| matches!(o, MapObject::Pile { .. } | MapObject::Chest { .. } | MapObject::Relic { .. }))
                    .map(|(t, _)| *t)
                    // The spell does not reach through rock to the other layer.
                    .filter(|&t| self.world.map.layer_of(t) == self.world.map.layer_of(at) && within(at, t, radius))
                    .collect();
                found.sort_by_key(|t| (t.y, t.x));
                for &t in &found {
                    self.world.reveal(owner, t, TREASURE_GLIMPSE);
                }
                let n = found.len() as u32;
                let what = match n {
                    0 => "no treasure lies nearby".to_string(),
                    1 => "one treasure glints nearby".to_string(),
                    n => format!("{n} treasures glint nearby"),
                };
                self.log(format!("{name} casts {spell_name}: {what}."));
                MapCast::Treasures { found: n }
            }
            MapEffect::Homeward { .. } => {
                let town = destination.ok_or(GameError::Spell(SpellError::NoTown))?;
                let gate = self.town(town).map(|t| t.position).ok_or(GameError::UnknownTown)?;
                if let Some(h) = self.world.hero_mut(hero) {
                    h.position = gate;
                    h.movement = 0;
                }
                // A hero spirited off a boat leaves it where it floated.
                self.world.leave_boat(at);
                if let Some(h) = self.world.hero(hero) {
                    let sight = realm_adventure::hero_sight(h);
                    self.world.reveal(owner, gate, sight);
                }
                self.orders.sleeping.remove(&hero);
                let town_name = self.town(town).map_or_else(String::new, |t| t.name.clone());
                self.log(format!("{name} casts {spell_name} and arrives in {town_name}."));
                // Arriving is entering: the guild there teaches at once.
                self.teach_at(town);
                MapCast::Teleported { town }
            }
        };
        Ok(cast)
    }

    /// How many tiles `player` has explored.
    fn explored(&self, player: realm_core::PlayerId) -> u32 {
        let (w, h) = (self.world.map.width as i32, self.world.map.height as i32);
        (0..h)
            .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
            .filter(|&t| self.world.visible(player, t))
            .count() as u32
    }
}
