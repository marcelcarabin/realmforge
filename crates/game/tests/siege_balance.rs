//! Siege balance: how often a stronger attacker takes a fortified town, battles played out by
//! the battle AI on both sides with the real creatures.

use realm_combat::{choose_action, Battle, Side, SideSetup};
use realm_content::Content;
use realm_core::{Army, FactionId};
use realm_game::{army_power, Rules};

/// A garrison of `weeks` of growth from the dwellings of tiers 1..=`dwellings`, every count
/// multiplied by `scale`.
fn army(content: &Content, faction: &FactionId, dwellings: u8, weeks: f64, scale: f64) -> Army {
    let mut army = Army::default();
    for unit in content.units_of(faction).filter(|u| u.tier <= dwellings) {
        let count = (f64::from(unit.weekly_growth) * weeks * scale).round().max(1.0) as u32;
        army.add(&unit.id, count);
    }
    army
}

/// An attacker `ratio` times as strong as `defender`, by [`army_power`].
fn stronger(content: &Content, faction: &FactionId, dwellings: u8, weeks: f64, defender: &Army, ratio: f64) -> Army {
    let target = army_power(content, defender) as f64 * ratio;
    let base = army_power(content, &army(content, faction, dwellings, weeks, 1.0)) as f64;
    army(content, faction, dwellings, weeks, target / base)
}

fn side(army: Army) -> SideSetup {
    SideSetup { army, hero: None, morale: 0, luck: 0, machines: Vec::new() }
}

/// Battles the attacker wins out of every faction pairing and seed.
fn attacker_wins(level: u8, dwellings: u8, weeks: f64, ratio: f64, seeds: u64) -> (u32, u32) {
    let content = Content::load_embedded().expect("content");
    let rules = Rules::new(&content);
    let factions: Vec<FactionId> = content.factions.iter().map(|f| f.id.clone()).collect();
    let (mut wins, mut total) = (0, 0);
    for (i, home) in factions.iter().enumerate() {
        for (j, foe) in factions.iter().enumerate() {
            if i == j {
                continue;
            }
            for seed in 0..seeds {
                let garrison = army(&content, home, dwellings, weeks, 1.0);
                let attackers = stronger(&content, foe, dwellings, weeks, &garrison, ratio);
                let mut battle = Battle::new(side(attackers), side(garrison), &rules, seed * 7919 + 17)
                    .expect("battle")
                    .with_fort(2)
                    .with_siege(level);
                let mut steps = 0;
                while battle.outcome().is_none() && steps < 20_000 {
                    battle.apply(choose_action(&battle)).expect("legal");
                    steps += 1;
                }
                total += 1;
                if battle.outcome().is_some_and(|o| o.winner == Side::Attacker) {
                    wins += 1;
                }
            }
        }
    }
    (wins, total)
}

/// Share of sieges the attacker wins over garrisons of half a week, a week and three weeks
/// of growth.
fn share_won(level: u8, dwellings: u8, ratio: f64) -> f64 {
    let (mut wins, mut total) = (0, 0);
    for weeks in [0.5, 1.0, 3.0] {
        let (w, t) = attacker_wins(level, dwellings, weeks, ratio, 3);
        wins += w;
        total += t;
    }
    f64::from(wins) / f64::from(total)
}

#[test]
fn a_stronger_attacker_takes_each_level_of_fortification() {
    for (level, dwellings, ratio) in [(1, 4, 1.5), (2, 5, 2.0), (3, 6, 2.5)] {
        let won = share_won(level, dwellings, ratio);
        assert!(won >= 0.6, "level {level} at {ratio}x: attacker won only {:.0}%", won * 100.0);
    }
}

#[test]
fn the_highest_fortifications_still_hold_against_a_modest_edge() {
    let won = share_won(3, 6, 1.5);
    assert!(won <= 0.5, "level 3 fell to a 1.5x attacker {:.0}% of the time", won * 100.0);
}

/// Prints the attacker's wins:
/// `cargo test -p realm-game --release --test siege_balance -- --ignored --nocapture`.
#[test]
#[ignore]
fn report() {
    for (level, dwellings) in [(1u8, 4u8), (2, 5), (3, 5), (3, 7)] {
        for weeks in [0.25, 1.0, 3.0] {
            for ratio in [1.5, 2.0, 2.5] {
                let (w, t) = attacker_wins(level, dwellings, weeks, ratio, 4);
                println!("level {level} dwellings {dwellings} weeks {weeks} ratio {ratio}: {w}/{t}");
            }
        }
    }
}
