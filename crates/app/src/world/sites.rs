//! The map's sites on screen: what their tooltips say, the lair's recruiting dialog, the
//! trading post, and guards offering to join.

use super::format::{cost_text, error_text, resource_name};
use super::market;
use super::paint;
use super::widgets::{Ui, BODY, SMALL, TINY};
use super::choice;
use crate::audio::{cue, Sfx};
use crate::style::{self, CREAM, GOLD, TAN};
use macroquad::prelude::*;
use realm_adventure::{AdventureEvent, MapObject};
use realm_core::{Hero, HeroId, UnitId};
use realm_game::{army_power, stack_power, GameSession, JoinAnswer, Odds};

/// A site's dialog open over the map.
#[derive(Clone, Copy, Debug)]
pub enum SiteDialog {
    /// Recruiting `count` creatures at the lair the hero stands in.
    Lair { hero: HeroId, count: u32 },
    /// Trading at the post the hero stands on.
    Post { hero: HeroId, deal: market::Dialog },
}

impl SiteDialog {
    /// The dialog for the site `hero` stands on, if it has one.
    pub fn for_hero(session: &GameSession, hero: HeroId) -> Option<Self> {
        if let Some(lair) = session.lair_under(hero) {
            return Some(SiteDialog::Lair { hero, count: session.lair_most(hero).min(lair.available) });
        }
        session.at_trading_post(hero).then(|| SiteDialog::Post { hero, deal: market::Dialog::at_post() })
    }

    /// The dialog a walk's events call for: a visited lair or trading post.
    pub fn after(session: &GameSession, events: &[AdventureEvent]) -> Option<Self> {
        events.iter().find_map(|e| match e {
            AdventureEvent::LairVisited { hero, .. } | AdventureEvent::TradingPostVisited { hero, .. } => {
                Self::for_hero(session, *hero)
            }
            _ => None,
        })
    }
}

fn unit_name(session: &GameSession, unit: &UnitId) -> String {
    session.content.unit(unit).map_or_else(|| unit.to_string(), |u| u.name.clone())
}

