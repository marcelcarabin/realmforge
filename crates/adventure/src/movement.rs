//! Walking heroes and resolving what they run into.

use crate::fog::hero_sight;
use crate::object::{guard_covering, AttributeKind, MapObject};
use crate::path::Path;
use crate::world::World;
use realm_core::{Date, HeroId, PlayerId, ResourceKind, Resources, Tile, TownId};
use serde::{Deserialize, Serialize};

/// Who a hero has run into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Foe {
    /// The neutral guard on the event's tile.
    Guard,
    /// An enemy hero on the event's tile.
    Hero(HeroId),
}

/// Something the UI or the other rules need to hear about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AdventureEvent {
    Moved {
        hero: HeroId,
        from: Tile,
        to: Tile,
    },
    /// The next step costs more movement than the hero has left.
    OutOfMovement {
        hero: HeroId,
    },
    /// The next step is not legal (not adjacent, impassable, or a friendly hero is there).
    Blocked {
        hero: HeroId,
        tile: Tile,
    },
    PileCollected {
        player: PlayerId,
        kind: ResourceKind,
        amount: i64,
    },
    ChestOpened {
        player: PlayerId,
        gold: i64,
    },
    MineClaimed {
        player: PlayerId,
        tile: Tile,
        kind: ResourceKind,
    },
    ShrineVisited {
        hero: HeroId,
        tile: Tile,
        attribute: AttributeKind,
        amount: i32,
    },
    ShrineAlreadyVisited {
        hero: HeroId,
        tile: Tile,
    },
    /// The caller resolves the battle, then removes the loser.
    BattleRequested {
        attacker: HeroId,
        tile: Tile,
        foe: Foe,
    },
    /// The caller decides what entering means, including capture.
    EnterTown {
        hero: HeroId,
        town: TownId,
    },
    Teleported {
        hero: HeroId,
        from: Tile,
        to: Tile,
    },
    PlayerDefeated {
        player: PlayerId,
    },
    DayStarted {
        date: Date,
    },
    WeekStarted {
        week: u32,
    },
    Income {
        player: PlayerId,
        resources: Resources,
    },
    TurnStarted {
        player: PlayerId,
    },
}

impl World {
    /// Walks the current player's hero along `path` one step at a time, stopping at the
    /// first interaction, illegal step or lack of movement. Returns nothing, and does
    /// nothing, for a hero that is unknown or not the current player's.
    ///
    /// Attacking costs the step into the foe's tile but leaves the hero where it was.
    /// Entering a guard zone starts a battle with that guard. If the zone tile holds an
    /// object, the hero stays outside it so it can be visited after the battle.
    pub fn move_hero(&mut self, hero: HeroId, path: &Path) -> Vec<AdventureEvent> {
        let mut events = Vec::new();
        let target = path.tiles.last().copied();
        for &next in &path.tiles {
            if !self.step(hero, next, target, &mut events) {
                break;
            }
        }
        events
    }

    /// Takes one step. Returns whether the walk may continue.
    fn step(
        &mut self,
        id: HeroId,
        next: Tile,
        target: Option<Tile>,
        events: &mut Vec<AdventureEvent>,
    ) -> bool {
        let current = self.current_player;
        let Some(hero) = self.hero(id).filter(|h| h.owner == current) else {
            return false;
        };
        let (from, owner, movement) = (hero.position, hero.owner, hero.movement);
        let blocked = AdventureEvent::Blocked {
            hero: id,
            tile: next,
        };
        let Some(cost) = self.map.step_cost(from, next) else {
            events.push(blocked);
            return false;
        };
        let other = self.hero_at(next).map(|h| (h.id, h.owner));
        if other.is_some_and(|(_, theirs)| theirs == owner) {
            events.push(blocked);
            return false;
        }
        if cost > movement {
            events.push(AdventureEvent::OutOfMovement { hero: id });
            return false;
        }
        let battle = |tile, foe| AdventureEvent::BattleRequested {
            attacker: id,
            tile,
            foe,
        };

        if matches!(self.objects.get(&next), Some(MapObject::Guard { .. })) {
            self.spend(id, cost);
            events.push(battle(next, Foe::Guard));
            return false;
        }
        if let Some((enemy, _)) = other {
            self.spend(id, cost);
            events.push(battle(next, Foe::Hero(enemy)));
            return false;
        }
        let guard = guard_covering(&self.map, &self.objects, next, target);
        if let Some(guard) = guard {
            self.spend(id, cost);
            if !self.objects.contains_key(&next) {
                self.place(id, from, next, events);
            }
            events.push(battle(guard, Foe::Guard));
            return false;
        }

        self.spend(id, cost);
        self.place(id, from, next, events);
        !self.interact(id, owner, next, events)
    }

