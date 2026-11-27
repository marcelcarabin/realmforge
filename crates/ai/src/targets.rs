//! Choosing where a hero should go next.

use crate::strength::{army_strength, behind_fort, outmatches, stack_strength, wanted_percent};
use crate::towns;
use realm_adventure::{path, reachable_today, AdventureEvent, MapObject, Path, World};
use realm_core::{Hero, HeroId, PlayerId, ResourceKind, Tile, TownId};
use realm_game::GameSession;
use std::cmp::Reverse;
use std::collections::HashMap;

/// Added to path costs, so that a prize worth much more can outweigh a nearby trifle.
const DISTANCE_BIAS: u64 = 600;
/// Enough movement to price any walk on the map.
const UNLIMITED: i32 = i32::MAX / 2;
/// The computer leaves its rivals' towns alone for this many days, so that every player,
/// human ones included, has time to build up before the first siege.
const OPENING_DAYS: u32 = 14;
/// Before besieging a rival the main hero wants to be at least this strong, in percent of
/// that rival's strongest field army.
const FIELD_ARMY_PERCENT: u64 = 100;
/// The most that waiting troops can be worth: less than taking an enemy town.
const MOST_FOR_TROOPS: u64 = 20_000;
/// What troops that would at least double the army can be worth: more than any town.
const MOST_FOR_AN_ARMY: u64 = 60_000;
/// A hero goes home for waiting troops only if they add at least this share of its strength.
const WORTH_COLLECTING_PERCENT: u64 = 8;

/// What the hero doing the choosing brings to a fight.
struct Chooser<'a> {
    hero: &'a Hero,
    strength: u64,
    /// Whether this is the hero that carries the player's army.
    main: bool,
    /// Wanted advantage, see [`wanted_percent`].
    percent: u64,
}

/// The tile `hero` should head for: the most value for the distance. Only walks whose
/// fights the hero should win are considered.
pub(crate) fn choose(session: &GameSession, hero: HeroId) -> Option<Tile> {
    let world = &session.world;
    let mover = world.hero(hero)?;
    let chooser = Chooser {
        hero: mover,
        strength: army_strength(&session.content, &mover.army),
        main: main_hero(session, mover.owner) == Some(hero),
        percent: wanted_percent(world.date.day),
    };
    let costs = walking_costs(world, hero);

    let mut wanted: Vec<(Reverse<u64>, i32, Tile)> = prizes(session, &chooser)
        .into_iter()
        .filter_map(|(at, value)| {
            let cost = *costs.get(&at)?;
            let score = value * 1000 / (u64::try_from(cost).ok()? + DISTANCE_BIAS);
            Some((Reverse(score), cost, at))
        })
        .collect();
    wanted.sort();

    wanted.into_iter().map(|(_, _, at)| at).find(|&at| {
        // Asking about a shrine is costly, so it is left until the shrine is the best prize.
        let spent = matches!(world.objects.get(&at), Some(MapObject::Shrine { .. }))
            && shrine_visited(world, hero, at);
        !spent
            && path(world, mover.position, at, hero)
                .is_some_and(|walk| safe(session, &walk, &chooser))
    })
}

/// The player's strongest hero, which gathers the army. Ties go to the oldest.
pub(crate) fn main_hero(session: &GameSession, player: PlayerId) -> Option<HeroId> {
    session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player)
        .max_by_key(|h| (army_strength(&session.content, &h.army), Reverse(h.id)))
        .map(|h| h.id)
}

/// The cheapest cost to each tile the hero could ever end a walk on.
fn walking_costs(world: &World, hero: HeroId) -> HashMap<Tile, i32> {
    let mut unhurried = world.clone();
    if let Some(h) = unhurried.hero_mut(hero) {
        h.movement = UNLIMITED;
    }
    reachable_today(&unhurried, hero)
}

