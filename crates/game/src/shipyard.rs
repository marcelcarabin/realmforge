//! Shipyards: towns near water that build boats.

use crate::session::{GameError, GameSession};
use realm_adventure::MapObject;
use realm_content::BuildingEffect;
use realm_core::{BuildingId, Resources, Tile, TownId};

/// What a shipyard charges for a boat.
pub const BOAT_COST: Resources = Resources {
    gold: 800,
    timber: 6,
    stone: 0,
    aether: 0,
    glimmer: 0,
    brimsalt: 0,
};

/// A town may build a shipyard, and launches its boats, this far from its own tile.
pub const SHIPYARD_REACH: i32 = 2;

impl GameSession {
    /// The water tiles within [`SHIPYARD_REACH`] of the town, nearest first.
    fn waters(&self, town: TownId) -> Vec<Tile> {
        let Some(at) = self.town(town).map(|t| t.position) else {
            return Vec::new();
        };
        let reach = -SHIPYARD_REACH..=SHIPYARD_REACH;
        let mut waters: Vec<(i32, Tile)> = reach
            .clone()
            .flat_map(|dy| reach.clone().map(move |dx| (dx, dy)))
            .map(|(dx, dy)| (dx.abs().max(dy.abs()), Tile::new(at.x + dx, at.y + dy)))
            .filter(|&(_, t)| self.world.map.is_water(t))
            .collect();
        waters.sort();
        waters.into_iter().map(|(_, t)| t).collect()
    }

    /// Whether the town is close enough to water for a shipyard.
    pub fn near_water(&self, town: TownId) -> bool {
        !self.waters(town).is_empty()
    }

    /// Whether the town has built a shipyard.
    pub fn has_shipyard(&self, town: TownId) -> bool {
        self.town(town).is_some_and(|t| {
            t.built.iter().any(|b| self.is_shipyard(b))
        })
    }

    fn is_shipyard(&self, building: &BuildingId) -> bool {
        self.content
            .building(building)
            .is_some_and(|b| b.effect == BuildingEffect::Shipyard)
    }

    /// Refuses a shipyard to a town away from the water.
    pub(crate) fn site_check(&self, town: TownId, building: &BuildingId) -> Result<(), GameError> {
        if self.is_shipyard(building) && !self.near_water(town) {
            return Err(GameError::Shipyard("the town is not near water"));
        }
        Ok(())
    }

    /// Where the town's next boat would be launched: the nearest empty water within reach
    /// that a hero on land can board from.
    pub fn harbour_tile(&self, town: TownId) -> Option<Tile> {
        self.waters(town).into_iter().find(|&t| {
            !self.world.objects.contains_key(&t)
                && self.world.hero_at(t).is_none()
                && t.neighbors().iter().any(|&n| self.world.map.passable(n))
        })
    }

    /// Why the town cannot launch a boat now, if it cannot.
    pub fn boat_refusal(&self, town: TownId) -> Option<GameError> {
        self.boat_check(town).err()
    }

    fn boat_check(&self, town: TownId) -> Result<Tile, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let owner = self.town(town).ok_or(GameError::UnknownTown)?.owner;
        if owner != Some(self.world.current_player) {
            return Err(GameError::NotYourTurn);
        }
        if !self.has_shipyard(town) {
            return Err(GameError::Shipyard("the town has no shipyard"));
        }
        let at = self
            .harbour_tile(town)
            .ok_or(GameError::Shipyard("no free water to launch it on"))?;
        if !self.current_player().resources.covers(&BOAT_COST) {
            return Err(GameError::Shipyard("a boat costs more than you have"));
        }
        Ok(at)
    }

    /// Builds a boat at the town's shipyard for [`BOAT_COST`] and returns where it floats.
    pub fn build_boat(&mut self, town: TownId) -> Result<Tile, GameError> {
        let at = self.boat_check(town)?;
        let owner = self.world.current_player;
        self.orders.undo = None;
        if let Some(p) = self.world.player_mut(owner) {
            p.resources -= BOAT_COST;
        }
        self.world.objects.insert(at, MapObject::Boat);
        self.world.reveal(owner, at, 1);
        let name = self.town(town).map_or_else(String::new, |t| t.name.clone());
        self.log(format!("A new boat is launched at {name}."));
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{MapSize, NewGame, PlayerSetup};
    use crate::{GameSession, Goal};
    use realm_adventure::{MapObject, Terrain};
    use realm_content::Content;
    use realm_core::{Controller, Tile};

    #[test]
    fn a_founded_capital_is_never_across_the_water() {
        let content = Content::load_embedded().expect("content");
        let players = content
            .factions
            .iter()
            .take(2)
            .map(|f| PlayerSetup {
                name: f.name.clone(),
                faction: f.id.clone(),
                controller: Controller::Human,
            })
            .collect();
        let setup = NewGame { water: Default::default(), underground: None,
            players,
            size: MapSize::Small,
            seed: 7,
            difficulty: Default::default(),
            goal: Default::default(),
        };
        let mut s = GameSession::new_game(content, &setup).expect("starts");
        let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
        // Open grass, the middle cut off by a moat with a boat on it.
        for y in 0..h {
            for x in 0..w {
                let ring = (x - w / 2).abs().max((y - h / 2).abs());
                let ground = if ring == 4 || ring == 5 {
                    Terrain::Water
                } else {
                    Terrain::Grass
                };
                s.world.map.set_terrain(Tile::new(x, y), ground);
            }
        }
        s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
        s.world.objects.insert(Tile::new(w / 2 - 5, h / 2), MapObject::Boat);
        // Both seats own a town, so a new capital has to be raised.
        s.setup_goal(Goal::HoldCapital);
        let at = s.capital().and_then(|id| s.town(id)).expect("capital").position;
        assert!(
            (at.x - w / 2).abs().max((at.y - h / 2).abs()) > 5,
            "the capital at {at:?} needs a boat"
        );
    }
}
