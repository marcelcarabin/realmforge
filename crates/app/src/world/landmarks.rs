//! Mills, creature caves, hermits, charm fonts and signposts on screen: what their tooltips
//! and cards say, and what a visit tells the player.

use super::cards;
use super::format::{cost_text, resource_name};
use super::inspect::{Card, Line, Picture};
use super::sites::guard_lines;
use realm_adventure::{
    signpost_text, AdventureEvent, MapObject, FONT_LUCK, HERMIT_ATTRIBUTE_GAIN, WATERMILL_GOLD, WATERMILL_TIMBER,
    WINDMILL_AMOUNTS,
};
use realm_core::{Hero, PlayerId, ResourceKind, UnitId};
use realm_game::GameSession;

fn unit_name(session: &GameSession, unit: &UnitId) -> String {
    session.content.unit(unit).map_or_else(|| unit.to_string(), |u| u.name.clone())
}

fn flag(session: &GameSession, owner: Option<PlayerId>) -> String {
    match owner {
        Some(o) if o == session.world.current_player => "Yours".to_string(),
        Some(o) => session.world.player(o).map_or("Claimed".into(), |p| format!("Held by {}", p.name)),
        None => "Unclaimed".to_string(),
    }
}

fn mill_gift(object: &MapObject) -> String {
    match object {
        MapObject::Watermill { .. } => format!(
            "{WATERMILL_GOLD} {} and {WATERMILL_TIMBER} {}",
            resource_name(ResourceKind::Gold).to_lowercase(),
            resource_name(ResourceKind::Timber).to_lowercase()
        ),
        _ => format!("{} to {} of a rare resource", WINDMILL_AMOUNTS.start(), WINDMILL_AMOUNTS.end()),
    }
}

/// What the pointer says about a landmark; empty for any other object.
pub fn describe(session: &GameSession, object: &MapObject, selected: Option<&Hero>) -> Vec<String> {
    let me = session.world.current_player;
    let pick = |done: bool, spent: &str, open: &str| if done { spent.to_string() } else { open.to_string() };
    match object {
        MapObject::Watermill { visited } | MapObject::Windmill { visited, .. } => {
            let name = if matches!(object, MapObject::Watermill { .. }) { "Watermill" } else { "Windmill" };
            vec![
                name.to_string(),
                format!("{}, once a week", mill_gift(object)),
                pick(visited.contains(&me), "Collected this week", "Sacks are waiting"),
            ]
        }
        MapObject::Cave { unit, guards, available, owner } => {
            let mut lines = vec![format!("Cave of the {}", unit_name(session, unit))];
            if *guards > 0 {
                lines.extend(guard_lines(session, unit, *guards, selected).into_iter().take(if selected.is_some() { 2 } else { 1 }));
                lines.push("Clear it to hire its kind each week".to_string());
            } else {
                lines.push(format!("{available} for hire this week"));
                lines.push(flag(session, *owner));
            }
            lines
        }
        MapObject::Hermit { taught } => {
            let done = selected.is_some_and(|h| taught.contains(&h.id));
            vec!["Hermit scholar".into(), pick(done, "This hero has had the lesson", "One lesson for each hero")]
        }
        MapObject::CharmFont { drunk } => {
            let done = selected.is_some_and(|h| drunk.contains(&h.id));
            vec![
                "Charm font".into(),
                pick(done, "This hero's coin is spent this week", "Luck for the next battle, once a week"),
            ]
        }
        MapObject::Signpost { .. } => vec!["Signpost".into(), "Walk up to read it".into()],
        _ => Vec::new(),
    }
}