/// Everything worth walking to, with what it is worth in rough gold.
fn prizes(session: &GameSession, chooser: &Chooser) -> Vec<(Tile, u64)> {
    let world = &session.world;
    let me = chooser.hero.owner;
    let mut found = Vec::new();
    for (&at, object) in &world.objects {
        let value = match object {
            MapObject::Mine { kind, owner } if *owner != Some(me) => mine_value(*kind),
            MapObject::Pile {
                kind: ResourceKind::Gold,
                amount,
            } => positive(*amount),
            MapObject::Pile { amount, .. } => positive(*amount) * 150,
            MapObject::Chest { gold } => positive(*gold),
            MapObject::Shrine { .. } => 1200,
            // Clearing a guard opens the way to what lies behind it.
            MapObject::Guard { .. } if chooser.main => 1500,
            MapObject::Guard { .. } => 300,
            MapObject::Town(id) => town_value(session, chooser, *id),
            _ => 0,
        };
        if value > 0 {
            found.push((at, value));
        }
    }
    // Walking onto a hero meets the hero, whatever else stands there: a friend blocks the
    // way, and an enemy must be fought first.
    found.retain(|&(at, _)| world.hero_at(at).is_none());
    for foe in world.heroes.iter().filter(|h| h.owner != me) {
        // A battle cannot be fought against a hero without creatures.
        let strength = army_strength(&session.content, &foe.army);
        // In its own town it fights from behind the fort.
        let fort = session
            .town_at(foe.position)
            .filter(|t| t.owner == Some(foe.owner))
            .map_or(0, |t| session.fort_bonus(t.id));
        let defense = behind_fort(strength, fort);
        if !foe.army.is_empty() && outmatches(chooser.strength, defense, chooser.percent) {
            found.push((foe.position, hero_value(strength)));
        }
    }
    found
}

/// A rival's army is worth hunting; a fresh hire with a handful of creatures much less so.
fn hero_value(strength: u64) -> u64 {
    (3000 + strength).min(15_000)
}

fn positive(amount: i64) -> u64 {
    u64::try_from(amount).unwrap_or(0)
}

fn mine_value(kind: ResourceKind) -> u64 {
    match kind {
        ResourceKind::Gold => 5000,
        ResourceKind::Timber | ResourceKind::Stone => 2500,
        ResourceKind::Aether | ResourceKind::Glimmer | ResourceKind::Brimsalt => 2000,
    }
}

/// An enemy or neutral town is worth taking if its garrison is weak enough; one of ours is
/// worth the troops the main hero could pick up there.
fn town_value(session: &GameSession, chooser: &Chooser, id: TownId) -> u64 {
    let Some(town) = session.town(id) else {
        return 0;
    };
    if town.owner == Some(chooser.hero.owner) {
        if !chooser.main {
            return 0;
        }
        let gain = towns::troops_waiting(session, town, &chooser.hero.army);
        let worthwhile = gain * 100 >= chooser.strength * WORTH_COLLECTING_PERCENT;
        // Troops win games, so they count for more than the gold they cost. Reinforcements
        // that would double the army come before everything, or they would never leave town.
        let most = if gain >= chooser.strength {
            MOST_FOR_AN_ARMY
        } else {
            MOST_FOR_TROOPS
        };
        return if worthwhile {
            gain.saturating_mul(3).min(most)
        } else {
            0
        };
    }
    if town.owner.is_some() && session.world.date.day <= OPENING_DAYS {
        return 0;
    }
    let defenders = behind_fort(
        army_strength(&session.content, &town.garrison),
        session.fort_bonus(id),
    );
    let winnable = (town.garrison.is_empty()
        || outmatches(chooser.strength, defenders, chooser.percent))
        && town
            .owner
            .is_none_or(|rival| dares_leave_home(session, chooser, rival));
    match (winnable, town.owner) {
        (false, _) => 0,
        (true, Some(_)) => 30_000,
        (true, None) => 14_000,
    }
}

/// A siege takes the army away from home. If the rival keeps a much stronger army in the
/// field it simply walks into the towns left behind, so the computer does not set out then.
/// Without this, whoever got the first chance to march usually lost, which made the player
/// moving first the weaker seat.
fn dares_leave_home(session: &GameSession, chooser: &Chooser, rival: PlayerId) -> bool {
    let strongest = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == rival)
        .map(|h| army_strength(&session.content, &h.army))
        .max()
        .unwrap_or(0);
    outmatches(chooser.strength, strongest, FIELD_ARMY_PERCENT)
}

/// Whether the hero should win every fight a walk would start: guards on it or watching it.
/// Defenders at the destination itself are judged when the prize is listed.
fn safe(session: &GameSession, walk: &Path, chooser: &Chooser) -> bool {
    walk.tiles
        .iter()
        .flat_map(|&t| t.neighbors().into_iter().chain([t]))
        .all(|t| match session.world.objects.get(&t) {
            Some(MapObject::Guard { unit, count }) => outmatches(
                chooser.strength,
                stack_strength(&session.content, unit, *count),
                // Guards do not grow, so waiting for the full advantage over them is enough.
                150,
            ),
            _ => true,
        })
}