/// How a guard looks: how many (a size word, unless a scout of ours counts them), and how
/// it measures up to `against`.
pub fn guard_lines(session: &GameSession, unit: &UnitId, count: u32, against: Option<&Hero>) -> Vec<String> {
    let name = unit_name(session, unit);
    let exact = super::guard_size::viewer_counts(&session.world.heroes, session.world.current_player);
    let mut lines = vec![super::guard_size::named(count, &name, exact)];
    match against {
        Some(hero) => {
            let odds = Odds::of(army_power(&session.content, &hero.army), stack_power(&session.content, unit, count));
            let first = session.hero_name(hero.id);
            let first = first.split_whitespace().next().unwrap_or_default().to_string();
            lines.push(format!("{} to {first}", capitalised(odds.words())));
        }
        None => lines.push("Guards the ground around".to_string()),
    }
    lines
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// What the pointer says about a site, for the objects this module draws.
pub fn describe(session: &GameSession, object: &MapObject, selected: Option<&Hero>) -> Vec<String> {
    let me = session.world.current_player;
    match object {
        MapObject::Lair { unit, available, owner } => {
            let held = match owner {
                Some(o) if *o == me => "Yours".to_string(),
                Some(o) => session.world.player(*o).map_or("Claimed".into(), |p| format!("Held by {}", p.name)),
                None => "Unclaimed".to_string(),
            };
            vec![
                format!("Lair of {}", unit_name(session, unit)),
                format!("{available} waiting to be recruited, more each week"),
                held,
            ]
        }
        MapObject::TradingPost => vec!["Trading post".into(), "Trade resources, at poor rates".into()],
        MapObject::Observatory { seen_by } => {
            let note = if seen_by.contains(&me) { "You have looked out from here" } else { "Reveals the lands far around" };
            vec!["Observatory".into(), note.into()]
        }
        MapObject::Wellspring { drawn } => {
            let dry = selected.is_some_and(|h| drawn.contains(&h.id));
            let note = if dry { "Drunk from this week" } else { "Refills focus, once a week per hero" };
            vec!["Wellspring".into(), note.into()]
        }
        MapObject::Relic { artifact } => match session.content.artifact(artifact) {
            Some(def) => vec![def.name.clone(), bonus_text(&def.bonus), "A relic, there for the taking".into()],
            None => vec!["A relic".into()],
        },
        MapObject::Guard { unit, count } => guard_lines(session, unit, *count, selected),
        other => super::landmarks::describe(session, other, selected),
    }
}

/// An artifact's bonus in words, e.g. `+2 might, +1 lore`.
pub fn bonus_text(b: &realm_core::Bonus) -> String {
    let mut parts = Vec::new();
    for (n, what) in [(b.might, "might"), (b.ward, "ward"), (b.arcana, "arcana"), (b.lore, "lore")] {
        if n != 0 {
            parts.push(format!("{n:+} {what}"));
        }
    }
    if b.movement != 0 {
        parts.push(format!("{:+} movement", b.movement));
    }
    if b.gold != 0 {
        parts.push(format!("{:+} gold a day", b.gold));
    }
    parts.join(", ")
}

thread_local! {
    static OPEN_SOON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Opens the dialog of the site the chosen hero stands on at the next frame (for demos).
pub fn open_soon() {
    OPEN_SOON.set(true);
}

/// Whether [`open_soon`] was asked for; asking clears it.
pub fn take_open_soon() -> bool {
    OPEN_SOON.replace(false)
}

const W: f32 = 640.0;
const H: f32 = 400.0;

/// Draws the open dialog and acts on it. Returns whether it stays open, and a notice to show.
pub fn dialog(ui: &mut Ui, session: &mut GameSession, open: &mut SiteDialog) -> (bool, Option<String>) {
    match open {
        SiteDialog::Lair { hero, count } => lair(ui, session, *hero, count),
        SiteDialog::Post { hero, deal } => {
            let me = session.world.current_player;
            match market::draw(ui, session, me, deal) {
                market::Outcome::Open => (true, None),
                market::Outcome::Close => {
                    cue(Sfx::Page);
                    (false, None)
                }
                market::Outcome::Trade { give, get, amount } => match session.post_trade(*hero, give, get, amount) {
                    Ok(trade) => {
                        cue(Sfx::Gold);
                        deal.lots = 0;
                        let note = format!("Traded {} {} for {} {}.", trade.paid, resource_name(give), trade.received, resource_name(get));
                        (true, Some(note))
                    }
                    Err(e) => {
                        cue(Sfx::Error);
                        (true, Some(error_text(&session.content, &e)))
                    }
                },
            }
        }
    }
}

fn lair(ui: &mut Ui, session: &mut GameSession, hero: HeroId, count: &mut u32) -> (bool, Option<String>) {
    let Some(lair) = session.lair_under(hero) else { return (false, None) };
    let most = session.lair_most(hero);
    *count = (*count).min(most);
    let size = ui.window();
    let (left, top) = ((size.x - W) / 2.0, ((size.y - H) / 2.0).max(8.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.01, 0.02, 0.66));
    ui.panel(ui.rect(left, top, W, H));
    let name = unit_name(session, &lair.unit);
    let place = if lair.cave { "Cave" } else { "Lair" };
    ui.title_centered(&format!("{place} of {name}"), ui.rect(left, top + 18.0, W, 46.0), 36.0, GOLD);

    let picture = ui.rect(left + 32.0, top + 80.0, 200.0, 210.0);
    ui.row(picture);
    paint::unit(ui, &lair.unit, picture);

    let x = left + 260.0;
    let line = |ui: &Ui, text: &str, y: f32, size: f32, colour: Color| {
        let at = ui.rect(x, top + y, 0.0, 0.0);
        ui.text_fit(text, at.x, at.y, size, colour, ui.s(W - 290.0));
    };
    line(ui, &format!("{} waiting", lair.available), 102.0, BODY, CREAM);
    line(ui, &format!("Each costs {}", cost_text(&lair.cost)), 132.0, SMALL, TAN);
    let room = session.world.hero(hero).is_some_and(|h| h.army.clone().add(&lair.unit, 1));
    if !room {
        line(ui, "The army has no free slot for them.", 160.0, SMALL, style::BAD);
    } else if most < lair.available {
        line(ui, &format!("You can pay for {most}."), 160.0, SMALL, TAN);
    }

    let by = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 10 } else { 1 };
    let y = top + 190.0;
    if ui.button(ui.rect(x, y, 46.0, 40.0), "-", *count > 0) {
        *count = count.saturating_sub(by);
    }
    ui.title_centered(&count.to_string(), ui.rect(x + 56.0, y, 90.0, 40.0), 30.0, CREAM);
    if ui.button(ui.rect(x + 156.0, y, 46.0, 40.0), "+", *count < most) {
        *count = (*count + by).min(most);
    }
    if ui.button(ui.rect(x + 214.0, y, 90.0, 40.0), "Max", most > 0) {
        *count = most;
    }
    let total = lair.cost.scaled(i64::from(*count));
    line(ui, &format!("Total: {}", cost_text(&total)), 262.0, SMALL, CREAM);
    let at = ui.rect(x, top + 290.0, 0.0, 0.0);
    ui.text("Shift steps by ten.", at.x, at.y, TINY, style::faded(TAN, 0.8));

    let close = ui.button(ui.rect(left + 120.0, top + H - 70.0, 180.0, 44.0), "Close", true);
    if ui.button(ui.rect(left + 340.0, top + H - 70.0, 180.0, 44.0), "Recruit", *count > 0) {
        return match session.recruit_from_lair(hero, *count) {
            Ok(()) => {
                cue(Sfx::Gold);
                (false, None)
            }
            Err(e) => {
                cue(Sfx::Error);
                (true, Some(error_text(&session.content, &e)))
            }
        };
    }
    if close || is_key_pressed(KeyCode::Escape) {
        cue(Sfx::Page);
        return (false, None);
    }
    (true, None)
}

/// Guards offering to join: welcome them or fight; Escape leaves them be. Returns a notice
/// when the answer could not be carried out.
pub fn join_offer(ui: &mut Ui, session: &mut GameSession) -> Option<String> {
    let offer = session.guard_offer.clone()?;
    let name = unit_name(session, &offer.unit);
    let hero_name = session.hero_name(offer.hero);
    let first = hero_name.split_whitespace().next().unwrap_or(&hero_name).to_string();
    let room = session.world.hero(offer.hero).is_some_and(|h| h.army.clone().add(&offer.unit, offer.count));
    let welcome = if room {
        vec![format!("{} {name} join {first}'s army,", offer.count), "for nothing.".into()]
    } else {
        vec!["The army has no free slot.".into(), "Make room first.".into()]
    };
    let cards = [
        choice::Card { title: "Welcome them", lines: welcome, key: KeyCode::Key1, key_name: "1" },
        choice::Card { title: "Fight them", lines: vec!["Attack anyway, for the".into(), "experience.".into()], key: KeyCode::Key2, key_name: "2" },
    ];
    let def = session.world.hero(offer.hero).map(|h| h.def.clone());
    let context = format!("Awed by {first}'s army, {} {name} offer to join. Esc leaves them be.", offer.count);
    let picked = choice::two_cards(ui, def.as_ref(), "Guards offer to join", &context, cards);
    let answer = match picked {
        Some(0) => JoinAnswer::Accept,
        Some(_) => JoinAnswer::Fight,
        None if is_key_pressed(KeyCode::Escape) => JoinAnswer::Leave,
        None => return None,
    };
    match session.answer_offer(answer) {
        Ok(()) => {
            cue(if answer == JoinAnswer::Accept { Sfx::Spell } else { Sfx::Page });
            None
        }
        Err(e) => {
            cue(Sfx::Error);
            Some(error_text(&session.content, &e))
        }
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
        GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap()
    }

    #[test]
    fn guards_say_how_many_and_how_they_measure_up() {
        let s = session();
        let hero = s.world.heroes[0].clone();
        let unit = hero.army.stacks().next().unwrap().unit.clone();
        let few = guard_lines(&s, &unit, 2, Some(&hero));
        assert!(few[0].starts_with("A handful of "), "{few:?}");
        assert!(few[1].starts_with("Looks weak to "), "{few:?}");
        let swarm = guard_lines(&s, &unit, 500, Some(&hero));
        assert!(swarm[0].starts_with("A myriad of "));
        assert!(swarm[1].starts_with("Looks deadly"));
        assert_eq!(guard_lines(&s, &unit, 10, None)[1], "Guards the ground around");
    }

    #[test]
    fn a_relic_names_its_artifact_and_bonus() {
        let s = session();
        let def = s.content.artifacts.iter().find(|a| a.bonus.might > 0).unwrap();
        let lines = describe(&s, &MapObject::Relic { artifact: def.id.clone() }, None);
        assert_eq!(lines[0], def.name);
        assert!(lines[1].contains(&format!("+{} might", def.bonus.might)), "{lines:?}");
    }
}
