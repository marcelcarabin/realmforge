//! The underground: caverns joined by tunnels under the finished surface, reached through
//! two to four Deepways.
//!
//! Each Deepway joins a spot on the surface to the same spot below. Everything is carved as
//! one connected warren, and every object laid in it is checked to leave the rest in reach.
//! It holds rare and gold mines, treasure and relics behind guards stronger than those met
//! on the open ground.

use super::super::terrain::{chebyshev, square};
use super::{Builder, Watch, FAR_FROM_TOWNS, RELIC_WATCH};
use crate::map::{Terrain, UNDERGROUND};
use crate::object::{AttributeKind, MapObject};
use rand::seq::SliceRandom;
use rand::Rng;
use realm_core::{ArtifactId, ResourceKind, Tile};
use std::collections::HashSet;

/// Tiles of rock always left around the edge of the underground.
const RIM: i32 = 2;
/// No guard stands nearer than this to a Deepway's mouth, so that coming through is safe.
const GUARD_FROM_MOUTHS: i32 = 3;
/// Tries at finding a spot that seals nothing off.
const TRIES: usize = 40;

const DEEP_RARE_WATCH: Watch = Watch {
    ranks: 2..=4,
    weight: 90..=130,
};
const DEEP_GOLD_WATCH: Watch = Watch {
    ranks: 3..=4,
    weight: 140..=190,
};
/// Guards over loose treasure below.
const DEEP_WATCH: Watch = Watch {
    ranks: 1..=4,
    weight: 55..=120,
};