/// The world does not say who has visited a shrine, so step onto it in a stripped copy.
fn shrine_visited(world: &World, hero: HeroId, shrine: Tile) -> bool {
    let mut copy = world.clone();
    copy.objects.retain(|&at, _| at == shrine);
    copy.heroes.retain(|h| h.id == hero);
    let Some(beside) = shrine
        .neighbors()
        .into_iter()
        .find(|&n| copy.map.passable(n))
    else {
        return false;
    };
    let Some(h) = copy.hero_mut(hero) else {
        return false;
    };
    h.position = beside;
    h.movement = UNLIMITED;
    let step = Path {
        tiles: vec![shrine],
        total_cost: 0,
    };
    copy.move_hero(hero, &step)
        .iter()
        .any(|e| matches!(e, AdventureEvent::ShrineAlreadyVisited { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_adventure::AttributeKind;

    #[test]
    fn leaves_rival_towns_alone_in_the_opening_days() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].clone();
        let rival = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(1)))
            .expect("rival town")
            .id;
        let chooser = Chooser {
            hero: &hero,
            strength: 1_000_000,
            main: true,
            percent: 150,
        };
        s.world.date.day = OPENING_DAYS;
        assert_eq!(town_value(&s, &chooser, rival), 0);
        s.world.date.day = OPENING_DAYS + 1;
        assert!(town_value(&s, &chooser, rival) > 0);
    }

    #[test]
    fn does_not_march_off_while_a_stronger_army_is_in_the_field() {
        let mut s = two_computers();
        s.world.date.day = OPENING_DAYS + 1;
        let hero = s.world.heroes[0].clone();
        let rival = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(1)))
            .expect("rival town")
            .id;
        let own = army_strength(&s.content, &hero.army);
        let chooser = Chooser {
            hero: &hero,
            strength: own,
            main: true,
            percent: 150,
        };
        assert!(town_value(&s, &chooser, rival) > 0, "evenly matched");
        let unit = s.world.heroes[1]
            .army
            .stacks()
            .next()
            .expect("stack")
            .unit
            .clone();
        s.world.heroes[1].army.add(&unit, 500);
        assert_eq!(town_value(&s, &chooser, rival), 0);
    }

    #[test]
    fn a_fort_calls_for_a_stronger_attacker() {
        let mut s = two_computers();
        s.world.date.day = OPENING_DAYS + 1;
        s.world.heroes.retain(|h| h.owner == PlayerId(0));
        let hero = s.world.heroes[0].clone();
        let rival = s
            .towns
            .iter()
            .position(|t| t.owner == Some(PlayerId(1)))
            .expect("rival town");
        let unit = hero.army.stacks().next().expect("stack").unit.clone();
        s.towns[rival].garrison.add(&unit, 100);
        let garrison = army_strength(&s.content, &s.towns[rival].garrison);
        // Just enough against the garrison in the open.
        let chooser = Chooser {
            hero: &hero,
            strength: garrison * 3 / 2,
            main: true,
            percent: 150,
        };
        let id = s.towns[rival].id;
        assert!(town_value(&s, &chooser, id) > 0);
        s.towns[rival]
            .built
            .push(realm_core::BuildingId::new("common.fort"));
        assert_eq!(town_value(&s, &chooser, id), 0);
    }

    #[test]
    fn a_fresh_hire_is_worth_less_than_an_army() {
        assert!(hero_value(200) * 4 < hero_value(100_000));
    }

    #[test]
    fn reinforcements_that_double_the_army_outrank_a_siege() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].clone();
        let home = s
            .towns
            .iter()
            .position(|t| t.owner == Some(PlayerId(0)))
            .expect("home");
        let unit = hero.army.stacks().next().expect("stack").unit.clone();
        s.towns[home].garrison.add(&unit, 5000);
        let chooser = Chooser {
            hero: &hero,
            strength: 1000,
            main: true,
            percent: 150,
        };
        assert_eq!(town_value(&s, &chooser, s.towns[home].id), MOST_FOR_AN_ARMY);
        let second = Chooser {
            main: false,
            ..chooser
        };
        assert_eq!(town_value(&s, &second, s.towns[home].id), 0);
    }

    #[test]
    fn a_visited_shrine_is_no_longer_a_prize() {
        let mut s = two_computers();
        let hero = s.world.heroes[0].id;
        let start = s.world.heroes[0].position;
        s.world
            .objects
            .retain(|_, o| matches!(o, MapObject::Town(_)));
        let shrine = start
            .neighbors()
            .into_iter()
            .find(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t))
            .expect("open tile");
        s.world.objects.insert(
            shrine,
            MapObject::Shrine {
                attribute: AttributeKind::Might,
                amount: 1,
            },
        );
        assert!(!shrine_visited(&s.world, hero, shrine));
        let before = s.world.clone();
        shrine_visited(&s.world, hero, shrine);
        assert_eq!(s.world, before, "asking does not visit");

        s.move_hero(hero, shrine).expect("walks");
        assert!(shrine_visited(&s.world, hero, shrine));
    }
}
