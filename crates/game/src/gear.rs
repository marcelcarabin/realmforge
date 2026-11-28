//! Treasures between a hero's slots and backpack, and between heroes who meet. The rules of
//! what fits where are [`realm_core::Equipment`]'s.

use crate::session::{GameError, GameSession};
use realm_core::{GearError, Hero, HeroId, Place};

fn refusal(why: GearError) -> GameError {
    GameError::Transfer(match why {
        GearError::Empty => "there is no treasure there",
        GearError::WrongSlot => "it is not made to be worn there",
        GearError::PackFull => "that backpack is full",
        GearError::Duplicate => "a hero cannot carry two of the same treasure",
    })
}

/// Focus beyond what the hero can now hold is lost.
fn clamp_focus(hero: &mut Hero) {
    hero.focus = hero.focus.min(hero.max_focus());
}

impl GameSession {
    /// Drags a treasure from `at` of hero `from` to `dest` of hero `to`: equips, unequips or
    /// swaps. Between two heroes they must meet.
    pub fn move_gear(&mut self, from: HeroId, at: Place, to: HeroId, dest: Place) -> Result<(), GameError> {
        self.exchange_check(from, to)?;
        let mut giver = self.world.hero(from).ok_or(GameError::UnknownHero)?.gear.clone();
        if from == to {
            giver.move_item(at, dest).map_err(refusal)?;
        } else {
            let mut taker = self.world.hero(to).ok_or(GameError::UnknownHero)?.gear.clone();
            giver.hand_over(at, &mut taker, dest).map_err(refusal)?;
            if let Some(h) = self.world.hero_mut(to) {
                h.gear = taker;
                clamp_focus(h);
            }
        }
        if let Some(h) = self.world.hero_mut(from) {
            h.gear = giver;
            clamp_focus(h);
        }
        Ok(())
    }

    /// Hands the treasure at `at` to a hero `from` meets, who wears it if its slot there is
    /// empty and packs it otherwise.
    pub fn give_gear(&mut self, from: HeroId, at: Place, to: HeroId) -> Result<(), GameError> {
        self.meet(from, to)?;
        let giver = self.world.hero(from).ok_or(GameError::UnknownHero)?;
        let item = giver.gear.get(at).ok_or(refusal(GearError::Empty))?;
        let taker = self.world.hero(to).ok_or(GameError::UnknownHero)?;
        let dest = taker.gear.free_slot(item.slot).map_or(Place::Pack(usize::MAX), Place::Worn);
        self.move_gear(from, at, to, dest)
    }

    /// After loading: every treasure learns its slot and set from the content, and an old
    /// save's plain list is worn where it fits and packed where it does not.
    pub(crate) fn restore_gear(&mut self) {
        let content = &self.content;
        for hero in &mut self.world.heroes {
            let refresh = |a: &mut realm_core::Artifact| {
                if let Some(fresh) = content.item(&a.id) {
                    a.slot = fresh.slot;
                    a.set = fresh.set;
                }
            };
            hero.gear.refresh(refresh);
            let mut loose = std::mem::take(&mut hero.loose_artifacts);
            if !loose.is_empty() {
                loose.iter_mut().for_each(refresh);
                hero.gear.absorb(loose);
                clamp_focus(hero);
            }
        }
    }
}
