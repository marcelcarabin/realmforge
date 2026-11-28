//! What a hero wears and packs: treasures, the places they fit and the sets they make up.

use crate::{Artifact, ArtifactId, ArtifactSetId, Bonus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many treasures a hero can carry unworn.
pub const PACK_SLOTS: usize = 12;

/// The kind of place a treasure is made for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SlotKind {
    Head,
    Neck,
    Torso,
    /// The weapon hand.
    Weapon,
    /// The shield hand.
    Shield,
    #[default]
    Ring,
    Feet,
    Cloak,
}

impl SlotKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Neck => "Neck",
            Self::Torso => "Torso",
            Self::Weapon => "Weapon hand",
            Self::Shield => "Shield hand",
            Self::Ring => "Ring",
            Self::Feet => "Feet",
            Self::Cloak => "Cloak",
        }
    }
}

/// One of the places on a hero where a treasure is worn. A hero has two for rings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Slot { Head, Neck, Torso, Weapon, Shield, LeftRing, RightRing, Feet, Cloak }

impl Slot {
    pub const ALL: [Slot; 9] = [
        Self::Head, Self::Neck, Self::Torso, Self::Weapon, Self::Shield,
        Self::LeftRing, Self::RightRing, Self::Feet, Self::Cloak,
    ];

    /// What fits here.
    pub fn kind(self) -> SlotKind {
        match self {
            Self::Head => SlotKind::Head,
            Self::Neck => SlotKind::Neck,
            Self::Torso => SlotKind::Torso,
            Self::Weapon => SlotKind::Weapon,
            Self::Shield => SlotKind::Shield,
            Self::LeftRing | Self::RightRing => SlotKind::Ring,
            Self::Feet => SlotKind::Feet,
            Self::Cloak => SlotKind::Cloak,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::LeftRing => "Left ring",
            Self::RightRing => "Right ring",
            other => other.kind().name(),
        }
    }
}

/// The set a treasure belongs to, copied from the content (like its bonus) so the hero needs
/// no lookups to know its strength.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetPiece {
    pub id: ArtifactSetId,
    pub name: String,
    /// How many pieces make the whole set.
    pub pieces: u8,
    /// What wearing all of them adds.
    pub bonus: Bonus,
}

/// Where among a hero's things a treasure is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Worn(Slot),
    /// A backpack place, counted from 0. Places past the last item mean "at the end".
    Pack(usize),
}

/// Why a treasure cannot go somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearError {
    /// There is nothing at that place.
    Empty,
    /// The treasure is not made for that slot.
    WrongSlot,
    PackFull,
    /// A hero never carries two of the same treasure.
    Duplicate,
}

/// A hero's treasures: those worn, which alone give bonuses, and the backpack.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equipment {
    worn: BTreeMap<Slot, Artifact>,
    pack: Vec<Artifact>,
}

impl Equipment {
    /// What is worn in `slot`.
    pub fn worn(&self, slot: Slot) -> Option<&Artifact> {
        self.worn.get(&slot)
    }

    /// Everything worn, head first.
    pub fn worn_items(&self) -> impl Iterator<Item = (Slot, &Artifact)> {
        self.worn.iter().map(|(&s, a)| (s, a))
    }

    /// The backpack, in order.
    pub fn pack(&self) -> &[Artifact] {
        &self.pack
    }

    pub fn get(&self, place: Place) -> Option<&Artifact> {
        match place {
            Place::Worn(slot) => self.worn(slot),
            Place::Pack(i) => self.pack.get(i),
        }
    }

    /// Everything carried, worn or packed.
    pub fn carried(&self) -> impl Iterator<Item = &Artifact> {
        self.worn.values().chain(&self.pack)
    }