    fn spend(&mut self, id: HeroId, cost: i32) {
        if let Some(hero) = self.hero_mut(id) {
            hero.movement -= cost;
        }
    }

    fn place(&mut self, id: HeroId, from: Tile, to: Tile, events: &mut Vec<AdventureEvent>) {
        let Some(hero) = self.hero_mut(id) else {
            return;
        };
        hero.position = to;
        let (owner, sight) = (hero.owner, hero_sight(hero));
        self.reveal(owner, to, sight);
        events.push(AdventureEvent::Moved { hero: id, from, to });
    }

    /// Resolves the object the hero just stepped onto. Returns true if there was one.
    fn interact(
        &mut self,
        id: HeroId,
        player: PlayerId,
        at: Tile,
        events: &mut Vec<AdventureEvent>,
    ) -> bool {
        let Some(object) = self.objects.get(&at).cloned() else {
            return false;
        };
        match object {
            MapObject::Town(town) => events.push(AdventureEvent::EnterTown { hero: id, town }),
            MapObject::Pile { kind, amount } => {
                self.objects.remove(&at);
                if let Some(p) = self.player_mut(player) {
                    *p.resources.get_mut(kind) += amount;
                }
                events.push(AdventureEvent::PileCollected {
                    player,
                    kind,
                    amount,
                });
            }
            MapObject::Chest { gold } => {
                self.objects.remove(&at);
                if let Some(p) = self.player_mut(player) {
                    p.resources.gold += gold;
                }
                events.push(AdventureEvent::ChestOpened { player, gold });
            }
            MapObject::Mine { kind, owner } => {
                if owner != Some(player) {
                    self.objects.insert(
                        at,
                        MapObject::Mine {
                            kind,
                            owner: Some(player),
                        },
                    );
                    events.push(AdventureEvent::MineClaimed {
                        player,
                        tile: at,
                        kind,
                    });
                }
            }
            MapObject::Shrine { attribute, amount } => {
                events.push(self.visit_shrine(id, at, attribute, amount))
            }
            MapObject::Portal { to } => self.teleport(id, at, to, events),
            // Guards are fought before they can be stepped on.
            MapObject::Guard { .. } => {}
        }
        true
    }

    fn visit_shrine(
        &mut self,
        id: HeroId,
        tile: Tile,
        attribute: AttributeKind,
        amount: i32,
    ) -> AdventureEvent {
        if !self.shrine_visits.insert((tile, id)) {
            return AdventureEvent::ShrineAlreadyVisited { hero: id, tile };
        }
        if let Some(hero) = self.hero_mut(id) {
            let a = &mut hero.attributes;
            *match attribute {
                AttributeKind::Might => &mut a.might,
                AttributeKind::Ward => &mut a.ward,
                AttributeKind::Arcana => &mut a.arcana,
                AttributeKind::Lore => &mut a.lore,
            } += amount;
        }
        AdventureEvent::ShrineVisited {
            hero: id,
            tile,
            attribute,
            amount,
        }
    }

    /// Moves a hero through a portal. A hero waiting at the exit blocks it (friend) or is
    /// attacked (enemy); a guard watching the exit attacks on arrival.
    fn teleport(&mut self, id: HeroId, from: Tile, to: Tile, events: &mut Vec<AdventureEvent>) {
        if !self.map.passable(to) {
            events.push(AdventureEvent::Blocked { hero: id, tile: to });
            return;
        }
        let Some(owner) = self.hero(id).map(|h| h.owner) else {
            return;
        };
        if let Some((other, theirs)) = self.hero_at(to).map(|h| (h.id, h.owner)) {
            events.push(if theirs == owner {
                AdventureEvent::Blocked { hero: id, tile: to }
            } else {
                AdventureEvent::BattleRequested {
                    attacker: id,
                    tile: to,
                    foe: Foe::Hero(other),
                }
            });
            return;
        }
        let mut sight = crate::fog::HERO_SIGHT;
        if let Some(hero) = self.hero_mut(id) {
            hero.position = to;
            sight = hero_sight(hero);
        }
        self.reveal(owner, to, sight);
        events.push(AdventureEvent::Teleported { hero: id, from, to });
        if let Some(guard) = guard_covering(&self.map, &self.objects, to, None) {
            events.push(AdventureEvent::BattleRequested {
                attacker: id,
                tile: guard,
                foe: Foe::Guard,
            });
        }
    }
}
