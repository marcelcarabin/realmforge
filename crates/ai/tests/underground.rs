//! The computer player goes below for what lies there.

use realm_adventure::{MapObject, Terrain};
use realm_ai::play_turn;
use realm_content::Content;
use realm_core::{Controller, PlayerId, ResourceKind, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

const ME: PlayerId = PlayerId(0);

#[test]
fn walks_through_a_deepway_to_claim_a_mine_below() {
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
    // Open ground above and below, with nothing to take but the mine.
    let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
    s.world.map.add_underground();
    let below = h + 1;
    for y in 0..h {
        for x in 0..w {
            s.world.map.set_terrain(Tile::new(x, y), Terrain::Grass);
            s.world
                .map
                .set_terrain(Tile::new(x, y + below), Terrain::CaveFloor);
        }
    }
    let rows = s.world.map.height;
    for i in 0..s.world.visibility.len() {
        s.world.visibility[i] = realm_adventure::Visibility::new(s.world.map.width, rows);
    }
    let home = s
        .towns
        .iter()
        .find(|t| t.owner == Some(ME))
        .expect("home")
        .position;
    s.world
        .objects
        .retain(|&at, o| at == home && matches!(o, MapObject::Town(_)));
    s.world.heroes.retain(|h| h.owner == ME);
    let step = if home.x < w / 2 { 1 } else { -1 };
    let up = Tile::new(home.x + 3 * step, home.y);
    let down = Tile::new(up.x, up.y + below);
    s.world.objects.insert(up, MapObject::Deepway { to: down });
    s.world.objects.insert(down, MapObject::Deepway { to: up });
    let mine = Tile::new(down.x + 4 * step, down.y);
    s.world.objects.insert(
        mine,
        MapObject::Mine {
            kind: ResourceKind::Gold,
            owner: None,
        },
    );
    for _ in 0..6 {
        play_turn(&mut s);
        while s.world.current_player != ME {
            s.end_turn().expect("ends");
        }
        if matches!(
            s.world.objects.get(&mine),
            Some(MapObject::Mine {
                owner: Some(ME),
                ..
            })
        ) {
            return;
        }
    }
    panic!("the mine below was never claimed: {:?}", s.world.heroes);
}
