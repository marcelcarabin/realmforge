//! The shipped scenarios load and are well formed; broken ones are refused.

use realm_content::{load_scenarios, Content, Defeat, Site, Victory};
use realm_core::{Tile, UnitId};

#[test]
fn the_three_scenarios_load() {
    let content = Content::load_embedded().expect("content");
    let all = load_scenarios(&content).expect("scenarios");
    assert_eq!(all.len(), 3);
    for def in &all {
        let sentences = def.story.matches(". ").count() + 1;
        assert!((3..=6).contains(&sentences), "{}: {sentences} sentences", def.id);
    }
    assert!(matches!(all[0].victory, Victory::CaptureTown(_)));
    assert!(matches!(all[1].victory, Victory::GatherGold(_)));
    assert!(matches!(all[2].victory, Victory::SlayGuardian { .. }));
    assert!(all[1].defeat.contains(&Defeat::TimeRunsOut { week: 6 }));
}

#[test]
fn broken_scenarios_are_refused() {
    let content = Content::load_embedded().expect("content");
    let good = load_scenarios(&content).expect("scenarios").remove(0);
    let refused = |change: &dyn Fn(&mut realm_content::ScenarioDef)| {
        let mut def = good.clone();
        change(&mut def);
        def.validate(&content).is_err()
    };
    assert!(refused(&|d| d.terrain[3].push('.')), "ragged rows");
    assert!(refused(&|d| d.terrain[3].replace_range(0..1, "x")), "unknown ground");
    assert!(refused(&|d| d.terrain.truncate(10)), "too small");
    assert!(refused(&|d| d.sites.push((d.towns[0].at, Site::TradingPost))), "two things on a tile");
    assert!(refused(&|d| d.sites.push((Tile::new(0, 27), Site::TradingPost))), "in the sea");
    assert!(refused(&|d| d.sites.push((Tile::new(1, 1), Site::Guard(UnitId::new("nobody"), 3)))), "unknown creature");
    assert!(refused(&|d| d.victory = Victory::CaptureTown("Nowhere".into())), "no such town");
    assert!(refused(&|d| d.victory = Victory::SlayGuardian { at: Tile::new(1, 1), name: "Nobody".into() }), "no guard there");
    assert!(refused(&|d| d.players.swap(0, 1)), "the human goes first");
    assert!(refused(&|d| d.players[0].hero = d.players[1].hero.clone()), "a foreign hero");
    assert!(refused(&|d| d.towns[1].buildings.reverse()), "prerequisites first");
}