impl Builder<'_> {
    /// Adds the underground to a finished surface. `None` if it cannot be done to this one.
    pub(super) fn underground(&mut self, relics: &[(ArtifactId, u8)]) -> Option<()> {
        let area = (self.map.width * self.map.height) as usize;
        let mouths = self.surface_mouths(area)?;
        // The mouths take up ground: the surface must still hang together.
        if !self.playable() {
            return None;
        }
        self.map.add_underground();
        let below: Vec<Tile> = mouths
            .iter()
            .map(|&at| self.map.on_layer(at, UNDERGROUND))
            .collect();
        for (&up, &down) in mouths.iter().zip(&below) {
            self.objects.insert(up, MapObject::Deepway { to: down });
            self.objects.insert(down, MapObject::Deepway { to: up });
        }
        let floor = self.carve(area, &mouths);
        self.furnish(area, &floor, &below, relics)?;
        self.warren_open(&below).then_some(())
    }

    /// Spots for the Deepways on the open surface, well apart and away from every town.
    /// Placeholders are left on them; at least two must fit.
    fn surface_mouths(&mut self, area: usize) -> Option<Vec<Tile>> {
        let wanted = (area / 2600 + self.rng.gen_range(0..=1)).clamp(2, 4);
        let mainland = self.flood(*self.starts.first()?, false);
        let (w, h) = (self.map.width as i32, self.map.height as i32);
        let spread = w.min(h) / 3;
        let mut mouths: Vec<Tile> = Vec::new();
        for _ in 0..wanted {
            let found = [(spread, FAR_FROM_TOWNS), (spread / 2, FAR_FROM_TOWNS - 2)]
                .into_iter()
                .find_map(|(apart, far)| {
                    let taken = mouths.clone();
                    let mainland = &mainland;
                    self.pick(|b, at| {
                        (RIM + 2..w - RIM - 2).contains(&at.x)
                            && (RIM + 2..h - RIM - 2).contains(&at.y)
                            && b.town_distance(at) >= far
                            && mainland.contains(&at)
                            && at.neighbors().iter().all(|&n| b.map.passable(n))
                            && taken.iter().all(|&m| chebyshev(at, m) >= apart)
                    })
                });
            let Some(at) = found else { break };
            self.objects.insert(at, MapObject::Deepway { to: at });
            mouths.push(at);
        }
        (mouths.len() >= 2).then_some(mouths)
    }

    /// Carves caverns round each mouth and in between, joins them all with tunnels, and
    /// grows fungus in patches. Returns the open tiles of the underground.
    fn carve(&mut self, area: usize, mouths: &[Tile]) -> Vec<Tile> {
        let (w, h) = (self.map.width as i32, self.map.floor_height() as i32);
        let inside = |t: Tile| (RIM..w - RIM).contains(&t.x) && (RIM..h - RIM).contains(&t.y);
        // Spots are within the layer until written to the map.
        let mut caverns: Vec<(Tile, i32)> = mouths.iter().map(|&m| (m, 3)).collect();
        let wanted = mouths.len() + area / 340;
        for _ in 0..wanted * 20 {
            if caverns.len() >= wanted {
                break;
            }
            let at = Tile::new(
                self.rng.gen_range(RIM + 2..w - RIM - 2),
                self.rng.gen_range(RIM + 2..h - RIM - 2),
            );
            let radius = self.rng.gen_range(2..=4);
            if caverns
                .iter()
                .all(|&(c, r)| chebyshev(at, c) >= r + radius + 2)
            {
                caverns.push((at, radius));
            }
        }

        let mut open: HashSet<Tile> = HashSet::new();
        for &(center, radius) in &caverns {
            for at in square(center, radius) {
                let (dx, dy) = (at.x - center.x, at.y - center.y);
                let ragged = radius * radius + self.rng.gen_range(0..=radius);
                if inside(at) && (dx * dx + dy * dy <= ragged || chebyshev(at, center) <= 1) {
                    open.insert(at);
                }
            }
        }

        // A tree joining every cavern to its nearest neighbour already joined...
        let mut joined = vec![0];
        let mut links: Vec<(usize, usize)> = Vec::new();
        while joined.len() < caverns.len() {
            let nearest = (0..caverns.len())
                .filter(|i| !joined.contains(i))
                .flat_map(|i| joined.iter().map(move |&j| (j, i)))
                .min_by_key(|&(a, b)| spread(caverns[a].0, caverns[b].0));
            let Some((from, to)) = nearest else { break };
            links.push((from, to));
            joined.push(to);
        }
        // ...and a few more ways round, so that one guard cannot close the whole warren.
        for _ in 0..caverns.len() / 3 {
            let a = self.rng.gen_range(0..caverns.len());
            let next = (0..caverns.len())
                .filter(|&b| b != a && !links.contains(&(a, b)) && !links.contains(&(b, a)))
                .min_by_key(|&b| spread(caverns[a].0, caverns[b].0));
            if let Some(b) = next {
                links.push((a, b));
            }
        }
        for (a, b) in links {
            self.tunnel(&mut open, caverns[a].0, caverns[b].0, inside);
        }

        let mut floor: Vec<Tile> = open.into_iter().collect();
        floor.sort_unstable();
        for &at in &floor {
            let there = self.map.on_layer(at, UNDERGROUND);
            self.map.set_terrain(there, Terrain::CaveFloor);
        }
        for _ in 0..area / 260 {
            let Some(&center) = floor.choose(self.rng) else {
                break;
            };
            let radius: i32 = self.rng.gen_range(1..=3);
            for at in square(center, radius) {
                let (dx, dy) = (at.x - center.x, at.y - center.y);
                let there = self.map.on_layer(at, UNDERGROUND);
                if dx * dx + dy * dy <= radius * radius
                    && inside(at)
                    && self.map.terrain(there) == Some(Terrain::CaveFloor)
                    && self.rng.gen_bool(0.75)
                {
                    self.map.set_terrain(there, Terrain::Fungus);
                }
            }
        }
        floor
            .into_iter()
            .map(|at| self.map.on_layer(at, UNDERGROUND))
            .collect()
    }

    /// A winding passage from `from` to `to`, mostly two tiles wide.
    fn tunnel(
        &mut self,
        open: &mut HashSet<Tile>,
        from: Tile,
        to: Tile,
        inside: impl Fn(Tile) -> bool,
    ) {
        let mut at = from;
        // Wandering is given up after a while, so the way always arrives.
        let patience = 4 * spread(from, to) + 20;
        for step in 0.. {
            if at == to {
                break;
            }
            let (dx, dy) = ((to.x - at.x).signum(), (to.y - at.y).signum());
            let next = if step < patience && self.rng.gen_bool(0.3) {
                at.neighbors()[self.rng.gen_range(0..8)]
            } else {
                Tile::new(at.x + dx, at.y + dy)
            };
            if !inside(next) {
                continue;
            }
            at = next;
            open.insert(at);
            // Widened across the way it is heading.
            let beside = if (to.x - at.x).abs() >= (to.y - at.y).abs() {
                Tile::new(at.x, at.y + 1)
            } else {
                Tile::new(at.x + 1, at.y)
            };
            if inside(beside) && self.rng.gen_bool(0.75) {
                open.insert(beside);
            }
        }
    }

    /// Whether every Deepway below, and everything else down there, can be walked up to
    /// from the first mouth, guards being beatable.
    fn warren_open(&self, below: &[Tile]) -> bool {
        let Some(&first) = below.first() else {
            return false;
        };
        // [`Builder::flood`] on a flat grid: this runs after every object laid.
        let blocked: HashSet<Tile> = self
            .objects
            .iter()
            .filter(|(_, o)| !matches!(o, MapObject::Guard { .. }))
            .map(|(&at, _)| at)
            .collect();
        let mut reach = vec![false; self.map.tiles.len()];
        let mut queue = vec![first];
        if let Some(i) = self.map.index(first) {
            reach[i] = true;
        }
        while let Some(at) = queue.pop() {
            for n in at.neighbors() {
                let Some(i) = self.map.index(n) else { continue };
                if !reach[i] && self.map.passable(n) && !blocked.contains(&n) {
                    reach[i] = true;
                    queue.push(n);
                }
            }
        }
        let reached = |n: &Tile| self.map.index(*n).is_some_and(|i| reach[i]);
        self.objects
            .keys()
            .filter(|&&at| self.map.layer_of(at) == UNDERGROUND)
            .all(|&at| at == first || at.neighbors().iter().any(reached))
    }

    /// Lays `object` on an open cavern spot that seals nothing off, behind a guard from
    /// `watch` if one is given. `None` if no spot would do.
    fn bury(
        &mut self,
        floor: &[Tile],
        below: &[Tile],
        object: MapObject,
        watch: Option<&Watch>,
    ) -> Option<Tile> {
        let clear =
            |b: &Builder, at: Tile, but: Option<Tile>| b.map.passable(at) && !b.crowded(at, but);
        let guardable = |b: &Builder, at: Tile, treasure: Tile| {
            clear(b, at, Some(treasure))
                && below.iter().all(|&m| chebyshev(at, m) >= GUARD_FROM_MOUTHS)
        };
        let spots: Vec<Tile> = floor
            .iter()
            .copied()
            .filter(|&at| {
                clear(self, at, None)
                    && at
                        .neighbors()
                        .iter()
                        .filter(|&&n| self.map.passable(n))
                        .count()
                        >= 5
                    && (watch.is_none() || at.neighbors().iter().any(|&n| guardable(self, n, at)))
            })
            .collect();
        let guard = watch.map(|watch| self.guard_of(watch));
        for _ in 0..TRIES {
            let &at = spots.choose(self.rng)?;
            self.objects.insert(at, object.clone());
            let mut post = None;
            if let Some(guard) = &guard {
                let beside: Vec<Tile> = at
                    .neighbors()
                    .into_iter()
                    .filter(|&n| guardable(self, n, at))
                    .collect();
                post = beside.choose(self.rng).copied();
                if let Some(post) = post {
                    self.objects.insert(post, guard.clone());
                }
            }
            if (guard.is_none() || post.is_some()) && self.warren_open(below) {
                return Some(at);
            }
            self.objects.remove(&at);
            if let Some(post) = post {
                self.objects.remove(&post);
            }
        }
        None
    }

    /// The warren's contents. Fails unless every rare mine and a gold mine fit.
    fn furnish(
        &mut self,
        area: usize,
        floor: &[Tile],
        below: &[Tile],
        relics: &[(ArtifactId, u8)],
    ) -> Option<()> {
        use ResourceKind::*;
        const RARE: [ResourceKind; 3] = [Aether, Glimmer, Brimsalt];
        let mine = |kind| MapObject::Mine { kind, owner: None };
        for i in 0..(area / 1000).clamp(3, 9) {
            let placed = self.bury(floor, below, mine(RARE[i % 3]), Some(&DEEP_RARE_WATCH));
            if i < RARE.len() {
                placed?;
            }
        }
        for i in 0..1 + area / 5000 {
            let placed = self.bury(floor, below, mine(Gold), Some(&DEEP_GOLD_WATCH));
            if i == 0 {
                placed?;
            }
        }

        // Relics not already lying somewhere above.
        let laid: HashSet<ArtifactId> = self
            .objects
            .values()
            .filter_map(|o| match o {
                MapObject::Relic { artifact } => Some(artifact.clone()),
                _ => None,
            })
            .collect();
        let mut fine: Vec<&(ArtifactId, u8)> = relics
            .iter()
            .filter(|(id, rarity)| *rarity >= 2 && !laid.contains(id))
            .collect();
        for _ in 0..1 + area / 5000 {
            if fine.is_empty() {
                break;
            }
            let (artifact, rarity) = fine.swap_remove(self.rng.gen_range(0..fine.len())).clone();
            let watch = &RELIC_WATCH[usize::from(rarity.clamp(1, 3)) - 1];
            self.bury(floor, below, MapObject::Relic { artifact }, Some(watch));
        }

        for _ in 0..area / 600 {
            let gold = 250 * self.rng.gen_range(4..=8);
            let watch = self.rng.gen_bool(0.6).then_some(&DEEP_WATCH);
            self.bury(floor, below, MapObject::Chest { gold }, watch);
        }
        for _ in 0..area / 320 {
            let kind = [Gold, Aether, Glimmer, Brimsalt, Stone][self.rng.gen_range(0..5)];
            let pile = self.new_pile(kind);
            let watch = self.rng.gen_bool(0.25).then_some(&DEEP_WATCH);
            self.bury(floor, below, pile, watch);
        }
        self.bury(
            floor,
            below,
            MapObject::Wellspring { drawn: Vec::new() },
            None,
        );
        let attribute = [AttributeKind::Arcana, AttributeKind::Lore][self.rng.gen_range(0..2)];
        let shrine = MapObject::Shrine {
            attribute,
            amount: 1,
        };
        self.bury(floor, below, shrine, Some(&DEEP_WATCH));
        Some(())
    }
}

/// How far apart two caverns are for the tunnels between them.
fn spread(a: Tile, b: Tile) -> i32 {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    // Whole numbers, so that every machine digs the same warren.
    (dx.abs() + dy.abs()).max(chebyshev(a, b))
}
