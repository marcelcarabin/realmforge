#![allow(dead_code)]
use realm_adventure::*;
use realm_core::*;

pub fn t(x: i32, y: i32) -> Tile {
    Tile::new(x, y)
}

pub fn player(id: u8) -> Player {
    Player {
        id: PlayerId(id),
        name: format!("P{id}"),
        faction: FactionId::new("test"),
        controller: Controller::Human,
        resources: Resources::default(),
        defeated: false,
    }
}

pub fn hero(id: u32, owner: u8, at: Tile) -> Hero {
    Hero {
        id: HeroId(id),
        def: HeroDefId::new("test.hero"),
        owner: PlayerId(owner),
        position: at,
        attributes: Attributes::default(),
        level: 1,
        experience: 0,
        focus: 0,
        movement: 1500,
        army: Army::default(),
        spells: Vec::new(),
        gear: Default::default(),
        loose_artifacts: Vec::new(),
        skills: Vec::new(),
        skill_offers: Vec::new(),
        level_gains: Vec::new(),
        chest: None,
        perk: None,
        cast_today: Vec::new(),
        machines: Vec::new(),
    }
}

/// All-grass world with two players and no heroes.
pub fn world(w: u32, h: u32) -> World {
    World::new(
        Map::filled(w, h, Terrain::Grass),
        Default::default(),
        vec![player(0), player(1)],
    )
}

pub fn walk(w: &mut World, id: u32, to: Tile) -> Vec<AdventureEvent> {
    let from = w.hero(HeroId(id)).expect("hero").position;
    let p = path(w, from, to, HeroId(id)).expect("path");
    w.move_hero(HeroId(id), &p)
}

pub fn pos(w: &World, id: u32) -> Tile {
    w.hero(HeroId(id)).expect("hero").position
}

pub fn movement(w: &World, id: u32) -> i32 {
    w.hero(HeroId(id)).expect("hero").movement
}
