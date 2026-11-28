//! Heroes seen walking: the rules move a hero all at once, and this plays the walk back on
//! the map, tile by tile, before the player may act again.

use realm_core::{HeroId, Tile};
use realm_game::Walk;
use std::collections::VecDeque;

/// Where to draw a hero while walks are played back: between `from` and `to`, `share` of
/// the way along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub from: Tile,
    pub to: Tile,
    pub share: f32,
}

impl Shown {
    /// The tile the hero counts as standing on: the one it is nearer.
    pub fn tile(self) -> Tile {
        if self.share < 0.5 {
            self.from
        } else {
            self.to
        }
    }
}

/// Walks waiting to be shown, oldest first, and how far the first has got.
#[derive(Default)]
pub struct Replay {
    queue: VecDeque<(Walk, f32)>,
    /// Steps of the first walk already taken, plus the share of the next.
    progress: f32,
}

/// Two tiles that are not neighbours: the hero jumped (a portal or a Deepway) and is not seen between.
fn jump(from: Tile, to: Tile) -> bool {
    (from.x - to.x).abs() > 1 || (from.y - to.y).abs() > 1
}

impl Replay {
    /// Queues `walk`, each step taking `step_seconds`.
    pub fn push(&mut self, walk: Walk, step_seconds: f32) {
        if walk.tiles.len() >= 2 {
            self.queue.push_back((walk, step_seconds.max(0.001)));
        }
    }

    pub fn active(&self) -> bool {
        !self.queue.is_empty()
    }

    /// The walk being played.
    pub fn current(&self) -> Option<&Walk> {
        self.queue.front().map(|(w, _)| w)
    }

    /// Shows every queued walk as finished.
    pub fn finish(&mut self) {
        self.queue.clear();
        self.progress = 0.0;
    }

    /// Plays on by `seconds`. Returns true when a new walk began meanwhile.
    pub fn update(&mut self, mut seconds: f32) -> bool {
        let mut began = false;
        while let Some((walk, step)) = self.queue.front() {
            let steps = (walk.tiles.len() - 1) as f32;
            let at = self.progress.floor() as usize;
            // A jump takes no time.
            if at < walk.tiles.len() - 1 && jump(walk.tiles[at], walk.tiles[at + 1]) {
                self.progress = at as f32 + 1.0;
                continue;
            }
            let wanted = steps - self.progress;
            let can = seconds / step;
            if can < wanted {
                self.progress += can;
                return began;
            }
            seconds -= wanted * step;
            self.queue.pop_front();
            self.progress = 0.0;
            began |= self.active();
            if seconds <= 0.0 {
                return began;
            }
        }
        began
    }

    /// Where `hero` is drawn: along the walk being played, or at the start of a later one;
    /// `None` when it has no walk waiting and stands where the rules put it.
    pub fn shown(&self, hero: HeroId) -> Option<Shown> {
        let (first, rest) = {
            let mut walks = self.queue.iter().map(|(w, _)| w);
            (walks.next()?, walks)
        };
        if first.hero == hero {
            let last = first.tiles.len() - 1;
            let at = (self.progress.floor() as usize).min(last);
            let next = (at + 1).min(last);
            let share = if jump(first.tiles[at], first.tiles[next]) { 0.0 } else { self.progress - at as f32 };
            return Some(Shown { from: first.tiles[at], to: first.tiles[next], share });
        }
        rest.into_iter()
            .find(|w| w.hero == hero)
            .map(|w| Shown { from: w.tiles[0], to: w.tiles[0], share: 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::PlayerId;

    fn walk(hero: u32, tiles: &[(i32, i32)]) -> Walk {
        Walk { hero: HeroId(hero), owner: PlayerId(0), tiles: tiles.iter().map(|&(x, y)| Tile::new(x, y)).collect() }
    }

    #[test]
    fn a_walk_moves_a_step_per_step_time() {
        let mut r = Replay::default();
        r.push(walk(1, &[(0, 0), (1, 0), (2, 0)]), 0.1);
        assert_eq!(r.shown(HeroId(1)), Some(Shown { from: Tile::new(0, 0), to: Tile::new(1, 0), share: 0.0 }));
        r.update(0.15);
        let s = r.shown(HeroId(1)).unwrap();
        assert_eq!((s.from, s.to), (Tile::new(1, 0), Tile::new(2, 0)));
        assert!((s.share - 0.5).abs() < 1e-4);
        r.update(0.1);
        assert!(!r.active());
        assert_eq!(r.shown(HeroId(1)), None);
    }

    #[test]
    fn later_walks_wait_at_their_start() {
        let mut r = Replay::default();
        r.push(walk(1, &[(0, 0), (1, 0)]), 0.1);
        r.push(walk(2, &[(5, 5), (5, 6)]), 0.1);
        assert_eq!(r.shown(HeroId(2)).unwrap().tile(), Tile::new(5, 5));
        assert!(r.update(0.12), "the second walk began");
        assert_eq!(r.current().unwrap().hero, HeroId(2));
        r.update(1.0);
        assert!(!r.active());
    }

    #[test]
    fn a_jump_takes_no_time_and_finish_clears() {
        let mut r = Replay::default();
        r.push(walk(1, &[(0, 0), (9, 9), (9, 10)]), 0.1);
        r.update(0.05);
        let s = r.shown(HeroId(1)).unwrap();
        assert_eq!(s.from, Tile::new(9, 9));
        r.finish();
        assert!(!r.active());
    }

    #[test]
    fn standing_still_is_not_queued() {
        let mut r = Replay::default();
        r.push(walk(1, &[(0, 0)]), 0.1);
        assert!(!r.active());
    }
}
