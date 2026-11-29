//! Shipyards: which towns may build one, and launching boats from it.

use realm_adventure::{MapObject, Terrain};
use realm_content::Content;
use realm_core::{BuildingId, Controller, HeroId, PlayerId, Resources, SpellId, Tile, TownId};
use realm_game::{GameError, GameSession, MapSize, NewGame, PlayerSetup, BOAT_COST};

const SLIP: &str = "common.shipyard";

/// A two-player game on open grass with nothing but the towns, and plenty to spend.
fn game() -> GameSession {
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
    for y in 0..h {
        for x in 0..w {
            s.world.map.set_terrain(Tile::new(x, y), Terrain::Grass);
        }
    }
    s.world
        .objects
        .retain(|_, o| matches!(o, MapObject::Town(_)));
    s.world.players[0].resources = Resources {
        gold: 50_000,
        timber: 100,
        ..Resources::default()
    };
    s
}

fn home(s: &GameSession) -> (TownId, Tile) {
    let t = s
        .towns
        .iter()
        .find(|t| t.owner == Some(PlayerId(0)))
        .expect("home");
    (t.id, t.position)
}

/// A tile `dx`, `dy` from the town, kept on the map.
fn near(s: &GameSession, dx: i32, dy: i32) -> Tile {
    let at = home(s).1;
    let inward = |from: i32, by: i32, size: u32| {
        if from < size as i32 / 2 {
            from + by
        } else {
            from - by
        }
    };
    Tile::new(
        inward(at.x, dx, s.world.map.width),
        inward(at.y, dy, s.world.map.height),
    )
}

fn flood(s: &mut GameSession, tiles: &[Tile]) {
    for &t in tiles {
        s.world.map.set_terrain(t, Terrain::Water);
    }
}

#[test]
fn only_a_town_within_two_tiles_of_water_may_build_a_shipyard() {
    let mut s = game();
    let (town, _) = home(&s);
    let slip = BuildingId::new(SLIP);
    assert!(!s.near_water(town));
    let wet = [near(&s, 3, 0)];
    flood(&mut s, &wet);
    assert!(!s.near_water(town), "three tiles is too far");
    let gold = s.current_player().resources.gold;
    assert!(matches!(s.build(town, &slip), Err(GameError::Shipyard(_))));
    assert_eq!(
        s.current_player().resources.gold,
        gold,
        "a refusal costs nothing"
    );
    let wet = [near(&s, 2, 2)];
    flood(&mut s, &wet);
    assert!(s.near_water(town));
    s.build(town, &slip).expect("builds");
    assert!(s.has_shipyard(town));
}

#[test]
fn a_shipyard_launches_boats_on_the_nearest_free_water() {
    let mut s = game();
    let (town, _) = home(&s);
    let (close, far) = (near(&s, 1, 0), near(&s, 2, 2));
    flood(&mut s, &[close, far]);
    assert!(
        matches!(s.build_boat(town), Err(GameError::Shipyard(_))),
        "no slip yet"
    );
    s.build(town, &BuildingId::new(SLIP)).expect("builds");
    let before = s.current_player().resources;
    assert_eq!(s.harbour_tile(town), Some(close));
    assert_eq!(s.build_boat(town), Ok(close));
    assert_eq!(s.world.objects.get(&close), Some(&MapObject::Boat));
    assert_eq!(s.current_player().resources, before - BOAT_COST);
    assert_eq!(s.build_boat(town), Ok(far), "the next goes on other water");
    let before = s.current_player().resources;
    assert!(
        matches!(s.build_boat(town), Err(GameError::Shipyard(_))),
        "no water left"
    );
    assert_eq!(s.current_player().resources, before);
}

#[test]
fn a_boat_must_be_paid_for_and_belong_to_the_player_on_turn() {
    let mut s = game();
    let (town, _) = home(&s);
    let wet = [near(&s, 2, 0)];
    flood(&mut s, &wet);
    s.build(town, &BuildingId::new(SLIP)).expect("builds");
    s.world.players[0].resources = Resources::gold(BOAT_COST.gold);
    assert!(
        matches!(s.build_boat(town), Err(GameError::Shipyard(_))),
        "no timber"
    );
    s.world.players[0].resources = BOAT_COST;
    s.end_turn().expect("ends");
    assert_eq!(s.build_boat(town), Err(GameError::NotYourTurn));
}

#[test]
fn a_boat_is_not_launched_where_nobody_can_board_it() {
    let mut s = game();
    let (town, _) = home(&s);
    // A 3x3 pond: its middle touches no land.
    let middle = near(&s, 3, 0);
    let pond: Vec<Tile> = middle.neighbors().into_iter().chain([middle]).collect();
    flood(&mut s, &pond);
    s.build(town, &BuildingId::new(SLIP)).expect("builds");
    for _ in 0..3 {
        let at = s.build_boat(town).expect("launches");
        assert!(at.neighbors().iter().any(|&n| s.world.map.passable(n)));
    }
}

fn red_hero(s: &GameSession) -> HeroId {
    s.world
        .heroes
        .iter()
        .find(|h| h.owner == PlayerId(0))
        .expect("hero")
        .id
}

#[test]
fn the_road_home_leaves_the_boat_at_sea_and_saves_keep_both() {
    let mut s = game();
    let hero = red_hero(&s);
    let sea: Vec<Tile> = (6..9).map(|dx| near(&s, dx, 6)).collect();
    flood(&mut s, &sea);
    s.world.hero_mut(hero).unwrap().position = sea[1];
    let json = s.save_json().expect("saves");
    let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &json).expect("loads");
    assert!(loaded.world.afloat(hero));

    let spell = SpellId::new("lantern_road");
    let h = s.world.hero_mut(hero).unwrap();
    h.spells = vec![spell.clone()];
    h.focus = 100;
    s.cast_adventure_spell(hero, &spell, None).expect("casts");
    assert!(!s.world.afloat(hero));
    assert_eq!(s.world.objects.get(&sea[1]), Some(&MapObject::Boat));
}

#[test]
fn a_hero_beside_a_boat_can_still_move() {
    let mut s = game();
    let hero = red_hero(&s);
    let at = near(&s, 6, 6);
    let boat = Tile::new(at.x + 1, at.y);
    // An islet one tile across, a boat beside it.
    let around: Vec<Tile> = at.neighbors().to_vec();
    flood(&mut s, &around);
    s.world.hero_mut(hero).unwrap().position = at;
    let h = s.world.hero(hero).unwrap().clone();
    assert!(
        !realm_game::can_still_move(&s.world, &h),
        "nowhere to go without a boat"
    );
    s.world.objects.insert(boat, MapObject::Boat);
    assert!(realm_game::can_still_move(&s.world, &h));
}

#[test]
fn a_hero_lost_at_sea_leaves_the_boat_afloat() {
    let mut s = game();
    let sea = near(&s, 3, 3);
    flood(&mut s, &[sea]);
    let hero = s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).map(|h| h.id).expect("hero");
    s.world.hero_mut(hero).expect("hero").position = sea;
    assert!(s.world.remove_hero(hero).is_some());
    assert_eq!(s.world.objects.get(&sea), Some(&MapObject::Boat));
}
