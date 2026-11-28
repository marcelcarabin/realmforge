//! Walking heroes and resolving what they run into.

use crate::fog::hero_sight;
use crate::landmarks::Lesson;
use crate::map::TravelStep;
use crate::object::{guard_covering, AttributeKind, MapObject};
use crate::path::Path;
use crate::world::World;
use realm_core::{
    ArtifactId, Date, HeroId, PlayerId, ResourceKind, Resources, Tile, TownId, UnitId,
};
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
    /// The hero boarded the boat on `tile`. Boarding takes the rest of the day.
    Embarked {
        hero: HeroId,
        tile: Tile,
    },
    /// The hero went ashore, leaving the boat on `boat`. Landing takes the rest of the day.
    Disembarked {
        hero: HeroId,
        boat: Tile,
    },
    Teleported {
        hero: HeroId,
        from: Tile,
        to: Tile,
    },
    PlayerDefeated {
        player: PlayerId,
    },
    /// The hero stands in a lair; `claimed` when it was just flagged. The caller offers
    /// its creatures.
    LairVisited {
        hero: HeroId,
        tile: Tile,
        unit: UnitId,
        claimed: bool,
    },
    /// The hero stands at a trading post; the caller opens the trade.
    TradingPostVisited {
        hero: HeroId,
        tile: Tile,
    },
    /// The observatory revealed the land around it for `player`.
    ObservatoryUsed {
        player: PlayerId,
        tile: Tile,
    },
    /// This player has looked through that observatory before.
    ObservatoryAlreadyUsed {
        hero: HeroId,
        tile: Tile,
    },
    /// The hero's focus was refilled: `restored` points.
    WellspringDrawn {
        hero: HeroId,
        tile: Tile,
        restored: i32,
    },
    /// The hero has drunk there this week already.
    WellspringDry {
        hero: HeroId,
        tile: Tile,
    },
    /// The relic was lifted off the map; the caller hands it to the hero.
    RelicFound {
        hero: HeroId,
        tile: Tile,
        artifact: ArtifactId,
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
    /// A watermill or windmill handed the hero's owner `yielded`.
    MillCollected {
        hero: HeroId,
        tile: Tile,
        yielded: Resources,
    },
    /// The hero's owner has had this week's share of the mill.
    MillIdle {
        hero: HeroId,
        tile: Tile,
    },
    HermitLesson {
        hero: HeroId,
        tile: Tile,
        lesson: Lesson,
    },
    HermitAlreadyTaught {
        hero: HeroId,
        tile: Tile,
    },
    /// The hero is lucky until its next battle.
    FontDrunk {
        hero: HeroId,
        tile: Tile,
    },
    /// The hero has drunk from this font this week.
    FontStill {
        hero: HeroId,
        tile: Tile,
    },
    SignRead {
        hero: HeroId,
        tile: Tile,
        line: u8,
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
            // A path through a Deepway names its far mouth too: the hero is there already.
            if self.hero(hero).is_some_and(|h| h.position == next) {
                continue;
            }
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
        let Some(travel) = self
            .map
            .travel_step(from, next)
            .filter(|_| self.berth_free(from, next))
        else {
            events.push(blocked);
            return false;
        };
        let other = self.hero_at(next).map(|h| (h.id, h.owner));
        if other.is_some_and(|(_, theirs)| theirs == owner) {
            events.push(blocked);
            return false;
        }
        if travel.needed() > movement {
            events.push(AdventureEvent::OutOfMovement { hero: id });
            return false;
        }
        let battle = |tile, foe| AdventureEvent::BattleRequested {
            attacker: id,
            tile,
            foe,
        };

        if self
            .objects
            .get(&next)
            .is_some_and(|o| o.neutral().is_some())
        {
            self.spend(id, travel);
            events.push(battle(next, Foe::Guard));
            return false;
        }
        if let Some((enemy, _)) = other {
            self.spend(id, travel);
            events.push(battle(next, Foe::Hero(enemy)));
            return false;
        }
        let guard = guard_covering(&self.map, &self.objects, next, target);
        if let Some(guard) = guard {
            self.spend(id, travel);
            if !self.objects.contains_key(&next) {
                self.place(id, from, next, events);
            }
            events.push(battle(guard, Foe::Guard));
            return false;
        }

        self.spend(id, travel);
        self.place(id, from, next, events);
        !self.interact(id, owner, next, events) && !travel.ends_day
    }

    /// Water is entered only by boarding the boat there (from land) or, aboard one, where
    /// no other boat lies.
    fn berth_free(&self, from: Tile, to: Tile) -> bool {
        if !self.map.is_water(to) {
            return true;
        }
        let boat = self.objects.get(&to) == Some(&MapObject::Boat);
        boat != self.map.is_water(from)
    }

    fn spend(&mut self, id: HeroId, travel: TravelStep) {
        if let Some(hero) = self.hero_mut(id) {
            hero.movement = travel.left_after(hero.movement);
        }
    }

    /// Takes the boarded boat off the map, or leaves it behind on landing.
    fn change_boats(&mut self, id: HeroId, from: Tile, to: Tile, events: &mut Vec<AdventureEvent>) {
        match (self.map.is_water(from), self.map.is_water(to)) {
            (false, true) => {
                self.objects.remove(&to);
                events.push(AdventureEvent::Embarked { hero: id, tile: to });
            }
            (true, false) => {
                self.leave_boat(from);
                events.push(AdventureEvent::Disembarked {
                    hero: id,
                    boat: from,
                });
            }
            _ => {}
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
        self.change_boats(id, from, to, events);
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
            MapObject::Portal { to } => {
                self.teleport(id, at, to, events);
            }
            // The walk goes on from the far mouth, unless something met on the way stops it.
            MapObject::Deepway { to } => return !self.teleport(id, at, to, events),
            MapObject::Lair {
                unit,
                available,
                owner,
            } => {
                let claimed = owner != Some(player);
                if claimed {
                    self.objects.insert(
                        at,
                        MapObject::Lair {
                            unit: unit.clone(),
                            available,
                            owner: Some(player),
                        },
                    );
                }
                events.push(AdventureEvent::LairVisited {
                    hero: id,
                    tile: at,
                    unit,
                    claimed,
                });
            }
            MapObject::TradingPost => {
                events.push(AdventureEvent::TradingPostVisited { hero: id, tile: at })
            }
            MapObject::Observatory { .. } => events.push(self.look_out(id, player, at)),
            MapObject::Wellspring { .. } => events.push(self.draw_water(id, at)),
            MapObject::Relic { artifact } => {
                self.objects.remove(&at);
                events.push(AdventureEvent::RelicFound {
                    hero: id,
                    tile: at,
                    artifact,
                });
            }
            MapObject::Watermill { .. } | MapObject::Windmill { .. } => {
                events.push(self.call_at_mill(id, player, at))
            }
            MapObject::Cave {
                unit,
                guards,
                available,
                owner,
            } => {
                let claimed = owner != Some(player);
                if claimed {
                    let owner = Some(player);
                    self.objects.insert(
                        at,
                        MapObject::Cave {
                            unit: unit.clone(),
                            guards,
                            available,
                            owner,
                        },
                    );
                }
                // A cleared cave hires out like a lair.
                events.push(AdventureEvent::LairVisited {
                    hero: id,
                    tile: at,
                    unit,
                    claimed,
                });
            }
            MapObject::Hermit { .. } => events.push(self.study_with_hermit(id, at)),
            MapObject::CharmFont { .. } => events.push(self.drink_from_font(id, at)),
            MapObject::Signpost { line } => events.push(AdventureEvent::SignRead {
                hero: id,
                tile: at,
                line,
            }),
            // Guards are fought before they can be stepped on, and a boat is boarded,
            // not visited.
            MapObject::Guard { .. } | MapObject::Boat => {}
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

    fn look_out(&mut self, id: HeroId, player: PlayerId, tile: Tile) -> AdventureEvent {
        if let Some(MapObject::Observatory { seen_by }) = self.objects.get_mut(&tile) {
            if seen_by.contains(&player) {
                return AdventureEvent::ObservatoryAlreadyUsed { hero: id, tile };
            }
            seen_by.push(player);
        }
        self.reveal(player, tile, crate::object::OBSERVATORY_SIGHT);
        AdventureEvent::ObservatoryUsed { player, tile }
    }

    fn draw_water(&mut self, id: HeroId, tile: Tile) -> AdventureEvent {
        if let Some(MapObject::Wellspring { drawn }) = self.objects.get_mut(&tile) {
            if drawn.contains(&id) {
                return AdventureEvent::WellspringDry { hero: id, tile };
            }
            drawn.push(id);
        }
        let restored = self.hero_mut(id).map_or(0, |h| {
            let before = h.focus;
            h.focus = h.focus.max(h.max_focus());
            h.focus - before
        });
        AdventureEvent::WellspringDrawn {
            hero: id,
            tile,
            restored,
        }
    }

    /// Moves a hero through a portal. A hero waiting at the exit blocks it (friend) or is
    /// attacked (enemy); a guard watching the exit attacks on arrival. Returns true if the
    /// hero came through and nothing waited there.
    fn teleport(
        &mut self,
        id: HeroId,
        from: Tile,
        to: Tile,
        events: &mut Vec<AdventureEvent>,
    ) -> bool {
        if !self.map.passable(to) {
            events.push(AdventureEvent::Blocked { hero: id, tile: to });
            return false;
        }
        let Some(owner) = self.hero(id).map(|h| h.owner) else {
            return false;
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
            return false;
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
            return false;
        }
        true
    }
}
