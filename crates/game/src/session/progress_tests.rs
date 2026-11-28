//! Tests for hero progression: class-weighted offers and gains, and the post-battle skills.

use super::super::{MapSize, NewGame, PlayerSetup, Reaction};
use super::*;
use crate::difficulty::Difficulty;
use crate::rules::Rules;
use realm_adventure::MapObject;
use realm_combat::{choose_action, CastTarget, HeroSetup, SideSetup};
use realm_content::Content;
use realm_core::{Army, PlayerId, Skill, SpellTarget, Stack, Tile};

fn game(red: Controller, seed: u64) -> GameSession {
    let content = Content::load_embedded().expect("content");
    let factions: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
    let setup = NewGame { water: Default::default(), underground: None,
        players: vec![
            PlayerSetup { name: "Red".into(), faction: factions[0].clone(), controller: red },
            PlayerSetup { name: "Blue".into(), faction: factions[1].clone(), controller: Controller::Computer },
        ],
        size: MapSize::Small,
        seed,
        difficulty: Difficulty::Normal,
        goal: Default::default(),
    };
    GameSession::new_game(content, &setup).expect("game starts")
}

fn red_hero(s: &GameSession) -> HeroId {
    s.world.heroes.iter().find(|h| h.owner == PlayerId(0)).unwrap().id
}

fn set_skill(s: &mut GameSession, hero: HeroId, kind: SkillKind, rank: u8) {
    let h = s.world.hero_mut(hero).unwrap();
    h.skills.retain(|k| k.kind != kind);
    if rank > 0 {
        h.skills.push(Skill { kind, rank });
    }
}

#[test]
fn class_weighted_offers_and_gains_are_deterministic() {
    let run = || {
        let mut s = game(Controller::Human, 11);
        let red = red_hero(&s);
        s.grant_experience(red, 20_000);
        let h = s.world.hero(red).unwrap();
        (h.skill_offers.clone(), h.level_gains.clone(), h.attributes)
    };
    let (offers, gains, attributes) = run();
    assert!(offers.len() >= 3, "several levels owed");
    assert_eq!(gains.len(), offers.len(), "each offer knows the attribute its level raised");
    assert!(gains.iter().all(Option::is_some));
    assert_eq!(run(), (offers, gains, attributes));
}

#[test]
fn weighted_picks_follow_the_weights() {
    let mut s = game(Controller::Human, 3);
    for _ in 0..50 {
        assert_eq!(s.pick_weighted(&[('a', 0), ('b', 5), ('c', 0)]), Some('b'));
    }
    assert_eq!(s.pick_weighted::<char>(&[]), None);
    let evenly: Vec<char> = (0..60).filter_map(|_| s.pick_weighted(&[('a', 0), ('b', 0)])).collect();
    assert!(evenly.contains(&'a') && evenly.contains(&'b'), "all-zero weights pick evenly");
}

#[test]
fn class_weights_shape_the_offers() {
    let mut s = game(Controller::Human, 5);
    let red = red_hero(&s);
    let class = s.hero_class(red);
    let h = s.world.hero(red).unwrap();
    let fresh: Vec<SkillKind> = SkillKind::ALL.into_iter().filter(|&k| h.skill_rank(k) == 0).collect();
    let top = *fresh.iter().max_by_key(|&&k| class.skill_weight(k)).unwrap();
    let low = *fresh.iter().min_by_key(|&&k| class.skill_weight(k)).unwrap();
    assert!(class.skill_weight(top) >= 4 * class.skill_weight(low).max(1), "the data has strong preferences");
    let (mut tops, mut lows) = (0, 0);
    for _ in 0..400 {
        let offer = s.roll_offer(red);
        tops += usize::from(offer.contains(&top));
        lows += usize::from(offer.contains(&low));
    }
    assert!(tops > 3 * lows.max(1), "{top:?} offered {tops} times, {low:?} {lows} times");
}

#[test]
fn attribute_gains_follow_the_class() {
    let mut s = game(Controller::Human, 9);
    let red = red_hero(&s);
    let class = s.hero_class(red);
    let before = s.world.hero(red).unwrap().attributes;
    let levels = s.grant_experience(red, 400_000);
    let after = s.world.hero(red).unwrap().attributes;
    let rise = |a: Attribute| a.of(&after) - a.of(&before);
    let total: i32 = Attribute::ALL.into_iter().map(rise).sum();
    assert_eq!(total, levels as i32, "one attribute point a level");
    let favourite = Attribute::ALL.into_iter().max_by_key(|&a| class.attribute_weight(a)).unwrap();
    let least = Attribute::ALL.into_iter().min_by_key(|&a| class.attribute_weight(a)).unwrap();
    assert!(rise(favourite) > rise(least), "{} rose {}, {} rose {}", favourite.name(), rise(favourite), least.name(), rise(least));
}

