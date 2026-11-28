//! The hero screen: a paper doll with a place for every worn treasure, the backpack, the
//! attributes and where they come from, skills and sets. Treasures are dragged, or clicked
//! and then clicked again where they should go. The rules live in [`GameSession`].

use super::adventure_panel::{bonus_text, paint_artifact};
use super::cards;
use super::gear_slot;
use super::inspect;
use super::paint;
use super::widgets::{Ui, BODY, HEADING, SMALL, TINY};
use crate::art::draw_cover;
use crate::audio::{cue, Sfx};
use crate::style::{self, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_core::{Attribute, Bonus, Hero, HeroId, Place, Slot, PACK_SLOTS};
use realm_game::GameSession;

/// How far (design units) a held button must travel to count as a drag.
const DRAG_START: f32 = 8.0;
const W: f32 = 1200.0;
const H: f32 = 780.0;
/// The paper doll's picture, 3 by 4.
const DOLL_W: f32 = 480.0;
const DOLL_H: f32 = 640.0;
/// A worn slot's side.
const SLOT: f32 = 80.0;
/// A backpack place's side.
const CELL: f32 = 70.0;
/// The column right of the doll.
const RIGHT_X: f32 = 556.0;
const RIGHT_W: f32 = W - RIGHT_X - 32.0;

/// Which hero's screen is open and what the pointer has hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroScreen {
    pub hero: HeroId,
    grip: Grip,
}

/// A treasure picked up, by a click or by the start of a drag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grip {
    pub picked: Option<Place>,
    /// Where the button went down on it, while it is still down.
    pressed: Option<Vec2>,
}

impl Grip {
    /// The button goes down at `at`, over the place `over` (which holds a treasure when
    /// `occupied`). Returns the move a second click asks for.
    pub fn press(&mut self, over: Option<Place>, occupied: bool, at: Vec2) -> Option<(Place, Place)> {
        if let Some(from) = self.picked.take() {
            self.pressed = None;
            return over.filter(|&to| to != from).map(|to| (from, to));
        }
        if occupied {
            self.picked = over;
            self.pressed = over.map(|_| at);
        }
        None
    }

    /// The button comes up over `over`. After a drag the treasure is dropped there; after
    /// a plain click it stays picked.
    pub fn release(&mut self, over: Option<Place>, at: Vec2, reach: f32) -> Option<(Place, Place)> {
        let start = self.pressed.take()?;
        if start.distance(at) <= reach {
            return None;
        }
        let from = self.picked.take()?;
        over.filter(|&to| to != from).map(|to| (from, to))
    }

    /// The treasure being dragged, once the pointer has moved far enough.
    fn dragged(&self, at: Vec2, reach: f32) -> Option<Place> {
        self.picked.filter(|_| self.pressed.is_some_and(|start| start.distance(at) > reach))
    }
}

impl HeroScreen {
    pub fn new(hero: HeroId) -> Self {
        Self { hero, grip: Grip::default() }
    }
}

/// One attribute and where it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub total: i32,
    pub own: i32,
    /// Worn treasures, apart from set bonuses.
    pub worn: i32,
    pub sets: i32,
    pub skills: i32,
}

fn pick(b: Bonus, attribute: Attribute) -> i32 {
    match attribute {
        Attribute::Might => b.might,
        Attribute::Ward => b.ward,
        Attribute::Arcana => b.arcana,
        Attribute::Lore => b.lore,
    }
}

/// How `attribute` of `hero` adds up.
pub fn split(hero: &Hero, attribute: Attribute) -> Split {
    let own = attribute.of(&hero.attributes);
    let total = attribute.of(&hero.effective_attributes());
    let worn = hero.gear.worn_items().map(|(_, a)| pick(a.bonus, attribute)).sum();
    let sets = hero.gear.complete_sets().iter().map(|s| pick(s.bonus, attribute)).sum();
    Split { total, own, worn, sets, skills: total - own - worn - sets }
}

impl Split {
    /// "2 own, +3 worn" and so on, only the parts that count.
    fn parts(&self) -> Vec<String> {
        let mut parts = vec![format!("{} own", self.own)];
        for (n, what) in [(self.worn, "worn"), (self.sets, "set"), (self.skills, "skill")] {
            if n != 0 {
                parts.push(format!("{n:+} {what}"));
            }
        }
        parts
    }
}

/// Where each slot sits on the doll, as shares of the picture: its centre.
fn on_doll(slot: Slot) -> Vec2 {
    let (x, y) = match slot {
        Slot::Head => (0.50, 0.095),
        Slot::Neck => (0.50, 0.236),
        Slot::Torso => (0.50, 0.385),
        Slot::Cloak => (0.17, 0.27),
        Slot::Weapon => (0.17, 0.50),
        Slot::LeftRing => (0.17, 0.69),
        Slot::Shield => (0.83, 0.50),
        Slot::RightRing => (0.83, 0.69),
        Slot::Feet => (0.50, 0.90),
    };
    vec2(x, y)
}

