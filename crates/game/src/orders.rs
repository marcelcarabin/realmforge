//! Standing orders that help a player manage their heroes: putting a hero to sleep, finding
//! the next hero with somewhere to go, and taking back a plain walk.
//!
//! Undo is offered only for a walk that changed nothing but where the hero stands and how
//! much movement they have: no battle, no pick-up, no visit, no teleport, and no newly
//! explored ground (seeing new land is information that cannot be taken back). The offer
//! lapses as soon as anything else in the game changes.

use crate::session::GameSession;
use realm_adventure::{AdventureEvent, MapObject, Visibility, World};
use realm_core::{Controller, Hero, HeroId, Tile};
use realm_town::Town;
use std::collections::BTreeSet;

/// The session's hero orders. Sleeping heroes are saved; the undo offer is not.
#[derive(Clone, Debug, Default)]
pub struct Orders {
    pub(crate) sleeping: BTreeSet<HeroId>,
    pub(crate) undo: Option<Box<UndoMove>>,
}

/// What a walk changed, and the game right after it.
#[derive(Clone, Debug)]
pub(crate) struct UndoMove {
    hero: HeroId,
    position: Tile,
    movement: i32,
    asleep: bool,
    /// The game just after the walk: undo is offered only while it is unchanged.
    world: World,
    towns: Vec<Town>,
    log_len: usize,
}

/// The game just before a walk, taken by [`GameSession::move_hero`].
pub(crate) struct BeforeMove {
    hero: HeroId,
    position: Tile,
    movement: i32,
    asleep: bool,
    visibility: Vec<Visibility>,
    log_len: usize,
}

/// Whether the hero can still afford a step onto some neighbouring tile.
pub fn can_still_move(world: &World, hero: &Hero) -> bool {
    let afloat = world.map.is_water(hero.position);
    hero.position
        .neighbors()
        .into_iter()
        .filter(|&t| world.map.contains(t))
        // Water takes a hero ashore only onto an empty boat.
        .filter(|&t| afloat || !world.map.is_water(t) || world.objects.get(&t) == Some(&MapObject::Boat))
        .filter_map(|t| world.map.travel_step(hero.position, t))
        .any(|step| step.needed() <= hero.movement)
}

impl GameSession {
    pub fn is_asleep(&self, hero: HeroId) -> bool {
        self.orders.sleeping.contains(&hero)
    }

    /// Puts one of the current player's heroes to sleep, or wakes them. Sleeping heroes are
    /// passed over by [`GameSession::next_hero`] and do not hold up the end of the turn.
    pub fn set_asleep(&mut self, hero: HeroId, asleep: bool) -> Result<(), crate::GameError> {
        let h = self.world.hero(hero).ok_or(crate::GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(crate::GameError::NotYourTurn);
        }
        if asleep {
            self.orders.sleeping.insert(hero);
        } else {
            self.orders.sleeping.remove(&hero);
        }
        self.orders.undo = None;
        Ok(())
    }

    /// A current player's hero who is awake and can still take a step.
    pub fn is_ready(&self, hero: &Hero) -> bool {
        hero.owner == self.world.current_player && !self.is_asleep(hero.id) && can_still_move(&self.world, hero)
    }

    /// The current player's heroes who are awake and can still take a step, in list order.
    pub fn ready_heroes(&self) -> Vec<HeroId> {
        self.world.heroes.iter().filter(|h| self.is_ready(h)).map(|h| h.id).collect()
    }

    /// The next ready hero after `from` in the current player's list (or before it, going
    /// `back`), wrapping around. `from` itself comes back only when no other hero is ready.
    pub fn next_hero(&self, from: Option<HeroId>, back: bool) -> Option<HeroId> {
        let me = self.world.current_player;
        let own: Vec<&Hero> = self.world.heroes.iter().filter(|h| h.owner == me).collect();
        let n = own.len();
        if n == 0 {
            return None;
        }
        let start = from.and_then(|id| own.iter().position(|h| h.id == id));
        (1..=n)
            .map(|k| match (start, back) {
                (Some(s), false) => (s + k) % n,
                (Some(s), true) => (s + n - k % n) % n,
                (None, false) => k - 1,
                (None, true) => n - k,
            })
            .map(|i| own[i])
            .find(|h| self.is_ready(h))
            .map(|h| h.id)
    }

