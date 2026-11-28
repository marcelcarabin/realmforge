//! Generated maps, checked with the real creature stats: reachable and fair for every seat.

use realm_adventure::MapObject;
use realm_content::Content;
use realm_core::{Controller, ResourceKind, Tile};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};
use std::collections::{HashSet, VecDeque};

/// Maps checked for every size and player count.
const SEEDS: u64 = 25;
const TABLES: [(MapSize, usize); 8] = [
    (MapSize::Small, 2),
    (MapSize::Small, 3),
    (MapSize::Small, 4),
    (MapSize::Medium, 2),
    (MapSize::Medium, 3),
    (MapSize::Medium, 4),
    (MapSize::Large, 2),
    (MapSize::Large, 4),
];

fn each_map(mut check: impl FnMut(&GameSession, usize, &str)) {
    let content = Content::load_embedded().expect("content");
    for (size, players) in TABLES {
        let seeds = if size == MapSize::Large { 5 } else { SEEDS };
        for seed in 0..seeds {
            let setup = NewGame { water: Default::default(), underground: None,
                players: (0..players)
                    .map(|i| PlayerSetup {
                        name: format!("P{i}"),
                        faction: content.factions[i % content.factions.len()].id.clone(),
                        controller: Controller::Computer,
                    })
                    .collect(),
                size,
                seed,
                difficulty: Default::default(),
                goal: Default::default(),
            };
            let s = GameSession::new_game(content.clone(), &setup).expect("starts");
            check(&s, players, &format!("{size:?} {players}p seed {seed}"));
        }
    }
}

fn distance(a: Tile, b: Tile) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// The player whose town is closest to `at`.
fn sector(s: &GameSession, at: Tile) -> usize {
    (0..s.towns.len())
        .min_by_key(|&i| distance(at, s.towns[i].position))
        .expect("towns")
}

fn guard_strength(s: &GameSession, at: Tile) -> Option<u64> {
    let MapObject::Guard { unit, count } = s.world.objects.get(&at)? else {
        return None;
    };
    let u = s.content.unit(unit)?;
    Some(u64::from(*count) * u64::try_from(u.hit_points * (u.attack + u.defense)).ok()?)
}

/// Tiles a hero can get to from the first start, beating guards, with a boat wherever one
/// is wanted if `sailing`, and through the Deepways if `delving`.
fn open_ground(s: &GameSession, sailing: bool, delving: bool) -> HashSet<Tile> {
    let start = s.world.heroes[0].position;
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for n in at.neighbors() {
            let open = match s.world.objects.get(&n) {
                None | Some(MapObject::Guard { .. }) => true,
                Some(MapObject::Boat) => sailing,
                // Walking onto one mouth brings a hero out at the other.
                Some(MapObject::Deepway { to }) => {
                    if delving && seen.insert(*to) {
                        queue.push_back(*to);
                    }
                    false
                }
                Some(_) => false,
            };
            let ground = s.world.map.passable(n) || (sailing && s.world.map.is_water(n));
            if open && ground && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    seen
}

/// Whether a hero on foot can walk up to `at`; what lies on islands cannot.
fn ashore(land: &HashSet<Tile>, at: Tile) -> bool {
    at.neighbors().iter().any(|n| land.contains(n))
}

#[test]
fn every_town_and_object_can_be_reached() {
    each_map(|s, _, map| {
        // Guards can be beaten, anything else can only be walked or sailed up to.
        let seen = open_ground(s, true, true);
        let land = open_ground(s, false, false);
        for (&at, object) in &s.world.objects {
            assert!(
                at.neighbors().iter().any(|n| seen.contains(n)),
                "{map}: {object:?} at {at:?} is cut off"
            );
        }
        for h in &s.world.heroes {
            assert!(land.contains(&h.position), "{map}: a start is cut off");
        }
    });
}

#[test]
fn no_guard_is_out_of_all_proportion() {
    // The starting army is worth about 1200 and a few weeks' recruits well over 10000.
    each_map(|s, _, map| {
        for &at in s.world.objects.keys() {
            if let Some(strength) = guard_strength(s, at) {
                assert!(
                    strength <= 12_000,
                    "{map}: guard at {at:?} has strength {strength}"
                );
            }
        }
    });
}

#[test]
fn every_seat_gets_the_same_guarded_riches() {
    each_map(|s, players, map| {
        let mut gold = vec![0usize; players];
        let mut rare = vec![0usize; players];
        let mut guarding = vec![0u64; players];
        let land = open_ground(s, false, false);
        // Islands are prizes for whoever sails there, and the underground for whoever
        // delves.
        for (&at, object) in s.world.objects.iter().filter(|(&at, _)| ashore(&land, at)) {
            let MapObject::Mine { kind, .. } = object else {
                continue;
            };
            match kind {
                ResourceKind::Timber | ResourceKind::Stone => continue,
                ResourceKind::Gold => gold[sector(s, at)] += 1,
                _ => rare[sector(s, at)] += 1,
            }
            guarding[sector(s, at)] += at
                .neighbors()
                .iter()
                .filter_map(|&n| guard_strength(s, n))
                .max()
                .expect("rare and gold mines are guarded");
        }
        assert!(
            gold.iter().all(|&n| n == gold[0] && n > 0),
            "{map}: gold {gold:?}"
        );
        assert!(
            rare.iter().all(|&n| n == rare[0] && n > 0),
            "{map}: rare {rare:?}"
        );
        let (least, most) = (
            *guarding.iter().min().expect("seats"),
            *guarding.iter().max().expect("seats"),
        );
        assert!(most * 2 <= least * 3, "{map}: mine guards {guarding:?}");
    });
}

#[test]
fn every_town_starts_with_the_same_mines_and_piles_close_by() {
    each_map(|s, _, map| {
        let land = open_ground(s, false, false);
        let near: Vec<Vec<String>> = s
            .towns
            .iter()
            .map(|town| {
                let mut found: Vec<String> = s
                    .world
                    .objects
                    .iter()
                    .filter(|(&at, _)| {
                        distance(at, town.position) <= 8
                            && sector(s, at) == town.id.0 as usize
                            && ashore(&land, at)
                    })
                    .filter_map(|(_, o)| match o {
                        MapObject::Mine { kind, .. }
                            if matches!(kind, ResourceKind::Timber | ResourceKind::Stone) =>
                        {
                            Some(format!("{kind:?} mine"))
                        }
                        MapObject::Pile { kind, amount } => Some(format!("{amount} {kind:?}")),
                        _ => None,
                    })
                    .collect();
                found.sort();
                found
            })
            .collect();
        assert!(near.iter().all(|n| n == &near[0]), "{map}: {near:?}");
    });
}
