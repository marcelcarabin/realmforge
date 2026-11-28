//! Moving troops between a town's garrison and the hero visiting it. The rules live in
//! [`GameSession`]; this is what one click or button asks of them.

use realm_core::{HeroId, ARMY_SLOTS};
use realm_game::{GameError, GameSession};

/// Takes the whole garrison into the visiting hero's army. Returns a notice when the army
/// has no room for some of it.
pub fn take_all(session: &mut GameSession, hero: HeroId) -> Result<Option<String>, GameError> {
    session.take_garrison(hero)?;
    let position = session.world.hero(hero).map(|h| h.position);
    let left = session
        .towns
        .iter()
        .any(|t| Some(t.position) == position && t.garrison.stacks().next().is_some());
    Ok(left.then(|| "No free slot for the rest of the garrison.".to_string()))
}

/// Leaves every stack but the hero's first in the garrison. Stacks that find no room stay
/// with the hero, and the first such refusal is returned after the others have moved.
pub fn leave_all_but_one(session: &mut GameSession, hero: HeroId) -> Result<(), GameError> {
    let army = &session.world.hero(hero).ok_or(GameError::UnknownHero)?.army;
    let leaving: Vec<usize> = (0..ARMY_SLOTS).filter(|&i| army.slots[i].is_some()).skip(1).collect();
    let mut refused = Ok(());
    for slot in leaving {
        match session.move_stack(hero, slot, true) {
            Ok(()) => {}
            Err(e @ GameError::Transfer(_)) => refused = refused.and(Err(e)),
            Err(e) => return Err(e),
        }
    }
    refused
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_content::Content;
    use realm_core::{Army, Controller, Stack, TownId, UnitId, ARMY_SLOTS};
    use realm_game::{MapSize, NewGame, PlayerSetup};

    /// A game whose first hero stands in their own town.
    fn visiting() -> (GameSession, HeroId, TownId) {
        let content = Content::load_embedded().unwrap();
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = [("A", 0, Controller::Human), ("B", 1, Controller::Computer)]
            .map(|(name, i, controller)| PlayerSetup { name: name.into(), faction: f[i].clone(), controller })
            .to_vec();
        let mut s = GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap();
        let me = s.world.current_player;
        let town = s.towns.iter().find(|t| t.owner == Some(me)).unwrap();
        let (town, at) = (town.id, town.position);
        let hero = s.world.heroes.iter_mut().find(|h| h.owner == me).unwrap();
        hero.position = at;
        let hero = hero.id;
        (s, hero, town)
    }

    fn army(units: &[(&str, u32)]) -> Army {
        let mut army = Army::default();
        for (slot, (unit, count)) in units.iter().enumerate() {
            army.slots[slot] = Some(Stack { unit: UnitId::new(*unit), count: *count });
        }
        army
    }

    fn set(s: &mut GameSession, hero: HeroId, town: TownId, with_hero: Army, garrison: Army) {
        s.world.heroes.iter_mut().find(|h| h.id == hero).unwrap().army = with_hero;
        s.towns.iter_mut().find(|t| t.id == town).unwrap().garrison = garrison;
    }

    fn stacks(army: &Army) -> Vec<(String, u32)> {
        army.stacks().map(|s| (s.unit.to_string(), s.count)).collect()
    }

    type Stacks = Vec<(String, u32)>;

    /// What the hero and the garrison hold.
    fn held(s: &GameSession, hero: HeroId, town: TownId) -> (Stacks, Stacks) {
        (stacks(&s.world.hero(hero).unwrap().army), stacks(&s.town(town).unwrap().garrison))
    }

    fn named(units: &[(&str, u32)]) -> Vec<(String, u32)> {
        units.iter().map(|(u, n)| (u.to_string(), *n)).collect()
    }

    const SIX: [(&str, u32); ARMY_SLOTS] = [
        ("emberkin.cinderling", 1),
        ("emberkin.forge_thrower", 2),
        ("emberkin.slag_hauler", 3),
        ("emberkin.ember_kite", 4),
        ("emberkin.anvilguard", 5),
        ("emberkin.kiln_colossus", 6),
    ];

    #[test]
    fn leaving_keeps_only_the_first_stack_with_the_hero() {
        let (mut s, hero, town) = visiting();
        set(&mut s, hero, town, army(&SIX[..3]), army(&[]));
        leave_all_but_one(&mut s, hero).unwrap();
        assert_eq!(held(&s, hero, town), (named(&SIX[..1]), named(&SIX[1..3])));
    }

    #[test]
    fn leaving_with_one_stack_moves_nothing() {
        let (mut s, hero, town) = visiting();
        set(&mut s, hero, town, army(&SIX[..1]), army(&[]));
        leave_all_but_one(&mut s, hero).unwrap();
        assert_eq!(held(&s, hero, town), (named(&SIX[..1]), vec![]));
    }

    #[test]
    fn leaving_into_a_full_garrison_moves_what_fits_and_reports_the_rest() {
        let (mut s, hero, town) = visiting();
        // The garrison is full and holds the third creature but not the second.
        let mut full = SIX;
        full[0] = ("tidewardens.shoreling", 9);
        full[1] = ("tidewardens.reed_archer", 9);
        set(&mut s, hero, town, army(&SIX[..3]), army(&full));
        let error = leave_all_but_one(&mut s, hero).unwrap_err();
        assert!(matches!(error, GameError::Transfer(_)), "{error}");
        let (with_hero, garrison) = held(&s, hero, town);
        // The second stack found no room; the third still merged into its like.
        assert_eq!(with_hero, named(&SIX[..2]));
        assert_eq!(garrison[2], ("emberkin.slag_hauler".to_string(), 6));
    }

    #[test]
    fn taking_all_empties_the_garrison() {
        let (mut s, hero, town) = visiting();
        set(&mut s, hero, town, army(&SIX[..1]), army(&SIX[1..3]));
        assert_eq!(take_all(&mut s, hero).unwrap(), None);
        assert_eq!(held(&s, hero, town), (named(&SIX[..3]), vec![]));
    }

    #[test]
    fn taking_all_says_so_when_some_must_stay() {
        let (mut s, hero, town) = visiting();
        set(&mut s, hero, town, army(&SIX), army(&[("tidewardens.shoreling", 9)]));
        assert!(take_all(&mut s, hero).unwrap().is_some());
        assert_eq!(held(&s, hero, town).1, named(&[("tidewardens.shoreling", 9)]));
    }

    #[test]
    fn a_hero_elsewhere_cannot_take_or_leave() {
        let (mut s, hero, town) = visiting();
        set(&mut s, hero, town, army(&SIX[..2]), army(&SIX[2..3]));
        s.world.heroes.iter_mut().find(|h| h.id == hero).unwrap().position.x += 3;
        assert!(take_all(&mut s, hero).is_err());
        assert!(leave_all_but_one(&mut s, hero).is_err());
    }
}
