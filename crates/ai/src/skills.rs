//! Level-up choices. The game settles a computer hero's choice the moment it levels up, with
//! [`GameSession::preferred_skill`]: the skill its class weighs most. Choices can still be
//! left waiting, for a seat handed over to the computer or a hero from an old save; the
//! computer settles those the same way at the start of its turn.

use realm_core::HeroId;
use realm_game::GameSession;

/// Settles every waiting level-up choice of the current player's heroes.
pub(crate) fn settle_offers(session: &mut GameSession) {
    let player = session.world.current_player;
    let heroes: Vec<HeroId> = session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player && !h.skill_offers.is_empty())
        .map(|h| h.id)
        .collect();
    for hero in heroes {
        while let Some(offer) = session.world.hero(hero).and_then(|h| h.skill_offers.first().cloned()) {
            let Some(pick) = session.preferred_skill(hero, &offer) else { break };
            if session.choose_skill(hero, pick).is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;
    use realm_core::SkillKind;

    #[test]
    fn waiting_choices_go_to_the_class_favourite() {
        let mut s = two_computers();
        let player = s.world.current_player;
        let hero = s.world.heroes.iter().find(|h| h.owner == player).unwrap().id;
        let class = s.hero_class(hero);
        let mut fresh: Vec<SkillKind> =
            SkillKind::ALL.into_iter().filter(|&k| s.world.hero(hero).unwrap().skill_rank(k) == 0).collect();
        fresh.sort_by_key(|&k| std::cmp::Reverse(class.skill_weight(k)));
        let (best, worst) = (fresh[0], fresh[fresh.len() - 1]);
        let h = s.world.hero_mut(hero).unwrap();
        h.skill_offers = vec![vec![worst, best], vec![worst, best]];
        settle_offers(&mut s);
        let h = s.world.hero(hero).unwrap();
        assert!(h.skill_offers.is_empty());
        assert!(h.skill_rank(best) >= 1);
        // The second choice was rolled again after the first, and settled too.
        let ranks: u32 = h.skills.iter().map(|k| u32::from(k.rank)).sum();
        assert!(ranks >= 3, "the starting skill and both choices: {ranks}");
    }
}