/// The inspection card of a landmark; `None` for any other object.
pub fn card(session: &GameSession, object: &MapObject, selected: Option<&Hero>) -> Option<Card> {
    let me = session.world.current_player;
    let lines = describe(session, object, selected);
    let status = lines.last().cloned().unwrap_or_default();
    let simple = |picture: &str, title: &str, gives: Vec<Line>| cards::site(picture, title, status.clone(), gives);
    Some(match object {
        MapObject::Watermill { .. } | MapObject::Windmill { .. } => {
            let wind = matches!(object, MapObject::Windmill { .. });
            let (picture, title) = if wind { ("windmill", "Windmill") } else { ("watermill", "Watermill") };
            let mut gives = vec![Line::plain(format!("{} for your treasury", mill_gift(object)))];
            if wind {
                gives.push(Line::plain("What it grinds changes with the week"));
            }
            gives.push(Line::faint("Each ruler may collect once a week"));
            simple(picture, title, gives)
        }
        MapObject::Cave { unit, guards, available, owner } => {
            let stats = session.content.unit(unit)?;
            let mut card = if *guards > 0 {
                let mut card = cards::guard(session, unit, *guards, selected)?;
                // Its keepers stay inside: no ground is held around a cave.
                for section in &mut card.sections {
                    section.lines.retain(|l| !l.text.starts_with("Holds its ground"));
                }
                card.kind = format!("Creature cave, guarded  -  tier {}", stats.tier);
                card
            } else {
                let mut card = cards::unit(&session.content, stats, cards::Count::Kind);
                card.kind = format!("Creature cave  -  {}", flag(session, *owner));
                card.note = format!("{available} for hire this week");
                card.badge = Some(available.to_string());
                card.sections.retain(|s| s.heading != "Recruiting");
                card
            };
            card.title = format!("Cave of the {}", stats.name);
            card.picture = Picture::Object("creature_cave".into());
            let weekly = session.lair_growth(unit);
            card.sections.insert(
                0,
                super::inspect::Section {
                    heading: "What it gives".into(),
                    lines: vec![
                        Line::plain(format!("{weekly} offer to serve each week, {} each", cost_text(&stats.cost))),
                        Line::faint("Only the ruler whose flag flies here may hire; offers do not pile up"),
                    ],
                },
            );
            card
        }
        MapObject::Hermit { .. } => simple(
            "hermit",
            "Hermit scholar",
            vec![
                Line::plain("Teaches a visiting hero a new skill"),
                Line::plain(format!("A hero with no room for one gains +{HERMIT_ATTRIBUTE_GAIN} in an attribute")),
                Line::faint("Each hero may study here only once"),
            ],
        ),
        MapObject::CharmFont { .. } => {
            let mut gives = vec![
                Line::plain(format!("+{FONT_LUCK} luck for the hero's next battle")),
                Line::faint("Once a week for each hero; it does not stack"),
            ];
            if selected.is_some_and(|h| h.owner == me && session.world.fortune(h.id) > 0) {
                gives.push(Line::tinted("This hero's luck is waiting", super::inspect::Tone::Good));
            }
            simple("charm_font", "Charm font", gives)
        }
        MapObject::Signpost { .. } => cards::site(
            "signpost",
            "Signpost",
            "Beside the way".into(),
            vec![Line::plain("A few words from someone who passed before")],
        ),
        _ => return None,
    })
}

/// What a walk's event tells the player, if it was a call at a landmark.
pub fn notice(session: &GameSession, event: &AdventureEvent) -> Option<String> {
    match event {
        // The session has just written these down.
        AdventureEvent::MillCollected { .. } | AdventureEvent::HermitLesson { .. } | AdventureEvent::FontDrunk { .. } => {
            session.log.last().cloned()
        }
        AdventureEvent::MillIdle { .. } => Some("You have had this week's share of the mill.".into()),
        AdventureEvent::HermitAlreadyTaught { .. } => Some("The hermit has nothing more to teach this hero.".into()),
        AdventureEvent::FontStill { .. } => Some("This hero has tried the font this week already.".into()),
        AdventureEvent::SignRead { line, .. } => Some(format!("The signpost reads: \"{}\"", signpost_text(*line))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_content::Content;
    use realm_core::Controller;
    use realm_game::{MapSize, NewGame, PlayerSetup};

    fn session() -> GameSession {
        let content = Content::load_embedded().unwrap();
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = [("A", 0, Controller::Human), ("B", 1, Controller::Computer)]
            .map(|(name, i, controller)| PlayerSetup { name: name.into(), faction: f[i].clone(), controller })
            .to_vec();
        GameSession::new_game(content, &NewGame { players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default(), underground: Default::default(), water: Default::default() }).unwrap()
    }

    fn landmarks(unit: UnitId) -> [MapObject; 7] {
        [
            MapObject::Watermill { visited: Vec::new() },
            MapObject::Windmill { seed: 1, visited: Vec::new() },
            MapObject::Cave { unit: unit.clone(), guards: 4, available: 0, owner: None },
            MapObject::Cave { unit, guards: 0, available: 3, owner: Some(PlayerId(0)) },
            MapObject::Hermit { taught: Vec::new() },
            MapObject::CharmFont { drunk: Vec::new() },
            MapObject::Signpost { line: 0 },
        ]
    }

    #[test]
    fn every_landmark_has_a_tooltip_and_a_card() {
        let s = session();
        let hero = s.world.heroes[0].clone();
        for object in landmarks(s.content.units[0].id.clone()) {
            let lines = describe(&s, &object, Some(&hero));
            assert!(lines.len() >= 2 && lines.iter().all(|l| !l.is_empty()), "{object:?}: {lines:?}");
            let card = card(&s, &object, Some(&hero)).expect("a card");
            assert!(!card.title.is_empty() && !card.sections.is_empty(), "{object:?}");
        }
        assert!(describe(&s, &MapObject::TradingPost, None).is_empty());
    }

    #[test]
    fn tooltips_say_when_a_visit_is_spent() {
        let s = session();
        let hero = s.world.heroes[0].clone();
        let mill = MapObject::Watermill { visited: vec![s.world.current_player] };
        assert_eq!(describe(&s, &mill, None)[2], "Collected this week");
        let hut = MapObject::Hermit { taught: vec![hero.id] };
        assert_eq!(describe(&s, &hut, Some(&hero))[1], "This hero has had the lesson");
        assert!(describe(&s, &hut, None)[1].starts_with("One lesson"));
    }

    #[test]
    fn a_cleared_cave_names_its_offer_and_flag() {
        let s = session();
        let cave = &landmarks(s.content.units[0].id.clone())[3];
        let lines = describe(&s, cave, None);
        assert_eq!(&lines[1..], ["3 for hire this week", "Yours"]);
    }
}