    /// How many treasures are carried.
    pub fn len(&self) -> usize {
        self.worn.len() + self.pack.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn has(&self, id: &ArtifactId) -> bool {
        self.carried().any(|a| &a.id == id)
    }

    /// The first empty slot that takes `kind`.
    pub fn free_slot(&self, kind: SlotKind) -> Option<Slot> {
        Slot::ALL.into_iter().find(|s| s.kind() == kind && !self.worn.contains_key(s))
    }

    /// Whether [`Equipment::receive`] would take `item`.
    pub fn can_receive(&self, item: &Artifact) -> bool {
        !self.has(&item.id) && (self.free_slot(item.slot).is_some() || self.pack.len() < PACK_SLOTS)
    }

    /// Takes a new treasure: worn if a slot for it is empty (the slot is returned), else
    /// put in the backpack.
    pub fn receive(&mut self, item: Artifact) -> Result<Option<Slot>, GearError> {
        if self.has(&item.id) {
            return Err(GearError::Duplicate);
        }
        if let Some(slot) = self.free_slot(item.slot) {
            self.worn.insert(slot, item);
            return Ok(Some(slot));
        }
        if self.pack.len() >= PACK_SLOTS {
            return Err(GearError::PackFull);
        }
        self.pack.push(item);
        Ok(None)
    }

    /// Takes in an old save's plain list. Nothing is ever dropped, even past the pack's size.
    pub fn absorb(&mut self, items: Vec<Artifact>) {
        for item in items {
            match self.free_slot(item.slot) {
                Some(slot) => {
                    self.worn.insert(slot, item);
                }
                None => self.pack.push(item),
            }
        }
    }

    /// Rewrites every carried treasure with `f`, moving to the backpack any that no longer
    /// fits where it is worn.
    pub fn refresh(&mut self, mut f: impl FnMut(&mut Artifact)) {
        self.carried_mut().for_each(&mut f);
        let misfits: Vec<Slot> = self.worn.iter().filter(|(s, a)| s.kind() != a.slot).map(|(&s, _)| s).collect();
        let loose: Vec<Artifact> = misfits.iter().filter_map(|s| self.worn.remove(s)).collect();
        self.absorb(loose);
    }

    fn carried_mut(&mut self) -> impl Iterator<Item = &mut Artifact> {
        self.worn.values_mut().chain(&mut self.pack)
    }

    /// Removes and returns everything.
    pub fn take_all(&mut self) -> Vec<Artifact> {
        let worn = std::mem::take(&mut self.worn).into_values();
        worn.chain(std::mem::take(&mut self.pack)).collect()
    }

    fn remove(&mut self, place: Place) -> Option<Artifact> {
        match place {
            Place::Worn(slot) => self.worn.remove(&slot),
            Place::Pack(i) => (i < self.pack.len()).then(|| self.pack.remove(i)),
        }
    }

    /// Puts `item` back where something was just removed from `place`.
    fn restore(&mut self, place: Place, item: Artifact) {
        match place {
            Place::Worn(slot) if slot.kind() == item.slot => {
                self.worn.insert(slot, item);
            }
            Place::Worn(_) => self.pack.push(item),
            Place::Pack(i) => self.pack.insert(i.min(self.pack.len()), item),
        }
    }

    /// Moves one of the hero's own treasures: equips, unequips or swaps. A slot's former
    /// occupant takes the moved item's old place. A worn item dropped on a packed one that
    /// fits its slot trades places with it. Changes nothing when refused.
    pub fn move_item(&mut self, from: Place, to: Place) -> Result<(), GearError> {
        let kind = self.get(from).ok_or(GearError::Empty)?.slot;
        if from == to {
            return Ok(());
        }
        match (from, to) {
            (_, Place::Worn(slot)) => {
                if slot.kind() != kind {
                    return Err(GearError::WrongSlot);
                }
                let displaced = self.worn.remove(&slot);
                let item = self.remove(from).ok_or(GearError::Empty)?;
                self.worn.insert(slot, item);
                if let Some(old) = displaced {
                    self.restore(from, old);
                }
            }
            (Place::Pack(i), Place::Pack(j)) => {
                if j < self.pack.len() {
                    self.pack.swap(i, j);
                } else {
                    let item = self.pack.remove(i);
                    self.pack.push(item);
                }
            }
            (Place::Worn(slot), Place::Pack(j)) => {
                if self.pack.get(j).is_some_and(|other| other.slot == slot.kind()) {
                    return self.move_item(Place::Pack(j), from);
                }
                if self.pack.len() >= PACK_SLOTS {
                    return Err(GearError::PackFull);
                }
                let item = self.worn.remove(&slot).ok_or(GearError::Empty)?;
                self.pack.push(item);
            }
        }
        Ok(())
    }

    /// Moves a treasure to another hero. Onto a worn slot, its occupant comes back in
    /// exchange; onto the backpack, the item is added at the end. Changes nothing when
    /// refused.
    pub fn hand_over(&mut self, from: Place, other: &mut Equipment, to: Place) -> Result<(), GearError> {
        let (mut giver, mut taker) = (self.clone(), other.clone());
        let item = giver.remove(from).ok_or(GearError::Empty)?;
        let displaced = match to {
            Place::Worn(slot) => {
                if slot.kind() != item.slot {
                    return Err(GearError::WrongSlot);
                }
                let displaced = taker.worn.remove(&slot);
                if taker.has(&item.id) {
                    return Err(GearError::Duplicate);
                }
                taker.worn.insert(slot, item);
                displaced
            }
            Place::Pack(_) => {
                if taker.has(&item.id) {
                    return Err(GearError::Duplicate);
                }
                if taker.pack.len() >= PACK_SLOTS {
                    return Err(GearError::PackFull);
                }
                taker.pack.push(item);
                None
            }
        };
        if let Some(old) = displaced {
            if giver.has(&old.id) {
                return Err(GearError::Duplicate);
            }
            // It takes the very place just emptied, so the pack grows no longer.
            giver.restore(from, old);
        }
        (*self, *other) = (giver, taker);
        Ok(())
    }

    /// How many pieces of the set `id` are worn.
    pub fn set_worn(&self, id: &ArtifactSetId) -> usize {
        self.worn.values().filter(|a| a.set.as_ref().is_some_and(|s| &s.id == id)).count()
    }

    /// The sets worn whole, each once.
    pub fn complete_sets(&self) -> Vec<&SetPiece> {
        let mut done: Vec<&SetPiece> = Vec::new();
        for set in self.worn.values().filter_map(|a| a.set.as_ref()) {
            if self.set_worn(&set.id) >= usize::from(set.pieces) && !done.iter().any(|d| d.id == set.id) {
                done.push(set);
            }
        }
        done
    }

    /// What the worn treasures add, complete sets included.
    pub fn bonus(&self) -> Bonus {
        let mut total = Bonus::default();
        for a in self.worn.values() {
            total += a.bonus;
        }
        for set in self.complete_sets() {
            total += set.bonus;
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, slot: SlotKind, might: i32) -> Artifact {
        Artifact { id: ArtifactId::new(id), bonus: Bonus { might, ..Bonus::default() }, slot, set: None }
    }

    fn piece(id: &str, slot: SlotKind) -> Artifact {
        let set = SetPiece {
            id: ArtifactSetId::new("trio"),
            name: "Trio".into(),
            pieces: 3,
            bonus: Bonus { ward: 5, ..Bonus::default() },
        };
        Artifact { set: Some(set), ..item(id, slot, 0) }
    }

    fn ids(pack: &[Artifact]) -> Vec<&str> {
        pack.iter().map(|a| a.id.as_str()).collect()
    }

    fn worn(g: &Equipment, slot: Slot) -> Option<&str> {
        g.worn(slot).map(|a| a.id.as_str())
    }

    #[test]
    fn a_found_item_is_worn_if_its_place_is_free_else_packed() {
        let mut g = Equipment::default();
        assert_eq!(g.receive(item("a", SlotKind::Ring, 1)), Ok(Some(Slot::LeftRing)));
        assert_eq!(g.receive(item("b", SlotKind::Ring, 1)), Ok(Some(Slot::RightRing)));
        assert_eq!(g.receive(item("c", SlotKind::Ring, 1)), Ok(None));
        assert_eq!(ids(g.pack()), ["c"]);
        assert_eq!(g.receive(item("a", SlotKind::Ring, 1)), Err(GearError::Duplicate));
        assert_eq!(g.len(), 3);
    }

    #[test]
    fn only_worn_items_give_bonuses() {
        let mut g = Equipment::default();
        g.receive(item("a", SlotKind::Head, 2)).unwrap();
        g.receive(item("b", SlotKind::Head, 7)).unwrap();
        assert_eq!(g.bonus().might, 2);
    }

    #[test]
    fn a_full_pack_still_takes_what_can_be_worn() {
        let mut g = Equipment::default();
        for i in 0..=PACK_SLOTS {
            g.receive(item(&format!("h{i}"), SlotKind::Head, 1)).unwrap();
        }
        assert_eq!(g.pack().len(), PACK_SLOTS);
        assert!(!g.can_receive(&item("more", SlotKind::Head, 1)));
        assert_eq!(g.receive(item("more", SlotKind::Head, 1)), Err(GearError::PackFull));
        assert_eq!(g.receive(item("boots", SlotKind::Feet, 1)), Ok(Some(Slot::Feet)));
        assert_eq!(g.move_item(Place::Worn(Slot::Feet), Place::Pack(PACK_SLOTS)), Err(GearError::PackFull));
        assert_eq!(worn(&g, Slot::Feet), Some("boots"), "a refusal changes nothing");
    }

    #[test]
    fn equipping_checks_the_slot_and_swaps_with_what_is_there() {
        let mut g = Equipment::default();
        g.receive(item("old", SlotKind::Head, 1)).unwrap();
        g.receive(item("new", SlotKind::Head, 3)).unwrap();
        assert_eq!(g.move_item(Place::Pack(0), Place::Worn(Slot::Feet)), Err(GearError::WrongSlot));
        g.move_item(Place::Pack(0), Place::Worn(Slot::Head)).unwrap();
        assert_eq!(worn(&g, Slot::Head), Some("new"));
        assert_eq!(ids(g.pack()), ["old"]);
        assert_eq!(g.move_item(Place::Worn(Slot::Neck), Place::Pack(0)), Err(GearError::Empty));
        assert_eq!(g.move_item(Place::Pack(7), Place::Worn(Slot::Head)), Err(GearError::Empty));
    }

    #[test]
    fn unequipping_packs_the_item_or_trades_with_a_fitting_one() {
        let mut g = Equipment::default();
        g.receive(item("worn", SlotKind::Head, 1)).unwrap();
        g.receive(item("spare", SlotKind::Head, 2)).unwrap();
        g.receive(item("ring", SlotKind::Ring, 0)).unwrap();
        // Dropped on a pack item that fits the slot: they trade.
        g.move_item(Place::Worn(Slot::Head), Place::Pack(0)).unwrap();
        assert_eq!(worn(&g, Slot::Head), Some("spare"));
        assert_eq!(ids(g.pack()), ["worn"]);
        // Dropped on an empty cell: it goes to the end of the pack.
        g.move_item(Place::Worn(Slot::LeftRing), Place::Pack(9)).unwrap();
        assert_eq!(ids(g.pack()), ["worn", "ring"]);
        // Two pack cells trade places.
        g.move_item(Place::Pack(1), Place::Pack(0)).unwrap();
        assert_eq!(ids(g.pack()), ["ring", "worn"]);
    }

    #[test]
    fn rings_move_between_hands() {
        let mut g = Equipment::default();
        g.receive(item("a", SlotKind::Ring, 1)).unwrap();
        g.move_item(Place::Worn(Slot::LeftRing), Place::Worn(Slot::RightRing)).unwrap();
        assert_eq!(worn(&g, Slot::LeftRing), None);
        assert_eq!(worn(&g, Slot::RightRing), Some("a"));
    }

    #[test]
    fn a_set_pays_only_when_every_piece_is_worn() {
        let mut g = Equipment::default();
        g.receive(piece("a", SlotKind::Ring)).unwrap();
        g.receive(piece("b", SlotKind::Ring)).unwrap();
        assert_eq!(g.bonus().ward, 0);
        assert!(g.complete_sets().is_empty());
        g.receive(piece("c", SlotKind::Neck)).unwrap();
        assert_eq!(g.bonus().ward, 5, "paid once, not once a piece");
        assert_eq!(g.complete_sets().len(), 1);
        assert_eq!(g.set_worn(&ArtifactSetId::new("trio")), 3);
        g.move_item(Place::Worn(Slot::Neck), Place::Pack(0)).unwrap();
        assert_eq!(g.bonus().ward, 0, "packed pieces do not count");
    }

    #[test]
    fn handing_over_checks_slots_packs_and_duplicates() {
        let mut a = Equipment::default();
        let mut b = Equipment::default();
        a.receive(item("x", SlotKind::Head, 1)).unwrap();
        a.receive(item("y", SlotKind::Head, 2)).unwrap();
        b.receive(item("y", SlotKind::Head, 2)).unwrap();
        assert_eq!(a.hand_over(Place::Pack(0), &mut b, Place::Pack(0)), Err(GearError::Duplicate));
        assert_eq!((a.len(), b.len()), (2, 1), "a refusal changes nothing");
        // A swap that would give a hero two of the same is refused too.
        assert_eq!(a.hand_over(Place::Worn(Slot::Head), &mut b, Place::Worn(Slot::Head)), Err(GearError::Duplicate));
        // Onto the other's worn slot: the two trade places.
        let mut c = Equipment::default();
        c.receive(item("z", SlotKind::Head, 3)).unwrap();
        a.hand_over(Place::Worn(Slot::Head), &mut c, Place::Worn(Slot::Head)).unwrap();
        assert_eq!(worn(&c, Slot::Head), Some("x"));
        assert_eq!(worn(&a, Slot::Head), Some("z"));
        assert_eq!(ids(a.pack()), ["y"]);
    }

    #[test]
    fn handing_over_to_the_pack_adds_at_its_end() {
        let mut a = Equipment::default();
        let mut b = Equipment::default();
        a.receive(item("x", SlotKind::Head, 1)).unwrap();
        assert_eq!(a.hand_over(Place::Worn(Slot::Head), &mut b, Place::Worn(Slot::Feet)), Err(GearError::WrongSlot));
        a.hand_over(Place::Worn(Slot::Head), &mut b, Place::Pack(5)).unwrap();
        assert!(a.is_empty());
        assert_eq!(ids(b.pack()), ["x"]);
    }

    #[test]
    fn an_old_list_is_worn_where_it_fits_and_packed_where_it_does_not() {
        let mut g = Equipment::default();
        g.absorb(vec![
            item("boots", SlotKind::Feet, 1),
            item("spurs", SlotKind::Feet, 1),
            item("hat", SlotKind::Head, 1),
        ]);
        assert_eq!(worn(&g, Slot::Feet), Some("boots"));
        assert_eq!(worn(&g, Slot::Head), Some("hat"));
        assert_eq!(ids(g.pack()), ["spurs"]);
    }

    #[test]
    fn equipment_survives_serialising() {
        let mut g = Equipment::default();
        g.receive(piece("a", SlotKind::Ring)).unwrap();
        g.receive(item("b", SlotKind::Head, 1)).unwrap();
        g.receive(item("c", SlotKind::Head, 1)).unwrap();
        let json = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Equipment>(&json).unwrap(), g);
    }
}
