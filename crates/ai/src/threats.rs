//! Where rival heroes can strike on their next turn.

use crate::strength::{army_strength, behind_fort, town_defense, outmatches};
use realm_adventure::{daily_movement, reachable_today};
use realm_core::{HeroId, PlayerId, Tile, TownId};
use realm_game::GameSession;
use std::collections::HashSet;

/// A foe this strong, in percent of ours, is too dangerous to stand next to: an even fight
/// can go either way, and a human picks the fights it wins.
pub(crate) const DANGER_PERCENT: u64 = 90;

/// A rival hero and every tile it could attack on its next turn.
struct Foe {
    id: HeroId,
    strength: u64,
    reach: HashSet<Tile>,
}

/// The rival heroes of one player, measured at the start of its turn. Foes that have fallen
/// since are ignored; the survivors' strength is not updated, which errs on the safe side.
pub(crate) struct Threats {
    foes: Vec<Foe>,
}

impl Threats {
    /// No rival anywhere near.
    #[cfg(test)]
    pub(crate) fn none() -> Threats {
        Threats { foes: Vec::new() }
    }

    pub(crate) fn new(session: &GameSession, me: PlayerId) -> Threats {
        let mut world = session.world.clone();
        for h in world.heroes.iter_mut().filter(|h| h.owner != me) {
            h.movement = daily_movement(h);
        }
        let foes = world
            .heroes
            .iter()
            .filter(|h| h.owner != me && !h.army.is_empty())
            .map(|h| {
                let mut reach: HashSet<Tile> = reachable_today(&world, h.id).into_keys().collect();
                reach.insert(h.position);
                Foe {
                    id: h.id,
                    strength: army_strength(&session.content, &h.army),
                    reach,
                }
            })
            .collect();
        Threats { foes }
    }

    /// The strongest rival army that could reach `at` next turn, 0 if none.
    pub(crate) fn strongest_reaching(&self, session: &GameSession, at: Tile) -> u64 {
        self.foes
            .iter()
            .filter(|f| session.world.hero(f.id).is_some())
            .filter(|f| f.reach.contains(&at))
            .map(|f| f.strength)
            .max()
            .unwrap_or(0)
    }

    /// Whether a rival at least `percent` as strong as an army of strength `own` standing on
    /// `at` could strike it there next turn.
    pub(crate) fn endangers(
        &self,
        session: &GameSession,
        at: Tile,
        own: u64,
        percent: u64,
    ) -> bool {
        let defense = match session.town_at(at) {
            Some(t) if t.owner == Some(session.world.current_player) => behind_fort(
                own + army_strength(&session.content, &t.garrison),
                town_defense(session, t.id),
            ),
            _ => own,
        };
        let foe = self.strongest_reaching(session, at);
        foe > 0 && outmatches(foe, defense, percent)
    }

    /// Whether the rival hero `foe` could reach and take one of the current player's towns
    /// next turn.
    pub(crate) fn raids(&self, session: &GameSession, foe: HeroId) -> bool {
        let Some(f) = self.foes.iter().find(|f| f.id == foe) else {
            return false;
        };
        let me = session.world.current_player;
        session.towns.iter().any(|t| {
            t.owner == Some(me) && f.reach.contains(&t.position) && self.menacing(session, t.id) > 0
        })
    }

    /// The strongest rival that could take the town next turn from what defends it now, a
    /// hero of ours standing in it included. 0 if the town is safe.
    pub(crate) fn menacing(&self, session: &GameSession, town: TownId) -> u64 {
        let Some(t) = session.town(town) else {
            return 0;
        };
        let visitor = session
            .world
            .hero_at(t.position)
            .filter(|h| Some(h.owner) == t.owner)
            .map_or(0, |h| army_strength(&session.content, &h.army));
        let defense = behind_fort(
            visitor + army_strength(&session.content, &t.garrison),
            town_defense(session, town),
        );
        let foe = self.strongest_reaching(session, t.position);
        if foe > 0 && outmatches(foe, defense, DANGER_PERCENT) {
            foe
        } else {
            0
        }
    }
}
