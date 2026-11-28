//! Turn order, the calendar, daily income and defeat.

use crate::movement::AdventureEvent;
use crate::object::{daily_income, MapObject};
use crate::world::World;
use realm_core::{Hero, PlayerId, Resources, TownId};

/// Movement points every hero gets each day.
pub const BASE_MOVEMENT: i32 = 1500;
const MOVEMENT_PER_LEVEL: i32 = 20;
const MAX_LEVEL_BONUS_STEPS: u32 = 10;

/// A hero's full day of movement: the base plus 20 per level above 1, at most +200.
pub fn daily_movement(hero: &Hero) -> i32 {
    let steps = hero.level.saturating_sub(1).min(MAX_LEVEL_BONUS_STEPS);
    let walk = BASE_MOVEMENT + steps as i32 * MOVEMENT_PER_LEVEL + hero.bonus().movement;
    walk + walk * hero.movement_percent() / 100
}

impl World {
    /// Marks players with neither heroes nor towns as defeated and frees their mines
    /// and caves.
    /// `owner_of` says who holds each town on the map.
    pub fn update_defeats(
        &mut self,
        owner_of: impl Fn(TownId) -> Option<PlayerId>,
    ) -> Vec<AdventureEvent> {
        let town_owners: Vec<PlayerId> = self
            .objects
            .values()
            .filter_map(|o| match o {
                MapObject::Town(id) => owner_of(*id),
                _ => None,
            })
            .collect();
        let mut events = Vec::new();
        for player in &mut self.players {
            let alive = town_owners.contains(&player.id)
                || self.heroes.iter().any(|h| h.owner == player.id);
            if player.defeated || alive {
                continue;
            }
            player.defeated = true;
            events.push(AdventureEvent::PlayerDefeated { player: player.id });
            for object in self.objects.values_mut() {
                if let MapObject::Mine { owner, .. } | MapObject::Cave { owner, .. } = object {
                    if *owner == Some(player.id) {
                        *owner = None;
                    }
                }
            }
        }
        events
    }

    /// Passes play to the next undefeated player. Wrapping round the table starts a new day
    /// and pays mine income. The incoming player's heroes get fresh movement, and may cast
    /// each of their map spells once again.
    pub fn end_turn(
        &mut self,
        owner_of: impl Fn(TownId) -> Option<PlayerId>,
    ) -> Vec<AdventureEvent> {
        let mut events = self.update_defeats(&owner_of);
        let count = self.players.len();
        let here = self.player_index(self.current_player).unwrap_or(0);
        let Some(next) = (1..=count)
            .map(|offset| (here + offset) % count)
            .find(|&i| self.players.get(i).is_some_and(|p| !p.defeated))
        else {
            return events;
        };
        if next <= here {
            self.start_day(&mut events);
        }
        let Some(player) = self.players.get(next).map(|p| p.id) else {
            return events;
        };
        self.current_player = player;
        for hero in self.heroes.iter_mut().filter(|h| h.owner == player) {
            hero.movement = daily_movement(hero);
            hero.cast_today.clear();
        }
        self.reveal_towns(owner_of);
        events.push(AdventureEvent::TurnStarted { player });
        events
    }

    fn start_day(&mut self, events: &mut Vec<AdventureEvent>) {
        self.date.day += 1;
        events.push(AdventureEvent::DayStarted { date: self.date });
        if self.date.is_new_week() {
            events.push(AdventureEvent::WeekStarted {
                week: self.date.week(),
            });
        }
        for player in self.players.iter_mut().filter(|p| !p.defeated) {
            let mut income = Resources::default();
            for object in self.objects.values() {
                if let MapObject::Mine { kind, owner } = object {
                    if *owner == Some(player.id) {
                        *income.get_mut(*kind) += daily_income(*kind);
                    }
                }
            }
            if income != Resources::default() {
                player.resources += income;
                events.push(AdventureEvent::Income {
                    player: player.id,
                    resources: income,
                });
            }
        }
    }
}
