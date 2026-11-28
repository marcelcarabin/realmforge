//! The computer player goes to sea for what lies across the water.

use realm_adventure::{MapObject, Terrain};
use realm_ai::play_turn;
use realm_content::Content;
use realm_core::{Controller, PlayerId, ResourceKind, Resources, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

const ME: PlayerId = PlayerId(0);

/// Open grass with nothing on it but player 0's town and, `lake` permitting, a gold mine on
/// an island in a lake whose shore is two tiles from the town.
fn world_with_an_island_mine() -> (GameSession, Tile) {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup {
            name: f.name.clone(),
            faction: f.id.clone(),
            controller: Controller::Computer,
        })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None,
        players,
        size: MapSize::Small,
        seed: 11,
        difficulty: Default::default(),
        goal: Default::default(),
    };
    let mut s = GameSession::new_game(content, &setup).expect("starts");
    let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
    for y in 0..h {
        for x in 0..w {
            let at = Tile::new(x, y);
            s.world.map.set_terrain(at, Terrain::Grass);
            s.world.map.set_road(at, false);
        }
    }
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .expect("home")
        .position;
    let (dx, dy) = (w / 2 - town.x, h / 2 - town.y);
    // Six tiles towards the middle, along whichever way is longer.
    let island = if dx.abs() >= dy.abs() {
        Tile::new(town.x + 6 * dx.signum(), town.y)
    } else {
        Tile::new(town.x, town.y + 6 * dy.signum())
    };
    for y in 0..h {
        for x in 0..w {
            let ring = (x - island.x).abs().max((y - island.y).abs());
            if (2..=4).contains(&ring) {
                s.world.map.set_terrain(Tile::new(x, y), Terrain::Water);
            }
        }
    }
    let own = s
        .world
        .objects
        .iter()
        .find(|(&at, _)| at == town)
        .map(|(_, o)| o.clone())
        .expect("town object");
    s.world.objects.clear();
    s.world.objects.insert(town, own);
    s.world.objects.insert(
        island,
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: None,
        },
    );
    s.world.heroes.retain(|h| h.owner == ME);
    for h in &mut s.world.heroes {
        if (h.position.x - island.x)
            .abs()
            .max((h.position.y - island.y).abs())
            <= 4
        {
            h.position = town;
        }
    }
    s.world.players[0].resources = Resources {
        gold: 20_000,
        timber: 60,
        stone: 60,
        aether: 10,
        glimmer: 10,
        brimsalt: 10,
    };
    s.world.date.day = 12;
    (s, island)
}

#[test]
fn builds_a_shipyard_and_a_boat_and_takes_the_island_mine() {
    let (mut s, island) = world_with_an_island_mine();
    let claimed = |s: &GameSession| {
        matches!(
            s.world.objects.get(&island),
            Some(MapObject::Mine {
                owner: Some(ME),
                ..
            })
        )
    };
    for _ in 0..12 {
        play_turn(&mut s);
        if claimed(&s) {
            break;
        }
        // The empty second seat only passes.
        while s.world.current_player != ME {
            s.end_turn().expect("ends");
        }
    }
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .expect("home")
        .id;
    assert!(s.has_shipyard(town), "no shipyard: {:?}", s.log);
    assert!(claimed(&s), "the mine is still unclaimed: {:?}", s.log);
}

#[test]
fn builds_no_shipyard_when_nothing_lies_across_the_water() {
    let (mut s, island) = world_with_an_island_mine();
    s.world.objects.remove(&island);
    for _ in 0..8 {
        play_turn(&mut s);
        while s.world.current_player != ME {
            s.end_turn().expect("ends");
        }
    }
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .expect("home")
        .id;
    assert!(!s.has_shipyard(town));
    assert!(!s.world.objects.values().any(|o| *o == MapObject::Boat));
}

#[test]
fn builds_no_shipyard_for_an_island_it_could_not_take() {
    let (mut s, island) = world_with_an_island_mine();
    let unit = s
        .content
        .units
        .iter()
        .max_by_key(|u| u.tier)
        .expect("units")
        .id
        .clone();
    let beside = Tile::new(island.x + 1, island.y);
    s.world
        .objects
        .insert(beside, MapObject::Guard { unit, count: 500 });
    for _ in 0..8 {
        play_turn(&mut s);
        while s.world.current_player != ME {
            s.end_turn().expect("ends");
        }
    }
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .expect("home")
        .id;
    assert!(!s.has_shipyard(town), "{:?}", s.log);
}

#[test]
fn leaves_the_sea_alone_while_there_is_plenty_to_do_ashore() {
    let (mut s, _) = world_with_an_island_mine();
    let town = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .map(|t| (t.id, t.position))
        .expect("home");
    // A mine two days' march off, away from the lake.
    let far = |from: i32| if from < 18 { from + 22 } else { from - 22 };
    let ashore = Tile::new(far(town.1.x), town.1.y);
    s.world.objects.insert(
        ashore,
        MapObject::Mine {
            kind: ResourceKind::Stone,
            owner: None,
        },
    );
    play_turn(&mut s);
    assert!(
        !matches!(
            s.world.objects.get(&ashore),
            Some(MapObject::Mine {
                owner: Some(ME),
                ..
            })
        ),
        "the mine was meant to be out of today's reach"
    );
    assert!(!s.has_shipyard(town.0), "{:?}", s.log);
}