/// Every place on the screen and its box.
fn places(ui: &Ui, left: f32, top: f32) -> Vec<(Place, Rect)> {
    let worn = Slot::ALL.into_iter().map(|slot| {
        let c = on_doll(slot);
        let (x, y) = (left + 40.0 + c.x * DOLL_W - SLOT / 2.0, top + 100.0 + c.y * DOLL_H - SLOT / 2.0);
        (Place::Worn(slot), ui.rect(x, y, SLOT, SLOT))
    });
    let pack = (0..PACK_SLOTS).map(|i| {
        let (column, line) = ((i % 6) as f32, (i / 6) as f32);
        let r = ui.rect(left + RIGHT_X + column * (CELL + 10.0), top + 610.0 + line * (CELL + 8.0), CELL, CELL);
        (Place::Pack(i), r)
    });
    worn.chain(pack).collect()
}

/// The first line of the screen's help.
const HINT: &str = "Drag a treasure, or click it and then its new place. Only worn treasures count. H or Esc closes.";

/// Draws the hero screen over the map. Returns whether it closed, and a notice to show.
pub fn draw(ui: &mut Ui, session: &mut GameSession, screen: &mut HeroScreen) -> (bool, Option<String>) {
    let Some(hero) = session.world.hero(screen.hero) else { return (true, None) };
    if hero.owner != session.world.current_player {
        return (true, None);
    }
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));
    let name = session.hero_name(screen.hero);
    let title = ui.rect(left + 40.0, top + 48.0, 0.0, 0.0);
    ui.heading(&name, title.x, title.y, HEADING, ui.s(W - 240.0));
    let hint = ui.rect(left + 40.0, top + 76.0, 0.0, 0.0);
    ui.text_fit(HINT, hint.x, hint.y, TINY, TAN, ui.s(W - 80.0));

    doll(ui, left, top);
    figures(ui, session, hero, left, top);

    let boxes = places(ui, left, top);
    let over = boxes.iter().find(|(_, r)| ui.hovered(*r)).map(|(p, _)| *p);
    let occupied = over.is_some_and(|p| hero.gear.get(p).is_some());
    let reach = ui.s(DRAG_START);
    let mut wanted = None;
    if ui.click && over.is_some() {
        ui.click = false;
        wanted = screen.grip.press(over, occupied, ui.mouse);
    } else if ui.click {
        // A click on nothing lets go.
        screen.grip = Grip::default();
    }
    if is_mouse_button_released(MouseButton::Left) {
        wanted = wanted.or(screen.grip.release(over, ui.mouse, reach));
    }
    let dragged = screen.grip.dragged(ui.mouse, reach);
    let held = screen.grip.picked.and_then(|p| hero.gear.get(p));
    for &(place, r) in &boxes {
        let item = hero.gear.get(place).filter(|_| dragged != Some(place));
        let label = match place {
            Place::Worn(slot) => Some(slot.name()),
            Place::Pack(_) => None,
        };
        gear_slot::paint(ui, session, item, label, r);
        // Where the held treasure may be worn.
        if let (Some(held), Place::Worn(slot)) = (held, place) {
            if slot.kind() == held.slot {
                style::gold_edge(r, ui.line(2.0));
            }
        }
        if screen.grip.picked == Some(place) {
            style::gold_edge(r, ui.line(3.0));
        } else if ui.hovered(r) && (item.is_some() || held.is_some()) {
            style::gold_edge(r, ui.line(1.6));
        }
        if let Some(item) = item {
            inspect::offer(ui, r, || Some(cards::artifact(&session.content, &item.id, item.bonus)));
        }
    }
    if let Some(item) = dragged.and_then(|p| hero.gear.get(p)) {
        let side = ui.s(SLOT);
        let r = Rect::new(ui.mouse.x - side / 2.0, ui.mouse.y - side / 2.0, side, side);
        let rarity = session.content.artifact(&item.id).map_or(1, |d| d.rarity);
        paint_artifact(ui, &item.id, item.bonus, rarity, r);
    } else if let Some(item) = over.filter(|_| screen.grip.picked.is_none()).and_then(|p| hero.gear.get(p)) {
        let lines = gear_slot::lines(session, hero, item);
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }

    let done = ui.button(ui.rect(left + W - 32.0 - 140.0, top + 22.0, 140.0, 36.0), "Done", true);
    let mut notice = None;
    if let Some((from, to)) = wanted {
        match session.move_gear(screen.hero, from, screen.hero, to) {
            Ok(()) => cue(Sfx::Recruit),
            Err(e) => {
                cue(Sfx::Error);
                notice = Some(super::format::error_text(&session.content, &e));
            }
        }
    }
    let close = done || [KeyCode::Escape, KeyCode::Enter, KeyCode::H].into_iter().any(is_key_pressed);
    if close {
        cue(Sfx::Page);
    }
    (close, notice)
}

