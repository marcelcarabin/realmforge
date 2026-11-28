//! Heroes of one player meeting on the map: trading troops and treasures.
//!
//! Two heroes meet when they stand on neighbouring tiles (a hero cannot walk onto a friendly
//! hero's tile, so a walk towards one ends beside it). Every exchange keeps each hero with at
//! least one stack.

use crate::session::{GameError, GameSession};
use realm_core::{HeroId, Tile, ARMY_SLOTS, MAX_ARTIFACTS};

/// True when `a` and `b` are the same tile or touch, diagonals included.
pub fn adjacent(a: Tile, b: Tile) -> bool {
    (a.x - b.x).abs() <= 1 && (a.y - b.y).abs() <= 1
}

impl GameSession {
    /// Whether heroes `a` and `b` can trade now: both the current player's, and side by side.
    pub fn meet(&self, a: HeroId, b: HeroId) -> Result<(), GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let ha = self.world.hero(a).ok_or(GameError::UnknownHero)?;
        let hb = self.world.hero(b).ok_or(GameError::UnknownHero)?;
        if ha.owner != self.world.current_player || hb.owner != ha.owner {
            return Err(GameError::NotYourTurn);
        }
        if a == b {
            return Err(GameError::Transfer("a hero cannot meet itself"));
        }
        if !adjacent(ha.position, hb.position) {
            return Err(GameError::Transfer("the heroes must stand side by side"));
        }
        Ok(())
    }

    /// Checks a hero-to-hero exchange; `from == to` rearranges one hero's own army.
    fn exchange_check(&self, from: HeroId, to: HeroId) -> Result<(), GameError> {
        if from != to {
            return self.meet(from, to);
        }
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        let h = self.world.hero(from).ok_or(GameError::UnknownHero)?;
        if h.owner != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        Ok(())
    }

    /// Moves the stack in `from_slot` of `from`'s army to `to_slot` of `to`'s: into an empty
    /// slot, merged with the same creature, or swapped with a different one.
    pub fn swap_stack(&mut self, from: HeroId, from_slot: usize, to: HeroId, to_slot: usize) -> Result<(), GameError> {
        let count = self.slot_count(from, from_slot)?;
        self.split_stack(from, from_slot, to, to_slot, count)
    }

    /// Moves `count` creatures from `from_slot` of `from` to `to_slot` of `to`. The target slot
    /// must be empty or hold the same creature, unless the whole stack moves: then two
    /// different stacks trade places.
    pub fn split_stack(
        &mut self,
        from: HeroId,
        from_slot: usize,
        to: HeroId,
        to_slot: usize,
        count: u32,
    ) -> Result<(), GameError> {
        self.exchange_check(from, to)?;
        if to_slot >= ARMY_SLOTS {
            return Err(GameError::Transfer("no such slot"));
        }
        let total = self.slot_count(from, from_slot)?;
        if count == 0 || count > total {
            return Err(GameError::Transfer("choose how many to move"));
        }
        if from == to && from_slot == to_slot {
            return Ok(());
        }
        let source = self.world.hero(from).ok_or(GameError::UnknownHero)?.army.clone();
        let target = self.world.hero(to).ok_or(GameError::UnknownHero)?.army.clone();
        let moving = source.slots[from_slot].clone().ok_or(GameError::Transfer("that slot is empty"))?;
        let there = if from == to { &source.slots[to_slot] } else { &target.slots[to_slot] };
        let whole = count == total;
        let mut new_source = source.clone();
        let mut new_target = if from == to { source.clone() } else { target.clone() };
        match there {
            None => {
                if from == to {
                    new_source.slots[to_slot] = Some(realm_core::Stack { unit: moving.unit.clone(), count });
                } else {
                    new_target.slots[to_slot] = Some(realm_core::Stack { unit: moving.unit.clone(), count });
                }
                reduce(&mut new_source.slots[from_slot], count);
            }
            Some(other) if other.unit == moving.unit => {
                if from == to {
                    add_to(&mut new_source.slots[to_slot], count);
                } else {
                    add_to(&mut new_target.slots[to_slot], count);
                }
                reduce(&mut new_source.slots[from_slot], count);
            }
            Some(other) if whole => {
                if from == to {
                    new_source.slots.swap(from_slot, to_slot);
                } else {
                    new_source.slots[from_slot] = Some(other.clone());
                    new_target.slots[to_slot] = Some(moving.clone());
                }
            }
            Some(_) => return Err(GameError::Transfer("split into an empty slot or a stack of the same creature")),
        }
        if from == to {
            new_target = new_source.clone();
        }
        if new_source.is_empty() || new_target.is_empty() {
            return Err(GameError::Transfer("a hero must keep at least one stack"));
        }
        if let Some(h) = self.world.hero_mut(from) {
            h.army = new_source;
        }
        if let Some(h) = self.world.hero_mut(to) {
            h.army = new_target;
        }
        Ok(())
    }

    /// Hands the treasure at `index` of `from`'s pack to `to`.
    pub fn move_artifact(&mut self, from: HeroId, index: usize, to: HeroId) -> Result<(), GameError> {
        self.meet(from, to)?;
        let giver = self.world.hero(from).ok_or(GameError::UnknownHero)?;
        let item = giver.artifacts.get(index).cloned().ok_or(GameError::Transfer("no such treasure"))?;
        let taker = self.world.hero(to).ok_or(GameError::UnknownHero)?;
        if taker.artifacts.len() >= MAX_ARTIFACTS {
            return Err(GameError::Transfer("that hero's packs are full"));
        }
        if taker.artifacts.iter().any(|a| a.id == item.id) {
            return Err(GameError::Transfer("that hero already carries one"));
        }
        if let Some(h) = self.world.hero_mut(from) {
            h.artifacts.remove(index);
            // Focus beyond what the hero can now hold is lost.
            h.focus = h.focus.min(h.max_focus());
        }
        if let Some(h) = self.world.hero_mut(to) {
            h.artifacts.push(item);
        }
        Ok(())
    }

    fn slot_count(&self, hero: HeroId, slot: usize) -> Result<u32, GameError> {
        let h = self.world.hero(hero).ok_or(GameError::UnknownHero)?;
        let stack = h.army.slots.get(slot).ok_or(GameError::Transfer("no such slot"))?;
        stack.as_ref().map(|s| s.count).ok_or(GameError::Transfer("that slot is empty"))
    }
}

