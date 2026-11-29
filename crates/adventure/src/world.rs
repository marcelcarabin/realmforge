//! The running game's adventure state.

use crate::fog::{hero_sight, Visibility, TOWN_SIGHT};
use crate::map::Map;
use crate::object::{self, MapObject};
use realm_core::{Date, Hero, HeroId, Player, PlayerId, Tile, TownId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Everything a save game needs about the adventure map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub map: Map,
    #[serde(with = "object::as_list")]
    pub objects: HashMap<Tile, MapObject>,
    pub heroes: Vec<Hero>,
    /// In turn order.
    pub players: Vec<Player>,
    pub date: Date,
    pub current_player: PlayerId,
    /// Parallel to `players`.
    pub visibility: Vec<Visibility>,
    pub(crate) shrine_visits: BTreeSet<(Tile, HeroId)>,
    /// Heroes lucky until their next battle, having drunk from a charm font.
    #[serde(default)]
    pub(crate) fortunate: BTreeSet<HeroId>,
}

impl World {
    /// A new game on day 1 with no heroes yet; the first player moves first. Call
    /// [`World::reveal_towns`] once town ownership is known.
    pub fn new(map: Map, objects: HashMap<Tile, MapObject>, players: Vec<Player>) -> Self {
        let visibility = players
            .iter()
            .map(|_| Visibility::new(map.width, map.height))
            .collect();
        let current_player = players.first().map_or(PlayerId(0), |p| p.id);
        Self {
            map,
            objects,
            heroes: Vec::new(),
            players,
            date: Date::default(),
            current_player,
            visibility,
            shrine_visits: BTreeSet::new(),
            fortunate: BTreeSet::new(),
        }
    }

    pub fn hero(&self, id: HeroId) -> Option<&Hero> {
        self.heroes.iter().find(|h| h.id == id)
    }

    pub fn hero_mut(&mut self, id: HeroId) -> Option<&mut Hero> {
        self.heroes.iter_mut().find(|h| h.id == id)
    }

    pub fn hero_at(&self, at: Tile) -> Option<&Hero> {
        self.heroes.iter().find(|h| h.position == at)
    }

    pub(crate) fn player_index(&self, id: PlayerId) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }

    /// Whether the hero is aboard a boat. Only a boat can take a hero onto water, so this
    /// is simply whether they stand on it.
    pub fn afloat(&self, id: HeroId) -> bool {
        self.hero(id).is_some_and(|h| self.map.is_water(h.position))
    }

    /// Leaves an empty boat on `at`, as when a hero is spirited off a ship. Returns false,
    /// changing nothing, unless `at` is empty water.
    pub fn leave_boat(&mut self, at: Tile) -> bool {
        let empty = self.map.is_water(at) && !self.objects.contains_key(&at);
        if empty {
            self.objects.insert(at, MapObject::Boat);
        }
        empty
    }

    /// Places a hero (for example one just recruited) and reveals around it. Movement is
    /// left as given. Returns false, changing nothing, if the id is taken, the owner is
    /// unknown, or the tile is impassable, guarded or already holds a hero.
    pub fn add_hero(&mut self, hero: Hero) -> bool {
        let at = hero.position;
        if self.hero(hero.id).is_some()
            || self.player_index(hero.owner).is_none()
            || !self.map.passable(at)
            || self.hero_at(at).is_some()
            || matches!(self.objects.get(&at), Some(MapObject::Guard { .. }))
        {
            return false;
        }
        self.reveal(hero.owner, at, hero_sight(&hero));
        self.heroes.push(hero);
        true
    }

    /// Takes a hero off the map, e.g. after losing a battle.
    pub fn remove_hero(&mut self, id: HeroId) -> Option<Hero> {
        let index = self.heroes.iter().position(|h| h.id == id)?;
        let hero = self.heroes.remove(index);
        // A hero lost at sea leaves the boat afloat where it was.
        self.leave_boat(hero.position);
        Some(hero)
    }

    /// Clears a beaten guard. Returns false if there is no guard on `at`.
    pub fn remove_guard(&mut self, at: Tile) -> bool {
        let guarded = matches!(self.objects.get(&at), Some(MapObject::Guard { .. }));
        if guarded {
            self.objects.remove(&at);
        }
        guarded
    }

    /// Whether `player` has explored `at`.
    pub fn visible(&self, player: PlayerId, at: Tile) -> bool {
        self.player_index(player)
            .and_then(|i| self.visibility.get(i))
            .is_some_and(|v| v.is_visible(at))
    }

    pub fn reveal(&mut self, player: PlayerId, at: Tile, radius: i32) {
        let rows = self.map.layer_rows(self.map.layer_of(at));
        if let Some(fog) = self
            .player_index(player)
            .and_then(|i| self.visibility.get_mut(i))
        {
            fog.reveal_rows(at, radius, rows);
        }
    }

    /// Reveals the surroundings of every owned town. Call after setup and after a town
    /// changes hands; [`World::end_turn`] calls it too.
    pub fn reveal_towns(&mut self, owner_of: impl Fn(TownId) -> Option<PlayerId>) {
        let owned: Vec<(PlayerId, Tile)> = self
            .objects
            .iter()
            .filter_map(|(&at, o)| match o {
                MapObject::Town(id) => owner_of(*id).map(|owner| (owner, at)),
                _ => None,
            })
            .collect();
        for (owner, at) in owned {
            self.reveal(owner, at, TOWN_SIGHT);
        }
    }
}