/// The painted armour stand the slots hang on.
fn doll(ui: &Ui, left: f32, top: f32) {
    let r = ui.rect(left + 40.0, top + 100.0, DOLL_W, DOLL_H);
    match ui.art.doll() {
        Some(sprite) => draw_cover(sprite, r),
        None => ui.row(r),
    }
    style::brass_frame(r, ui.line(2.0));
}

/// The right-hand column: face, attributes, skills, sets and the backpack's heading.
fn figures(ui: &Ui, session: &GameSession, hero: &Hero, left: f32, top: f32) {
    let x = left + RIGHT_X;
    let face = ui.rect(x, top + 100.0, 92.0, 92.0);
    paint::portrait(ui, &hero.def, face);
    style::brass_frame(face, ui.line(2.0));
    let me = session.world.current_player;
    inspect::offer(ui, face, || Some(cards::hero(session, hero, me)));
    let room = ui.s(RIGHT_W - 108.0);
    let line = |y: f32| ui.rect(x + 108.0, top + y, 0.0, 0.0);
    let class = session.hero_class(hero.id).title;
    let at = line(122.0);
    ui.text_fit(&format!("Level {} {class}", hero.level), at.x, at.y, BODY, CREAM, room);
    match session.specialty_lines(&hero.def) {
        Some([title, skill, perk]) => {
            let at = line(150.0);
            ui.text_fit(&format!("Specialty: {title}"), at.x, at.y, SMALL, GOLD, room);
            ui.text_wrapped(&format!("{perk}. {skill}."), vec2(at.x, line(174.0).y), TINY, TAN, room, 2);
        }
        None => {
            let at = line(150.0);
            ui.text_fit("No specialty", at.x, at.y, SMALL, TAN, room);
        }
    }

    let wide = (RIGHT_W - 3.0 * 6.0) / 4.0;
    for (i, attribute) in [Attribute::Might, Attribute::Ward, Attribute::Arcana, Attribute::Lore].into_iter().enumerate() {
        let cell = ui.rect(x + i as f32 * (wide + 6.0), top + 212.0, wide, 116.0);
        ui.row(cell);
        let s = split(hero, attribute);
        let tint = if s.total > s.own { GOOD } else { GOLD };
        let row = |y: f32, h: f32| Rect::new(cell.x, cell.y + ui.s(y), cell.w, ui.s(h));
        ui.text_centered(&s.total.to_string(), row(4.0, 30.0), HEADING, tint);
        ui.text_centered(&format!("{attribute:?}"), row(34.0, 22.0), SMALL, CREAM);
        // Two parts to a line.
        for (n, pair) in s.parts().chunks(2).enumerate() {
            ui.text_centered(&pair.join(", "), row(62.0 + n as f32 * 22.0, 20.0), TINY, TAN);
        }
    }

    let also = Bonus { might: 0, ward: 0, arcana: 0, lore: 0, ..hero.bonus() };
    let text = bonus_text(also);
    let at = ui.rect(x, top + 354.0, 0.0, 0.0);
    let text = if text.is_empty() { "No other bonuses".to_string() } else { format!("Also: {text}") };
    ui.text_fit(&text, at.x, at.y, SMALL, TAN, ui.s(RIGHT_W));

    skills(ui, hero, x, top);
    sets(ui, session, hero, x, top);

    let at = ui.rect(x, top + 598.0, 0.0, 0.0);
    ui.heading(&format!("Backpack  {} of {PACK_SLOTS}", hero.gear.pack().len()), at.x, at.y, BODY, ui.s(RIGHT_W));
}

fn skills(ui: &Ui, hero: &Hero, x: f32, top: f32) {
    let at = ui.rect(x, top + 390.0, 0.0, 0.0);
    ui.heading("Skills", at.x, at.y, BODY, ui.s(RIGHT_W));
    if hero.skills.is_empty() {
        let at = ui.rect(x, top + 424.0, 0.0, 0.0);
        ui.text_fit("None yet: each new level teaches one.", at.x, at.y, SMALL, TAN, ui.s(RIGHT_W));
    }
    let wide = (RIGHT_W - 2.0 * 6.0) / 3.0;
    for (i, skill) in hero.skills.iter().enumerate() {
        let (column, line) = ((i % 3) as f32, (i / 3) as f32);
        let r = ui.rect(x + column * (wide + 6.0), top + 402.0 + line * 34.0, wide, 30.0);
        ui.row(r);
        let label = format!("{} {}", skill.kind.name(), super::spells::numeral(skill.rank));
        ui.text_centered(&label, r, TINY, CREAM);
        inspect::offer(ui, r, || Some(cards::skill(skill.kind, skill.rank)));
    }
}

