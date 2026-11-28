//! The underground in a running game: new maps, walks below, map spells and saves.

use realm_adventure::{path, MapObject, Terrain, SURFACE, UNDERGROUND};
use realm_content::Content;
use realm_core::{Controller, HeroId, PlayerId, SpellId, Tile};
use realm_game::{GameSession, Goal, MapCast, MapSize, NewGame, PlayerSetup};

const ME: PlayerId = PlayerId(0);

fn game(size: MapSize, goal: Goal) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup { name: f.name.clone(), faction: f.id.clone(), controller: Controller::Human })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None, players, size, seed: 5, difficulty: Default::default(), goal };
    GameSession::new_game(content, &setup).expect("starts")
}

/// A surface mouth and its far one.
fn deepway(s: &GameSession) -> (Tile, Tile) {
    let mut found: Vec<(Tile, Tile)> = s
        .world
        .objects
        .iter()
        .filter_map(|(&at, o)| match o {
            MapObject::Deepway { to } if s.world.map.layer_of(at) == SURFACE => Some((at, *to)),
            _ => None,
        })
        .collect();
    found.sort_unstable();
    found[0]
}

/// The first hero set down beside the surface mouth, with the guards cleared away.
fn at_the_mouth(s: &mut GameSession) -> (HeroId, Tile, Tile) {
    s.world.objects.retain(|_, o| !matches!(o, MapObject::Guard { .. }));
    let (up, down) = deepway(s);
    let beside = up
        .neighbors()
        .into_iter()
        .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
        .expect("open ground by the mouth");
    let hero = s.world.heroes.iter().find(|h| h.owner == ME).map(|h| h.id).expect("hero");
    s.world.hero_mut(hero).expect("hero").position = beside;
    (hero, up, down)
}

#[test]
fn medium_and_large_maps_have_an_underground_and_small_ones_do_not() {
    assert_eq!(game(MapSize::Small, Goal::Conquest).world.map.layers(), 1);
    for size in [MapSize::Medium, MapSize::Large] {
        let s = game(size, Goal::Conquest);
        assert_eq!(s.world.map.layers(), 2, "{size:?}");
        assert_eq!(s.world.map.floor_height(), size.tiles());
        assert!(s.towns.iter().all(|t| s.world.map.layer_of(t.position) == SURFACE));
    }
}

#[test]
fn the_capital_is_raised_on_the_surface_near_the_middle() {
    let s = game(MapSize::Medium, Goal::HoldCapital);
    let capital = s.capital().and_then(|id| s.town(id)).expect("capital").position;
    assert_eq!(s.world.map.layer_of(capital), SURFACE);
    assert!((capital.y - 36).abs() < 20, "{capital:?}");
}

#[test]
fn a_walk_through_a_deepway_is_recorded_with_its_jump_and_saves_round_trip() {
    let mut s = game(MapSize::Medium, Goal::Conquest);
    let (hero, up, down) = at_the_mouth(&mut s);
    s.walks.clear();
    s.move_hero(hero, up).expect("goes below");
    assert_eq!(s.world.hero(hero).expect("hero").position, down);
    assert!(s.walks.last().expect("walk").tiles.windows(2).any(|w| w == [up, down]));
    assert!(s.world.visible(ME, down));
    assert_eq!(s.can_undo(), None, "a walk below cannot be taken back");

    let json = s.save_json().expect("save");
    let loaded = GameSession::load_json(Content::load_embedded().expect("content"), &json).expect("load");
    assert_eq!(loaded.world, s.world);
    assert_eq!(loaded.world.map.layers(), 2);
    assert!(loaded.world.visible(ME, down));
}

#[test]
fn a_save_from_before_the_underground_loads_as_one_layer() {
    let s = game(MapSize::Small, Goal::Conquest);
    let mut json: serde_json::Value = serde_json::from_str(&s.save_json().expect("save")).expect("json");
    json["world"]["map"].as_object_mut().expect("map").remove("floor_rows");
    let loaded = GameSession::load_json(Content::load_embedded().expect("content"), &json.to_string()).expect("load");
    assert_eq!(loaded.world.map.layers(), 1);
    assert_eq!(loaded.world, s.world);
}

#[test]
fn map_spells_work_below_and_do_not_reach_through_the_rock() {
    let mut s = game(MapSize::Medium, Goal::Conquest);
    let (hero, up, down) = at_the_mouth(&mut s);
    s.move_hero(hero, up).expect("goes below");
    {
        let h = s.world.hero_mut(hero).expect("hero");
        h.spells = ["kestrel_eye", "lantern_road"].map(SpellId::new).to_vec();
        h.spells.extend(s.content.spells.iter().filter(|x| x.on_map()).map(|x| x.id.clone()));
        h.focus = 1000;
    }
    let surface_before = explored(&s, SURFACE);
    let far_sight = s.content.spells.iter().find(|x| matches!(x.map_effect(), Some(realm_core::MapEffect::FarSight { .. })));
    let far_sight = far_sight.expect("far sight").id.clone();
    let cast = s.cast_adventure_spell(hero, &far_sight, None).expect("casts");
    assert!(matches!(cast, MapCast::Revealed { tiles } if tiles > 0));
    assert_eq!(explored(&s, SURFACE), surface_before);

    // A treasure just overhead is not sensed.
    let sense = s.content.spells.iter().find(|x| matches!(x.map_effect(), Some(realm_core::MapEffect::TreasureSense { .. })));
    let sense = sense.expect("treasure sense").id.clone();
    s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_) | MapObject::Deepway { .. }));
    let overhead = s.world.map.on_layer(s.world.map.local(down), SURFACE);
    s.world.objects.insert(Tile::new(overhead.x + 1, overhead.y), MapObject::Chest { gold: 500 });
    assert_eq!(s.cast_adventure_spell(hero, &sense, None).expect("casts"), MapCast::Treasures { found: 0 });

    // The road home leads up to a town.
    assert!(!s.homeward_towns(hero).is_empty());
    let home = s.content.spells.iter().find(|x| matches!(x.map_effect(), Some(realm_core::MapEffect::Homeward { .. })));
    let home = home.expect("homeward").id.clone();
    s.cast_adventure_spell(hero, &home, None).expect("goes home");
    assert_eq!(s.world.map.layer_of(s.world.hero(hero).expect("hero").position), SURFACE);
}

fn explored(s: &GameSession, layer: u8) -> usize {
    let w = s.world.map.width as i32;
    s.world
        .map
        .layer_rows(layer)
        .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
        .filter(|&t| s.world.visible(ME, t))
        .count()
}

#[test]
fn heroes_can_path_from_town_to_deep_in_the_underground() {
    let s = {
        let mut s = game(MapSize::Large, Goal::Conquest);
        s.world.objects.retain(|_, o| matches!(o, MapObject::Town(_) | MapObject::Deepway { .. }));
        s
    };
    let hero = s.world.heroes[0].clone();
    let w = s.world.map.width as i32;
    let far = s
        .world
        .map
        .layer_rows(UNDERGROUND)
        .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
        .filter(|&t| matches!(s.world.map.terrain(t), Some(Terrain::CaveFloor | Terrain::Fungus)))
        .filter(|t| !s.world.objects.contains_key(t))
        .collect::<Vec<_>>();
    assert!(far.len() > 500);
    for &to in far.iter().step_by(97) {
        assert!(path(&s.world, hero.position, to, hero.id).is_some(), "{to:?}");
    }
}