#[test]
fn computer_heroes_take_what_their_class_favours() {
    let mut s = game(Controller::Computer, 5);
    let red = red_hero(&s);
    let class = s.hero_class(red);
    let mut by_weight: Vec<SkillKind> = SkillKind::ALL.to_vec();
    by_weight.sort_by_key(|&k| Reverse(class.skill_weight(k)));
    let (best, worst) = (by_weight[0], by_weight[by_weight.len() - 1]);
    assert_eq!(s.preferred_skill(red, &[worst, best]), Some(best));
    assert_eq!(s.preferred_skill(red, &[best, worst]), Some(best));
    // Levels the computer gains go through the same weighting, at once.
    s.grant_experience(red, 50_000);
    let h = s.world.hero(red).unwrap();
    assert!(h.skill_offers.is_empty() && h.level_gains.is_empty());
    let mine = h.skills.iter().map(|k| class.skill_weight(k.kind)).sum::<u32>() * 100 / h.skills.len() as u32;
    let average = SkillKind::ALL.iter().map(|&k| class.skill_weight(k)).sum::<u32>() * 100 / SkillKind::ALL.len() as u32;
    assert!(mine > average, "the computer favours its class's skills ({mine} vs {average})");
}

#[test]
fn choosing_keeps_gains_in_step_with_offers() {
    let mut s = game(Controller::Human, 11);
    let red = red_hero(&s);
    s.grant_experience(red, 20_000);
    let gains = s.world.hero(red).unwrap().level_gains.clone();
    let first = s.world.hero(red).unwrap().skill_offers[0][0];
    s.choose_skill(red, first).unwrap();
    let h = s.world.hero(red).unwrap();
    assert_eq!(h.level_gains, gains[1..].to_vec());
    assert_eq!(h.level_gains.len(), h.skill_offers.len());
}

#[test]
fn old_saves_without_gains_still_choose() {
    let mut s = game(Controller::Human, 11);
    let red = red_hero(&s);
    s.grant_experience(red, 20_000);
    let json = s.save_json().unwrap();
    let start = json.find(",\"level_gains\":[").expect("gains are saved");
    let end = start + json[start..].find(']').unwrap() + 1;
    let old = format!("{}{}", &json[..start], &json[end..]);
    let mut loaded = GameSession::load_json(Content::load_embedded().unwrap(), &old).unwrap();
    assert!(loaded.world.hero(red).unwrap().level_gains.is_empty());
    let pick = loaded.world.hero(red).unwrap().skill_offers[0][0];
    loaded.choose_skill(red, pick).unwrap();
    let h = loaded.world.hero(red).unwrap();
    assert_eq!(h.level_gains.len(), h.skill_offers.len(), "re-rolled offers line up again");
}

/// Plays a battle of `hero` against 40 of the second faction's tier-1 creatures to the end.
fn fought(s: &GameSession, hero: HeroId) -> Battle {
    let foe = s.content.factions[1].units[0].clone();
    let mut army = Army::default();
    army.slots[0] = Some(Stack { unit: foe, count: 40 });
    let h = s.world.hero(hero).unwrap();
    let mut battle =
        Battle::new(s.hero_side(h), SideSetup { army, ..SideSetup::default() }, &Rules::new(&s.content), 4).unwrap();
    while battle.outcome().is_none() {
        battle.apply(choose_action(&battle)).unwrap();
    }
    battle
}

#[test]
fn field_surgery_returns_a_share_of_the_fallen() {
    let mut s = game(Controller::Human, 5);
    let red = red_hero(&s);
    let unit = s.content.factions[0].units[0].clone();
    let mut army = Army::default();
    army.slots[0] = Some(Stack { unit, count: 60 });
    s.world.hero_mut(red).unwrap().army = army;
    s.world.hero_mut(red).unwrap().machines.clear();
    let battle = fought(&s, red);
    let outcome = battle.outcome().unwrap().clone();
    assert_eq!(outcome.winner, Side::Attacker);
    let left: u32 = outcome.survivors[0].stacks().map(|x| x.count).sum();
    let lost = 60 - left;
    assert!(lost >= 10, "the battle costs something: {lost}");
    for rank in 0..=3u8 {
        set_skill(&mut s, red, SkillKind::FieldSurgery, rank);
        s.world.hero_mut(red).unwrap().army = outcome.survivors[0].clone();
        s.field_surgery(red, &battle, Side::Attacker);
        let now: u32 = s.world.hero(red).unwrap().army.stacks().map(|x| x.count).sum();
        let percent = SURGERY_PERCENT[usize::from(rank)];
        assert_eq!(u64::from(now - left), u64::from(lost) * percent / 100, "rank {rank}");
    }
}