fn reduce(slot: &mut Option<realm_core::Stack>, by: u32) {
    if let Some(s) = slot {
        s.count -= by;
        if s.count == 0 {
            *slot = None;
        }
    }
}

fn add_to(slot: &mut Option<realm_core::Stack>, by: u32) {
    if let Some(s) = slot {
        s.count += by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{MapSize, NewGame, PlayerSetup};
    use realm_content::Content;
    use realm_core::{Army, Artifact, ArtifactId, Bonus, Controller, PlayerId, Stack, UnitId};

    /// A game where player 0 has two heroes side by side.
    fn pair() -> (GameSession, HeroId, HeroId) {
        let content = Content::load_embedded().unwrap();
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = vec![
            PlayerSetup { name: "A".into(), faction: f[0].clone(), controller: Controller::Human },
            PlayerSetup { name: "B".into(), faction: f[1].clone(), controller: Controller::Computer },
        ];
        let mut s = GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap();
        let a = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id;
        let at = s.world.hero(a).unwrap().position;
        let spot = at
            .neighbors()
            .into_iter()
            .find(|t| s.world.map.passable(*t) && s.world.hero_at(*t).is_none() && !s.world.objects.contains_key(t))
            .unwrap();
        let b = s.spawn_hero(PlayerId(0), &f[0], spot, false).unwrap();
        (s, a, b)
    }

    fn army(units: &[(&str, u32)]) -> Army {
        let mut army = Army::default();
        for (i, (u, n)) in units.iter().enumerate() {
            army.slots[i] = Some(Stack { unit: UnitId::new(*u), count: *n });
        }
        army
    }

    fn counts(s: &GameSession, h: HeroId) -> Vec<Option<(String, u32)>> {
        s.world.hero(h).unwrap().army.slots.iter().map(|x| x.as_ref().map(|x| (x.unit.to_string(), x.count))).collect()
    }

    fn some(u: &str, n: u32) -> Option<(String, u32)> {
        Some((u.to_string(), n))
    }

    #[test]
    fn heroes_side_by_side_can_meet_others_cannot() {
        let (mut s, a, b) = pair();
        assert_eq!(s.meet(a, b), Ok(()));
        assert!(s.meet(a, a).is_err());
        s.world.hero_mut(b).unwrap().position.x += 5;
        assert!(s.meet(a, b).is_err(), "too far apart");
        let rival = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
        assert_eq!(s.meet(a, rival), Err(GameError::NotYourTurn));
    }

    #[test]
    fn stacks_move_merge_and_swap() {
        let (mut s, a, b) = pair();
        s.world.hero_mut(a).unwrap().army = army(&[("x", 5), ("y", 3)]);
        s.world.hero_mut(b).unwrap().army = army(&[("x", 2), ("z", 4)]);
        s.swap_stack(a, 1, b, 2).unwrap();
        assert_eq!(counts(&s, b)[2], some("y", 3), "into an empty slot");
        s.swap_stack(a, 0, b, 0).unwrap_err();
        s.swap_stack(b, 0, a, 0).unwrap();
        assert_eq!(counts(&s, a)[0], some("x", 7), "merged");
        assert_eq!(counts(&s, b)[0], None);
        s.swap_stack(a, 0, b, 1).unwrap();
        assert_eq!((counts(&s, a)[0].clone(), counts(&s, b)[1].clone()), (some("z", 4), some("x", 7)), "swapped");
    }

    #[test]
    fn splitting_needs_room_and_each_hero_keeps_a_stack() {
        let (mut s, a, b) = pair();
        s.world.hero_mut(a).unwrap().army = army(&[("x", 5)]);
        s.world.hero_mut(b).unwrap().army = army(&[("y", 2)]);
        assert!(s.swap_stack(a, 0, b, 1).is_err(), "the last stack stays");
        s.split_stack(a, 0, b, 1, 2).unwrap();
        assert_eq!((counts(&s, a)[0].clone(), counts(&s, b)[1].clone()), (some("x", 3), some("x", 2)));
        assert!(s.split_stack(a, 0, b, 0, 1).is_err(), "not onto a different creature");
        assert!(s.split_stack(a, 0, b, 2, 0).is_err());
        assert!(s.split_stack(a, 0, b, 2, 9).is_err());
        // Within one army: split off, then put back.
        s.split_stack(a, 0, a, 4, 1).unwrap();
        assert_eq!((counts(&s, a)[0].clone(), counts(&s, a)[4].clone()), (some("x", 2), some("x", 1)));
        s.swap_stack(a, 4, a, 0).unwrap();
        assert_eq!(counts(&s, a)[0], some("x", 3));
        let before = s.world.hero(a).unwrap().army.clone();
        assert!(s.swap_stack(a, 0, a, 9).is_err());
        assert_eq!(s.world.hero(a).unwrap().army, before, "a refusal changes nothing");
    }

    #[test]
    fn treasures_change_hands_when_there_is_room() {
        let (mut s, a, b) = pair();
        let item = |id: &str| Artifact { id: ArtifactId::new(id), bonus: Bonus { might: 1, ..Bonus::default() } };
        s.world.hero_mut(a).unwrap().artifacts = vec![item("ring"), item("cloak")];
        s.world.hero_mut(b).unwrap().artifacts = vec![item("cloak")];
        assert!(s.move_artifact(a, 1, b).is_err(), "already carries one");
        s.move_artifact(a, 0, b).unwrap();
        assert_eq!(s.world.hero(a).unwrap().artifacts.len(), 1);
        assert_eq!(s.world.hero(b).unwrap().artifacts.len(), 2);
        assert!(s.move_artifact(a, 5, b).is_err());
        s.world.hero_mut(b).unwrap().artifacts = (0..MAX_ARTIFACTS).map(|i| item(&format!("a{i}"))).collect();
        assert!(s.move_artifact(a, 0, b).is_err(), "full packs");
    }
}