    /// The hero whose last walk can still be taken back, if any.
    pub fn can_undo(&self) -> Option<HeroId> {
        let u = self.orders.undo.as_deref()?;
        let unchanged = self.battle.is_none() && self.log.len() == u.log_len && self.world == u.world && self.towns == u.towns;
        unchanged.then_some(u.hero)
    }

    /// Takes back the last walk, if nothing else has happened since: the hero stands where
    /// they stood, with the movement they had. Returns the hero.
    pub fn undo_move(&mut self) -> Option<HeroId> {
        let hero = self.can_undo()?;
        let u = self.orders.undo.take()?;
        let h = self.world.hero_mut(hero)?;
        h.position = u.position;
        h.movement = u.movement;
        if u.asleep {
            self.orders.sleeping.insert(hero);
        }
        Some(hero)
    }

    pub(crate) fn before_move(&self, hero: HeroId) -> Option<BeforeMove> {
        let h = self.world.hero(hero)?;
        Some(BeforeMove {
            hero,
            position: h.position,
            movement: h.movement,
            asleep: self.is_asleep(hero),
            visibility: self.world.visibility.clone(),
            log_len: self.log.len(),
        })
    }

    /// After a move: wakes the hero, and offers undo if it was nothing but a walk.
    pub(crate) fn after_move(&mut self, before: Option<BeforeMove>, events: &[AdventureEvent]) {
        self.orders.undo = None;
        let Some(b) = before else { return };
        self.orders.sleeping.remove(&b.hero);
        let walked = events.iter().any(|e| matches!(e, AdventureEvent::Moved { .. }))
            && events.iter().all(|e| matches!(e, AdventureEvent::Moved { .. } | AdventureEvent::OutOfMovement { .. }));
        let human = self.world.player(self.world.current_player).is_some_and(|p| p.controller == Controller::Human);
        let quiet = self.battle.is_none() && self.log.len() == b.log_len && self.world.visibility == b.visibility;
        if walked && human && quiet {
            self.orders.undo = Some(Box::new(UndoMove {
                hero: b.hero,
                position: b.position,
                movement: b.movement,
                asleep: b.asleep,
                world: self.world.clone(),
                towns: self.towns.clone(),
                log_len: self.log.len(),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{MapSize, NewGame, PlayerSetup};
    use crate::GameSession;
    use realm_adventure::{MapObject, Terrain, Visibility};
    use realm_content::Content;
    use realm_core::{Controller, HeroId, PlayerId, ResourceKind, Tile};

    fn game() -> GameSession {
        let content = Content::load_embedded().expect("content");
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame { water: Default::default(), underground: None,
            players: vec![
                PlayerSetup { name: "Red".into(), faction: f[0].clone(), controller: Controller::Human },
                PlayerSetup { name: "Blue".into(), faction: f[1].clone(), controller: Controller::Computer },
            ],
            size: MapSize::Small,
            seed: 7,
            difficulty: Default::default(),
            goal: Default::default(),
        };
        let mut s = GameSession::new_game(content, &setup).expect("game starts");
        // A quiet field: open grass, nothing on it but the towns, all of it explored.
        let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
        for y in 0..h {
            for x in 0..w {
                s.world.map.set_terrain(Tile::new(x, y), Terrain::Grass);
            }
        }
        s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_)));
        s.world.reveal(PlayerId(0), Tile::new(w / 2, h / 2), w.max(h) * 2);
        s
    }

    fn red_hero(s: &GameSession) -> HeroId {
        s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).map(|h| h.id).expect("red hero")
    }

    /// A free neighbouring tile with no town on it.
    fn free_step(s: &GameSession, hero: HeroId) -> Tile {
        let at = s.world.hero(hero).unwrap().position;
        at.neighbors()
            .into_iter()
            .find(|&t| s.world.map.contains(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
            .expect("room to step")
    }

    #[test]
    fn a_plain_walk_can_be_undone_once() {
        let mut s = game();
        let hero = red_hero(&s);
        let (from, movement) = s.world.hero(hero).map(|h| (h.position, h.movement)).unwrap();
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("walks");
        assert_eq!(s.world.hero(hero).unwrap().position, to);
        assert_eq!(s.can_undo(), Some(hero));
        assert_eq!(s.undo_move(), Some(hero));
        let h = s.world.hero(hero).unwrap();
        assert_eq!((h.position, h.movement), (from, movement));
        assert_eq!(s.can_undo(), None);
        assert_eq!(s.undo_move(), None);
    }

    #[test]
    fn exploring_new_ground_cannot_be_undone() {
        let mut s = game();
        let hero = red_hero(&s);
        let (w, h) = (s.world.map.width, s.world.map.height);
        s.world.visibility[0] = Visibility::new(w, h);
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("walks");
        assert_eq!(s.can_undo(), None);
    }

    #[test]
    fn picking_something_up_cannot_be_undone() {
        let mut s = game();
        let hero = red_hero(&s);
        let to = free_step(&s, hero);
        s.world.objects.insert(to, MapObject::Pile { kind: ResourceKind::Timber, amount: 5 });
        s.move_hero(hero, to).expect("walks");
        assert_eq!(s.can_undo(), None);
    }

    #[test]
    fn any_other_change_or_the_end_of_the_turn_drops_the_undo() {
        let mut s = game();
        let hero = red_hero(&s);
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("walks");
        s.world.players[0].resources.gold -= 1;
        assert_eq!(s.can_undo(), None);
        assert_eq!(s.undo_move(), None);
        assert_eq!(s.world.hero(hero).unwrap().position, to);

        let mut s = game();
        let hero = red_hero(&s);
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("walks");
        s.end_turn().expect("ends");
        assert!(s.orders.undo.is_none());
    }

    #[test]
    fn a_failed_step_offers_no_undo() {
        let mut s = game();
        let hero = red_hero(&s);
        s.world.hero_mut(hero).unwrap().movement = 10;
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("tries");
        assert_eq!(s.can_undo(), None);
    }

    /// Red with three heroes in a row, all with a full day ahead.
    fn three_heroes() -> (GameSession, [HeroId; 3]) {
        let mut s = game();
        let first = red_hero(&s);
        let faction = s.world.player(PlayerId(0)).unwrap().faction.clone();
        let at = s.world.hero(first).unwrap().position;
        let mut ids = vec![first];
        for dx in [3, 6] {
            let tile = Tile::new((at.x + dx).min(s.world.map.width as i32 - 2), (at.y + 3).min(s.world.map.height as i32 - 2));
            ids.push(s.spawn_hero(PlayerId(0), &faction, tile, false).expect("spawns"));
        }
        for id in &ids {
            s.world.hero_mut(*id).unwrap().movement = 1500;
        }
        (s, [ids[0], ids[1], ids[2]])
    }

    #[test]
    fn next_hero_cycles_forwards_and_back() {
        let (s, [a, b, c]) = three_heroes();
        assert_eq!(s.next_hero(None, false), Some(a));
        assert_eq!(s.next_hero(None, true), Some(c));
        assert_eq!(s.next_hero(Some(a), false), Some(b));
        assert_eq!(s.next_hero(Some(b), false), Some(c));
        assert_eq!(s.next_hero(Some(c), false), Some(a));
        assert_eq!(s.next_hero(Some(a), true), Some(c));
        assert_eq!(s.next_hero(Some(b), true), Some(a));
    }

    #[test]
    fn next_hero_skips_the_sleeping_and_the_spent() {
        let (mut s, [a, b, c]) = three_heroes();
        s.set_asleep(b, true).unwrap();
        assert_eq!(s.next_hero(Some(a), false), Some(c));
        s.world.hero_mut(c).unwrap().movement = 0;
        assert_eq!(s.next_hero(Some(a), false), Some(a), "only the current hero is left");
        s.world.hero_mut(a).unwrap().movement = 0;
        assert_eq!(s.next_hero(Some(a), false), None);
        assert!(s.ready_heroes().is_empty());
        s.set_asleep(b, false).unwrap();
        assert_eq!(s.ready_heroes(), vec![b]);
    }

    #[test]
    fn moving_wakes_a_hero_and_undo_puts_them_back_to_sleep() {
        let mut s = game();
        let hero = red_hero(&s);
        s.set_asleep(hero, true).unwrap();
        let to = free_step(&s, hero);
        s.move_hero(hero, to).expect("walks");
        assert!(!s.is_asleep(hero));
        s.undo_move().expect("undoes");
        assert!(s.is_asleep(hero));
    }

    #[test]
    fn sleeping_heroes_are_saved() {
        let mut s = game();
        let hero = red_hero(&s);
        s.set_asleep(hero, true).unwrap();
        let json = s.save_json().unwrap();
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).unwrap();
        assert!(loaded.is_asleep(hero));
        // Saves from before sleeping heroes load with everyone awake.
        let old = json.replace(&format!(",\"sleeping\":[{}]", hero.0), "");
        assert_ne!(old, json);
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &old).unwrap();
        assert!(!loaded.is_asleep(hero));
    }
}