/// Every set the hero carries a piece of, and how much of it is worn.
fn sets(ui: &Ui, session: &GameSession, hero: &Hero, x: f32, top: f32) {
    let at = ui.rect(x, top + 498.0, 0.0, 0.0);
    ui.heading("Sets", at.x, at.y, BODY, ui.s(RIGHT_W));
    let carried = session.content.sets.iter().filter(|s| hero.gear.carried().any(|a| a.set.as_ref().is_some_and(|p| p.id == s.id)));
    let mut shown = 0;
    for set in carried.take(3) {
        let pieces = session.content.pieces_of(&set.id).count();
        let worn = hero.gear.set_worn(&set.id);
        let tint = if worn >= pieces { GOOD } else { TAN };
        let at = ui.rect(x, top + 524.0 + shown as f32 * 22.0, 0.0, 0.0);
        let text = format!("{}  {worn} of {pieces} worn: {}", set.name, bonus_text(set.bonus));
        ui.text_fit(&text, at.x, at.y, SMALL, tint, ui.s(RIGHT_W));
        shown += 1;
    }
    if shown == 0 {
        let at = ui.rect(x, top + 524.0, 0.0, 0.0);
        ui.text_fit("No pieces of any set yet.", at.x, at.y, SMALL, TAN, ui.s(RIGHT_W));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: Place = Place::Worn(Slot::Head);
    const BAG: Place = Place::Pack(0);

    #[test]
    fn click_then_click_moves_and_the_same_place_lets_go() {
        let mut g = Grip::default();
        assert_eq!(g.press(Some(BAG), true, Vec2::ZERO), None);
        assert_eq!(g.release(Some(BAG), Vec2::ZERO, 8.0), None);
        assert_eq!(g.picked, Some(BAG), "a plain click keeps hold");
        assert_eq!(g.press(Some(HEAD), false, Vec2::ZERO), Some((BAG, HEAD)));
        assert_eq!(g.release(Some(HEAD), Vec2::ZERO, 8.0), None);
        assert_eq!(g.picked, None);
        g.press(Some(HEAD), true, Vec2::ZERO);
        assert_eq!(g.press(Some(HEAD), true, Vec2::ZERO), None);
        assert_eq!(g.picked, None);
    }

    #[test]
    fn a_drag_drops_where_the_button_comes_up() {
        let mut g = Grip::default();
        g.press(Some(HEAD), true, Vec2::ZERO);
        assert_eq!(g.release(Some(BAG), vec2(200.0, 0.0), 8.0), Some((HEAD, BAG)));
        g.press(Some(HEAD), true, Vec2::ZERO);
        assert_eq!(g.release(None, vec2(200.0, 0.0), 8.0), None, "dropped on nothing");
        assert_eq!(g.picked, None);
    }

    #[test]
    fn an_empty_place_is_not_picked_up() {
        let mut g = Grip::default();
        assert_eq!(g.press(Some(HEAD), false, Vec2::ZERO), None);
        assert_eq!(g.picked, None);
    }

    #[test]
    fn attributes_split_into_own_worn_set_and_skill() {
        let content = realm_content::Content::load_embedded().unwrap();
        let setup = realm_game::NewGame { water: Default::default(), underground: None,
            players: (0..2)
                .map(|i| realm_game::PlayerSetup {
                    name: format!("P{i}"),
                    faction: content.factions[i].id.clone(),
                    controller: realm_core::Controller::Human,
                })
                .collect(),
            size: realm_game::MapSize::Small,
            seed: 3,
            difficulty: Default::default(),
            goal: Default::default(),
        };
        let s = GameSession::new_game(content, &setup).unwrap();
        let mut hero = s.world.heroes[0].clone();
        hero.skills.clear();
        for id in ["heronbone_ring", "eelsilver_band", "millpond_pendant"] {
            let item = s.content.item(&realm_core::ArtifactId::new(id)).unwrap();
            hero.gear.receive(item).unwrap();
        }
        hero.learn(realm_core::SkillKind::Sorcery);
        let own = hero.attributes.arcana;
        let skill = realm_core::SkillKind::Sorcery.bonus(1).arcana;
        let got = split(&hero, Attribute::Arcana);
        assert_eq!(got, Split { total: own + 2 + 2 + skill, own, worn: 2, sets: 2, skills: skill });
    }
}