/// A battle in which the defending hero has cast `spell` once at the attacker.
fn watched(s: &GameSession, hero: HeroId, spell: &SpellId) -> Battle {
    let foe = s.content.factions[1].units[0].clone();
    let mut army = Army::default();
    army.slots[0] = Some(Stack { unit: foe, count: 5 });
    let def = s.content.spell(spell).unwrap().clone();
    let caster = HeroSetup { focus: 100, spells: vec![def.clone()], ..HeroSetup::default() };
    let h = s.world.hero(hero).unwrap();
    let defender = SideSetup { army, hero: Some(caster), ..SideSetup::default() };
    let mut battle = Battle::new(s.hero_side(h), defender, &Rules::new(&s.content), 4).unwrap();
    while battle.spells_cast(Side::Defender).is_empty() {
        let side = battle.active().and_then(|id| battle.stack(id)).unwrap().side;
        let action = if side == Side::Defender {
            let target = battle.stacks().iter().find(|x| x.side == Side::Attacker && x.alive()).unwrap().id;
            realm_combat::Action::Cast { spell: def.id.clone(), target: CastTarget::Stack(target) }
        } else {
            realm_combat::Action::Defend
        };
        battle.apply(action).unwrap();
    }
    battle
}

#[test]
fn insight_learns_enemy_spells_within_its_reach() {
    let mut s = game(Controller::Human, 5);
    let red = red_hero(&s);
    let enemy_spell = |level: u8| {
        s.content
            .spells
            .iter()
            .find(|x| x.level == level && x.target == SpellTarget::Enemy)
            .map(|x| x.id.clone())
            .expect("an enemy spell of that level")
    };
    let (low, high) = (enemy_spell(1), enemy_spell(3));
    let low_battle = watched(&s, red, &low);
    let high_battle = watched(&s, red, &high);
    let learned = |s: &mut GameSession, rank: u8, battle: &Battle, spell: &SpellId| {
        set_skill(s, red, SkillKind::Insight, rank);
        let mut times = 0;
        for _ in 0..50 {
            s.world.hero_mut(red).unwrap().spells.retain(|x| x != spell);
            s.battle_insight(red, battle, Side::Attacker);
            times += usize::from(s.world.hero(red).unwrap().spells.contains(spell));
        }
        times
    };
    assert_eq!(learned(&mut s, 0, &low_battle, &low), 0, "no Insight, no learning");
    let initiate = learned(&mut s, 1, &low_battle, &low);
    assert!((10..=32).contains(&initiate), "40% of 50: {initiate}");
    let master = learned(&mut s, 3, &low_battle, &low);
    assert!(master > initiate && master >= 32, "80% of 50: {master}");
    assert_eq!(learned(&mut s, 1, &high_battle, &high), 0, "an Initiate cannot follow a level 3 spell");
    assert!(learned(&mut s, 2, &high_battle, &high) > 0, "an Adept can");
}

#[test]
fn parley_brings_bigger_packs_round_more_often() {
    let mut s = game(Controller::Human, 5);
    let red = red_hero(&s);
    let top = s.content.factions[0].units[6].clone();
    let mut army = Army::default();
    army.slots[0] = Some(Stack { unit: top, count: 500 });
    s.world.hero_mut(red).unwrap().army = army;
    let guards: Vec<Tile> =
        s.world.objects.iter().filter(|(_, o)| matches!(o, MapObject::Guard { .. })).map(|(t, _)| *t).collect();
    assert!(guards.len() >= 10);
    let joins = |s: &mut GameSession, rank: u8, count: u32| {
        set_skill(s, red, SkillKind::Parley, rank);
        for t in &guards {
            if let Some(MapObject::Guard { count: c, .. }) = s.world.objects.get_mut(t) {
                *c = count;
            }
        }
        guards.iter().filter(|&&t| s.guard_reaction(red, t) == Reaction::Join).count()
    };
    let small: Vec<usize> = (0..=3).map(|r| joins(&mut s, r, 10)).collect();
    assert!(small[0] < small[1] && small[1] < small[2] && small[2] < small[3], "{small:?}");
    assert_eq!(joins(&mut s, 1, 30), 0, "an Initiate cannot talk round a band of 30");
    assert!(joins(&mut s, 2, 30) > 0, "an Adept can");
    assert_eq!(joins(&mut s, 2, 80), 0);
    assert!(joins(&mut s, 3, 80) > 0, "a Master talks round any number");
}
