//! The town screen: the view of the town and its armies, with construction, recruiting and
//! hiring beside it. The layout follows the window's shape.

use super::shipyard;
use super::cards::{self, Count};
use super::inspect;
use super::format::{building_name, cost_text, error_text, max_recruit, resource_name};
use super::theme::{cost_row, resource_strip};
use super::widgets::{snap, two_lines, Ui, BODY, SMALL, TINY};
use super::{go, market, paint, spells, town_scene, transfer, Game, State};
use crate::app::Screen;
use crate::audio::{cue, Sfx};
use crate::style::{self, BAD, CREAM, GOLD, GOOD, TAN};
use macroquad::prelude::*;
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{Army, BuildingId, HeroId, MachineKind, ResourceKind, Resources, TownId, UnitId, UnitStats};
use realm_game::GameSession;
use realm_town::{can_build, BuildError, Town};
use std::collections::HashMap;

/// Widths and heights in design units.
const SIDE_W: f32 = 456.0;
const ARMY_H: f32 = 134.0;
const GAP: f32 = 8.0;
const STRIP_H: f32 = 56.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Build,
    Recruit,
    Spells,
    /// Only once the town has a Forge Yard.
    Forge,
}

#[derive(Default)]
pub struct TownState {
    /// Chosen recruit numbers for the town on show.
    counts: HashMap<UnitId, u32>,
    shown: Option<TownId>,
    tab: Tab,
    /// The dwelling tier picked in the town picture.
    picked: Option<u8>,
    /// The market dialog, while open.
    market: Option<market::Dialog>,
    /// A card opened by a click in the town picture, shown until the next click.
    card: Option<inspect::Card>,
}

impl TownState {
    /// The town's recruiting tab, open (for the self-check demos).
    pub fn recruiting(town: TownId) -> Self {
        Self { shown: Some(town), tab: Tab::Recruit, ..Default::default() }
    }

    /// The town's Forge Yard tab, open (for the self-check demos).
    pub fn forging(town: TownId) -> Self {
        Self { shown: Some(town), tab: Tab::Forge, ..Default::default() }
    }
}

enum Command {
    Build(BuildingId),
    BuildBoat,
    Recruit(UnitId, u32),
    Hire,
    BuyMachine(HeroId, MachineKind),
    /// The stack in this slot of the hero's army goes to the garrison, or the other way.
    Move { hero: HeroId, slot: usize, to_garrison: bool },
    Trade { give: ResourceKind, get: ResourceKind, amount: i64 },
    TakeAll(HeroId),
    LeaveAllButOne(HeroId),
    /// Upgrade every stack in town that can be.
    UpgradeAll,
    /// A click that cannot do anything, answered with the reason.
    Explain(&'static str),
}

/// Where the parts of the screen go, in design units, for a window of `size`.
#[derive(Clone, Copy, Debug)]
struct Layout {
    strip: Rect,
    scene: Rect,
    armies: Rect,
    side: Rect,
}

fn layout(size: Vec2) -> Layout {
    let top = GAP + STRIP_H + GAP;
    let left_w = size.x - SIDE_W - 3.0 * GAP;
    let scene_h = size.y - top - ARMY_H - 2.0 * GAP;
    Layout {
        strip: Rect::new(GAP, GAP, size.x - 2.0 * GAP, STRIP_H),
        scene: Rect::new(GAP, top, left_w, scene_h),
        armies: Rect::new(GAP, top + scene_h + GAP, left_w, ARMY_H),
        side: Rect::new(size.x - SIDE_W - GAP, top, SIDE_W, size.y - top - GAP),
    }
}

pub fn frame(app: &mut Game, state: &mut State, ui: &mut Ui, id: TownId) {
    let Some(session) = &mut *app.session else {
        go(app, Screen::MainMenu);
        return;
    };
    let me = session.world.current_player;
    let Some(town) = session.town(id).filter(|t| t.owner == Some(me)) else {
        go(app, Screen::Adventure);
        return;
    };
    if state.town.shown != Some(id) {
        state.town = TownState { shown: Some(id), ..Default::default() };
    }
    // While the market is open nothing beneath it answers.
    let beneath = state.town.market.is_some().then(|| ui.shield());
    let parts = layout(ui.window());
    let place = |ui: &Ui, r: Rect| ui.rect(r.x, r.y, r.w, r.h);

    let player = session.current_player();
    resource_strip(ui, place(ui, parts.strip), player.id, &town.name, &player.resources);
    let picture = place(ui, parts.scene);
    // An open card covers the screen: nothing beneath answers, and the next click anywhere
    // puts it away.
    let card_open = state.town.card.is_some() && state.town.market.is_none();
    let card_pointer = card_open.then(|| ui.shield());
    let mut scene_hire = false;
    let mut scene_ledger = false;
    match town_scene::draw(ui, session, town, picture) {
        Some(town_scene::Action::Recruit(tier)) => {
            state.town.tab = Tab::Recruit;
            state.town.picked = Some(tier);
            cue(Sfx::Page);
        }
        Some(town_scene::Action::Build) => {
            state.town.tab = Tab::Build;
            cue(Sfx::Page);
        }
        Some(town_scene::Action::Spells) => {
            state.town.tab = Tab::Spells;
            cue(Sfx::Page);
        }
        Some(town_scene::Action::Forge) => {
            state.town.tab = Tab::Forge;
            cue(Sfx::Page);
        }
        Some(town_scene::Action::Market) => {
            state.town.market = Some(market::Dialog::default());
            cue(Sfx::Page);
        }
        Some(town_scene::Action::Hire) => scene_hire = true,
        Some(town_scene::Action::Ledger) => scene_ledger = true,
        Some(town_scene::Action::Card(card)) => {
            state.town.card = Some(*card);
            cue(Sfx::Page);
        }
        None => {}
    }
    let moved = armies(ui, session, town, parts.armies);

    let side = parts.side;
    ui.panel(place(ui, side));
    let (x, w) = (side.x + 14.0, side.w - 28.0);
    let half = (w - GAP) / 2.0;
    let waiting: u32 = town.available.iter().map(|(_, n)| *n).sum();
    let forge = session.has_forge_yard(id);
    let recruit_label = if waiting > 0 { format!("Recruit ({waiting})") } else { "Recruit".to_string() };
    let mut tabs = vec![(Tab::Build, "Build"), (Tab::Recruit, recruit_label.as_str()), (Tab::Spells, "Spells")];
    if forge {
        tabs.push((Tab::Forge, "Forge"));
    } else if state.town.tab == Tab::Forge {
        state.town.tab = Tab::Build;
    }
    // Four tabs share the row in a smaller hand, each as wide as its label needs plus an
    // even share of what is left.
    let (size, gap) = if tabs.len() > 3 { (SMALL, 5.0) } else { (BODY, GAP) };
    let labels: Vec<&str> = tabs.iter().map(|(_, label)| *label).collect();
    let widths = tab_widths(&labels, w, gap, |label| ui.width_of(label, size) / ui.s(1.0));
    let mut tab_x = x;
    for ((tab, label), tab_w) in tabs.into_iter().zip(widths) {
        let r = ui.rect(tab_x, side.y + 14.0, tab_w, 42.0);
        if ui.choice_sized(r, label, state.town.tab == tab, size) {
            state.town.tab = tab;
        }
        tab_x += tab_w + gap;
    }
    let list = Rect::new(x, side.y + 66.0, w, side.h - 66.0 - 68.0);
    let command = match state.town.tab {
        Tab::Build => build_list(ui, session, town, list),
        Tab::Recruit => recruit_list(ui, session, town, &mut state.town, list),
        Tab::Spells => {
            guild_list(ui, session, town, list);
            None
        }
        Tab::Forge => forge_list(ui, session, town, list),
    };

    let foot = side.bottom() - 58.0;
    let trading = session.markets_owned(me) > 0;
    let hire_at = if trading { ui.rect(x, foot + 3.0, 178.0, 40.0) } else { ui.rect(x, foot, half, 44.0) };
    let (hire, open_market, back) = if trading {
        let (wide, narrow) = (178.0, (w - 178.0 - 2.0 * GAP) / 2.0);
        (
            ui.button(hire_at, "Hire Hero (2500g)", true),
            ui.button(ui.rect(x + wide + GAP, foot + 3.0, narrow, 40.0), "Market", true),
            ui.button(ui.rect(x + wide + narrow + 2.0 * GAP, foot + 3.0, narrow, 40.0), "Back", true),
        )
    } else {
        (
            ui.button(hire_at, "Hire Hero (2500g)", true),
            false,
            ui.button(ui.rect(x + half + GAP, foot, half, 44.0), "Back to map", true),
        )
    };

    if ui.hovered(hire_at) {
        // Who the tavern would send, and what they are known for.
        if let Some(def) = session.next_hire(id) {
            let name = session.content.hero(&def).map_or_else(|| def.to_string(), |d| d.name.clone());
            let mut lines = vec![format!("{name} would join")];
            if let Some([title, skill, perk]) = session.specialty_lines(&def) {
                lines.extend([format!("Specialty: {title}"), skill, perk]);
            }
            lines.push("Needs a tavern and 2500 gold".to_string());
            ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
        }
    }
    let mut command = moved.or(command).or((hire || scene_hire).then_some(Command::Hire));
    let mut leave = back;
    if let Some(pointer) = beneath {
        ui.unshield(pointer);
        leave = false;
        command = None;
        if let Some(deal) = &mut state.town.market {
            match market::draw(ui, session, me, deal) {
                market::Outcome::Open => {}
                market::Outcome::Close => {
                    state.town.market = None;
                    cue(Sfx::Page);
                }
                market::Outcome::Trade { give, get, amount } => {
                    deal.lots = 0;
                    command = Some(Command::Trade { give, get, amount });
                }
            }
        }
    } else {
        if open_market {
            state.town.market = Some(market::Dialog::default());
            cue(Sfx::Page);
        }
        leave |= is_key_pressed(KeyCode::Escape);
    }
    if card_open {
        // The card lies over everything; a click or Escape only puts it away.
        if let Some(card) = &state.town.card {
            inspect::draw_centred(ui, card, picture);
        }
        if let Some(pointer) = card_pointer {
            ui.unshield(pointer);
        }
        if ui.click || is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right) {
            state.town.card = None;
            ui.click = false;
        }
        leave = false;
        command = None;
    }

    match command {
        Some(command) => run(app, state, id, command),
        // The Rumor Hall: back to the map with the Whisper Ledger open.
        None if scene_ledger => {
            if let Some(session) = &*app.session {
                state.adventure.ledger_now(session);
            }
            go(app, Screen::Adventure);
        }
        None if leave => go(app, Screen::Adventure),
        None => {}
    }
}

fn run(app: &mut Game, state: &mut State, town: TownId, command: Command) {
    let Some(session) = &mut *app.session else { return };
    let sound = match &command {
        Command::Build(_) => Sfx::Build,
        Command::Recruit(..) | Command::Hire | Command::UpgradeAll => Sfx::Recruit,
        Command::BuyMachine(..) => Sfx::Build,
        Command::Trade { .. } => Sfx::Gold,
        Command::Explain(_) => Sfx::Error,
        _ => Sfx::Click,
    };
    let result = match command {
        Command::Build(building) => session.build(town, &building).map(|()| None),
        Command::BuildBoat => session.build_boat(town).map(|_| Some("A new boat floats by the town.".to_string())),
        Command::Recruit(unit, count) => session.recruit(town, &unit, count).map(|()| {
            state.town.counts.remove(&unit);
            None
        }),
        Command::Hire => session.hire_hero(town).map(|hero| {
            state.adventure.select(session, hero);
            Some(format!("{} joins your cause.", session.hero_name(hero)))
        }),
        Command::BuyMachine(hero, kind) => session.buy_machine(hero, kind).map(|()| {
            Some(format!("{} takes a {} from the Forge Yard.", session.hero_name(hero), kind.name()))
        }),
        Command::Move { hero, slot, to_garrison } => session.move_stack(hero, slot, to_garrison).map(|()| None),
        Command::TakeAll(hero) => transfer::take_all(session, hero),
        Command::LeaveAllButOne(hero) => transfer::leave_all_but_one(session, hero).map(|()| None),
        Command::UpgradeAll => match session.upgrade_all(town) {
            0 => Err(realm_game::GameError::Recruit(realm_town::RecruitError::CannotAfford)),
            1 => Ok(Some("Upgraded one stack.".to_string())),
            n => Ok(Some(format!("Upgraded {n} stacks."))),
        },
        Command::Explain(why) => Ok(Some(why.to_string())),
        Command::Trade { give, get, amount } => {
            let me = session.world.current_player;
            session.trade(me, give, get, amount).map(|done| {
                Some(format!(
                    "Traded {} {} for {} {}.",
                    done.paid,
                    resource_name(done.give).to_lowercase(),
                    done.received,
                    resource_name(done.get).to_lowercase()
                ))
            })
        }
    };
    cue(if result.is_ok() { sound } else { Sfx::Error });
    *app.notice = match result {
        Ok(message) => message,
        Err(e) => Some(error_text(&session.content, &e)),
    };
}

// --- Armies ----------------------------------------------------------------------------------

/// A count on a small dark plate in the lower right corner of `slot`.
fn count_tag(ui: &Ui, slot: Rect, count: u32) {
    let text = count.to_string();
    let w = ui.width_of(&text, SMALL) + ui.s(12.0);
    let r = snap(Rect::new(slot.right() - w - ui.s(3.0), slot.bottom() - ui.s(25.0), w, ui.s(22.0)));
    let dark = Color::new(0.06, 0.035, 0.025, 0.90);
    style::round_rect(r, ui.s(6.0), dark, dark);
    style::round_ring(r, ui.s(6.0), ui.line(1.2), style::BRASS, style::BRASS_DARK);
    ui.text_centered(&text, r, SMALL, CREAM);
}

/// What the pointer did to a row of army slots.
#[derive(Default)]
struct RowInput {
    tooltip: Option<Vec<String>>,
    /// The occupied slot clicked this frame.
    clicked: Option<usize>,
}

/// Six army slots filling `area` (design units). `action` says what a click on a stack
/// does, if it does anything; such stacks light up under the pointer.
fn army_row(ui: &mut Ui, content: &Content, army: Option<&Army>, action: Option<&str>, area: Rect) -> RowInput {
    let slot_w = (area.w - 5.0 * 4.0) / 6.0;
    let mut input = RowInput::default();
    for i in 0..6 {
        let cell = ui.rect(area.x + i as f32 * (slot_w + 4.0), area.y, slot_w, area.h);
        ui.row(cell);
        let Some(stack) = army.and_then(|a| a.slots.get(i)).and_then(Option::as_ref) else { continue };
        let hovered = ui.hovered(cell);
        if hovered && action.is_some() {
            let glow = Color::new(1.0, 0.80, 0.34, 0.22);
            style::round_rect(cell, ui.s(6.0), glow, glow);
        }
        let picture = Rect::new(cell.x + ui.s(3.0), cell.y + ui.s(3.0), cell.w - ui.s(6.0), cell.h - ui.s(6.0));
        paint::unit(ui, &stack.unit, picture);
        count_tag(ui, cell, stack.count);
        inspect::offer(ui, cell, || content.unit(&stack.unit).map(|u| cards::unit(content, u, Count::Exact(stack.count))));
        if hovered {
            if action.is_some() {
                style::gold_edge(cell, ui.line(1.6));
            }
            let name = content.unit(&stack.unit).map_or_else(|| stack.unit.to_string(), |u| u.name.clone());
            let mut lines = vec![format!("{} x {name}", stack.count)];
            lines.extend(action.map(str::to_string));
            input.tooltip = Some(lines);
        }
        if ui.take_click(cell) {
            input.clicked = Some(i);
        }
    }
    input
}

/// The garrison and the visiting hero's army, with the means to move troops between them.
fn armies(ui: &mut Ui, session: &GameSession, town: &Town, area: Rect) -> Option<Command> {
    ui.panel(ui.rect(area.x, area.y, area.w, area.h));
    let half = (area.w - 14.0 * 2.0 - 18.0) / 2.0;
    let left = area.x + 14.0;
    let right = left + half + 18.0;
    let top = area.y + 11.0;
    let visitor = session
        .world
        .heroes
        .iter()
        .find(|h| h.position == town.position && Some(h.owner) == town.owner);
    let mut command = None;

    // Each header: a title, a word about the row and its button.
    const BUTTON: f32 = 148.0;
    let header = |ui: &mut Ui, x: f32, title: &str, hint: &str, button: Option<(&str, bool)>| -> bool {
        let at = ui.rect(x, top, half, 28.0);
        let room = half - if button.is_some() { BUTTON + 8.0 } else { 0.0 };
        ui.heading(title, at.x + ui.s(2.0), at.y + ui.s(21.0), BODY, ui.s(room - 4.0));
        let used = ui.title_width(title, BODY) + ui.s(14.0) + ui.width_of(hint, TINY);
        if used <= ui.s(room) {
            ui.text_right(hint, at.x + ui.s(room), at.y + ui.s(20.0), TINY, TAN);
        }
        button.is_some_and(|(label, ready)| ui.button(ui.rect(x + half - BUTTON, top, BUTTON, 27.0), label, ready))
    };

    let has_garrison = town.garrison.stacks().next().is_some();
    let take = visitor.map(|_| ("Take all", has_garrison));
    let garrison_hint = if visitor.is_none() { "Recruits join here" } else { "" };
    if header(ui, left, "Garrison", garrison_hint, take) {
        command = visitor.map(|h| Command::TakeAll(h.id));
    }
    if let Some(hero) = visitor {
        let me = session.world.current_player;
        inspect::offer(ui, ui.rect(right, top, half - BUTTON - 8.0, 28.0), || Some(cards::hero(session, hero, me)));
    }
    let title = visitor.map_or_else(|| "No visiting hero".to_string(), |h| session.hero_name(h.id));
    let spare = visitor.map(|h| ("Leave all but one", h.army.stacks().count() > 1));
    let visitor_hint = if visitor.is_some() { "Recruits join" } else { "" };
    if header(ui, right, &title, visitor_hint, spare) {
        command = visitor.map(|h| Command::LeaveAllButOne(h.id));
    }

    let row = |x: f32| Rect::new(x, top + 33.0, half, area.h - 22.0 - 33.0);
    let to_hero = visitor.map(|_| "Click to give to the visiting hero");
    let garrison = army_row(ui, &session.content, Some(&town.garrison), to_hero, row(left));
    if let Some(slot) = garrison.clicked {
        command = Some(match visitor {
            Some(hero) => Command::Move { hero: hero.id, slot, to_garrison: false },
            None => Command::Explain("Bring a hero to this town to take the garrison along."),
        });
    }
    let to_town = visitor.map(|_| "Click to leave in the garrison");
    let visiting = army_row(ui, &session.content, visitor.map(|h| &h.army), to_town, row(right));
    if let (Some(slot), Some(hero)) = (visiting.clicked, visitor) {
        command = Some(Command::Move { hero: hero.id, slot, to_garrison: true });
    }

    let line = ui.rect(right - 9.0, area.y + 16.0, 1.0, area.h - 32.0);
    draw_rectangle(line.x, line.y, ui.line(1.5), line.h, style::faded(style::BRASS, 0.5));
    if let Some(lines) = garrison.tooltip.or(visiting.tooltip) {
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
    command
}

// --- Magic -----------------------------------------------------------------------------------

/// The spell guild building of `level`.
fn guild_name(content: &Content, level: u8) -> Option<&str> {
    content
        .buildings
        .iter()
        .find(|b| b.effect == BuildingEffect::SpellGuild { level })
        .map(|b| b.name.as_str())
}

/// The heading over one circle of the guild's spells.
fn circle_heading(content: &Content, level: u8, taught: bool) -> String {
    let circle = format!("Circle {}", spells::numeral(level));
    match guild_name(content, level) {
        _ if taught => format!("{circle}  -  taught here"),
        Some(name) => format!("{circle}  -  build the {name}"),
        None => circle,
    }
}

/// The guild's spells: every circle it teaches, and a look at the next one.
fn guild_list(ui: &Ui, session: &GameSession, town: &Town, area: Rect) {
    const HEAD: f32 = 27.0;
    let level = session.guild_level(town.id);
    let circles: Vec<(u8, Vec<_>)> = (1..=4)
        .take_while(|&circle| circle <= level + 1)
        .map(|circle| (circle, spells::in_book_order(&session.content, &session.guild_spells(town.id, circle))))
        .filter(|(_, offered)| !offered.is_empty())
        .collect();
    // Room for the largest guild: seven cards under four headings, and a closing line.
    let card_h = ((area.h - 4.0 * HEAD - 7.0 * 5.0 - 28.0) / 7.0).min(80.0);
    let mut y = area.y;
    for (circle, offered) in &circles {
        let taught = *circle <= level;
        let at = ui.rect(area.x + 2.0, y + 19.0, 0.0, 0.0);
        let text = circle_heading(&session.content, *circle, taught);
        ui.text_fit(&text, at.x, at.y, SMALL, if taught { GOLD } else { TAN }, ui.s(area.w - 4.0));
        y += HEAD;
        for spell in offered {
            spells::card(ui, spell, ui.rect(area.x, y, area.w, card_h), taught);
            y += card_h + 5.0;
        }
    }
    let note = if level == 0 {
        "No guild yet. Heroes learn its spells by standing here."
    } else {
        "The offer changes each week. Heroes here learn what is taught."
    };
    ui.text_centered(note, ui.rect(area.x, area.bottom() - 24.0, area.w, 22.0), TINY, TAN);
}

// --- Construction ----------------------------------------------------------------------------

/// How a building in the list stands.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Standing {
    Built,
    Ready,
    /// Allowed but for money, or because the town has built already.
    Waiting(&'static str),
    Locked(Vec<BuildingId>),
}

fn standing(town: &Town, building: &BuildingDef, check: &Result<(), BuildError>) -> Standing {
    if town.has_building(&building.id) {
        return Standing::Built;
    }
    let missing: Vec<_> = building.requires.iter().filter(|b| !town.has_building(b)).cloned().collect();
    if !missing.is_empty() {
        return Standing::Locked(missing);
    }
    match check {
        Ok(()) => Standing::Ready,
        Err(BuildError::AlreadyBuiltToday) => Standing::Waiting("Tomorrow"),
        Err(_) => Standing::Waiting("Build"),
    }
}

/// The art of a building; failing that, a dwelling's creature or the building's initial.
fn thumbnail(ui: &Ui, content: &Content, town: &Town, building: &BuildingDef, r: Rect) {
    let key = town_scene::plot_key(&building.effect);
    let painted = key.and_then(|k| ui.art.building(&town.faction, &k));
    let dweller = match building.effect {
        BuildingEffect::Dwelling { tier } => {
            content.units.iter().find(|u| u.faction == town.faction && u.tier == tier)
        }
        BuildingEffect::DwellingUpgrade { tier, .. } => content
            .units
            .iter()
            .find(|u| u.faction == town.faction && u.tier == tier)
            .and_then(|u| content.upgrade_of(&u.id)),
        _ => None,
    };
    match (painted, dweller) {
        (None, Some(unit)) => paint::unit(ui, &unit.id, r),
        (painted, _) => paint::fit(ui, painted, &building.name, r),
    }
}

fn check_mark(ui: &Ui, at: Vec2) {
    let points = [at + vec2(-ui.s(5.0), 0.0), at + vec2(-ui.s(1.0), ui.s(4.0)), at + vec2(ui.s(7.0), -ui.s(6.0))];
    for pair in points.windows(2) {
        draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, ui.s(3.0), GOOD);
    }
}

fn padlock(ui: &Ui, centre: Vec2) {
    let dark = style::OUTLINE;
    draw_circle_lines(centre.x, centre.y - ui.s(4.0), ui.s(5.5), ui.s(3.0), style::BRASS);
    let body = Rect::new(centre.x - ui.s(8.0), centre.y - ui.s(3.0), ui.s(16.0), ui.s(13.0));
    style::round_rect(body, ui.s(3.0), style::BRASS, style::BRASS_DARK);
    style::round_ring(body, ui.s(3.0), ui.line(1.0), dark, dark);
    draw_circle(centre.x, centre.y + ui.s(3.0), ui.s(2.2), dark);
}

/// Widths of tabs filling `total` with `gap` between them: each gets its label's width
/// (`measure`) plus room for the button's edges, and the rest is shared evenly. When even
/// that does not fit, all are scaled down alike.
fn tab_widths(labels: &[&str], total: f32, gap: f32, measure: impl Fn(&str) -> f32) -> Vec<f32> {
    const EDGES: f32 = 22.0;
    let room = total - gap * labels.len().saturating_sub(1) as f32;
    let needs: Vec<f32> = labels.iter().map(|l| measure(l) + EDGES).collect();
    let need: f32 = needs.iter().sum();
    if need >= room {
        return needs.iter().map(|n| n * room / need).collect();
    }
    let extra = (room - need) / labels.len().max(1) as f32;
    needs.iter().map(|n| n + extra).collect()
}

/// What a fort does, in full.
fn fort_words(bonus: i32) -> String {
    format!("+{bonus} defense and a wall for the garrison or a hero defending the town")
}

/// What stone fortifications of `level` do, in full.
fn fortification_words(level: u8) -> String {
    let works = match level {
        1 => "stone walls and a gate",
        2 => "walls, a gate and an arrow tower",
        _ => "walls, a gate, three arrow towers and a moat",
    };
    format!("Attackers must lay siege: {works}")
}

/// What there is to say about a building beyond its name and price.
pub(super) fn effect_lines(session: &GameSession, town: TownId, building: &BuildingDef) -> Vec<String> {
    match building.effect {
        BuildingEffect::Fort { defense_bonus } => vec![fort_words(defense_bonus)],
        BuildingEffect::Fortification { level } => vec![fortification_words(level)],
        BuildingEffect::SpellGuild { level } => {
            let spells = spells::in_book_order(&session.content, &session.guild_spells(town, level));
            let names: Vec<_> = spells.iter().map(|s| s.name.as_str()).collect();
            vec![format!("Teaches {}", names.join(" and "))]
        }
        BuildingEffect::Shipyard => shipyard::words(),
        BuildingEffect::Market => vec!["Trade one resource for another; more markets, better rates".to_string()],
        BuildingEffect::ForgeYard => {
            let mut lines = vec!["Sells war machines to a hero in town:".to_string()];
            lines.extend(MachineKind::ALL.map(|k| format!("{} ({}g): {}", k.name(), k.cost(), k.effect())));
            lines
        }
        BuildingEffect::DwellingUpgrade { tier, growth_bonus } => {
            let content = &session.content;
            let Some(town) = session.town(town) else { return Vec::new() };
            let Some(base) = content.units_of(&town.faction).find(|u| u.tier == tier) else { return Vec::new() };
            let mut lines = Vec::new();
            if let Some(up) = content.upgrade_of(&base.id) {
                lines.push(format!("Recruits {} instead of {}", up.name, base.name));
                lines.push(stats_text(up));
                lines.push(format!("{} in town can be upgraded for the difference", base.name));
            }
            if growth_bonus > 0 {
                lines.push(format!("+{growth_bonus} creatures a week"));
            }
            lines
        }
        _ => Vec::new(),
    }
}

/// One building's card; returns whether its Build button was pressed.
fn building_card(
    ui: &mut Ui,
    content: &Content,
    town: &Town,
    building: &BuildingDef,
    state: &Standing,
    stock: &Resources,
    r: Rect,
) -> bool {
    ui.row(r);
    let radius = ui.s(6.0);
    let thumb = snap(Rect::new(r.x + ui.s(4.0), r.y + (r.h - ui.s(62.0)) / 2.0, ui.s(62.0), ui.s(62.0)));
    let (top, bottom) = match state {
        Standing::Built => (Color::new(0.24, 0.34, 0.15, 0.9), Color::new(0.12, 0.17, 0.08, 0.9)),
        Standing::Ready => (Color::new(0.42, 0.30, 0.13, 0.9), Color::new(0.22, 0.14, 0.07, 0.9)),
        _ => (Color::new(0.20, 0.16, 0.14, 0.9), Color::new(0.10, 0.08, 0.07, 0.9)),
    };
    style::round_rect(thumb, radius, top, bottom);
    thumbnail(ui, content, town, building, thumb);

    let x = thumb.right() + ui.s(7.0);
    let width = r.right() - x - ui.s(5.0);
    let name_colour = match state {
        Standing::Locked(_) => TAN,
        Standing::Ready => GOLD,
        _ => CREAM,
    };
    ui.text_fit(&building.name, x, r.y + ui.s(19.0), TINY, name_colour, width);
    let mut pressed = false;
    match state {
        // A built shipyard has its "Build boat" button there instead.
        Standing::Built if building.effect == BuildingEffect::Shipyard => {}
        Standing::Built => {
            // A fort says what it is worth.
            let fort = match building.effect {
                BuildingEffect::Fort { defense_bonus } => Some(format!("+{defense_bonus} defense, a wall")),
                BuildingEffect::Fortification { level: 1 } => Some("Siege walls".to_string()),
                BuildingEffect::Fortification { level: 2 } => Some("Walls and a tower".to_string()),
                BuildingEffect::Fortification { .. } => Some("Towers and a moat".to_string()),
                _ => None,
            };
            let mark = if fort.is_some() { 36.0 } else { 45.0 };
            check_mark(ui, vec2(x + ui.s(8.0), r.y + ui.s(mark)));
            ui.text("Built", x + ui.s(22.0), r.y + ui.s(mark + 5.0), SMALL, GOOD);
            if let Some(fort) = fort {
                ui.text_fit(&fort, x, r.y + ui.s(61.0), TINY, CREAM, width);
            }
        }
        Standing::Ready | Standing::Waiting(_) => {
            // A long list makes short cards: the price moves up and the button shrinks.
            let (price, button_h, under) = if r.h < ui.s(72.0) { (30.0, 20.0, 2.0) } else { (34.0, 24.0, 4.0) };
            cost_row(ui, &building.cost, stock, x - ui.s(1.0), r.y + ui.s(price));
            let ready = *state == Standing::Ready;
            let label = match state {
                Standing::Waiting(label) => label,
                _ => "Build",
            };
            let button = snap(Rect::new(r.right() - ui.s(92.0), r.bottom() - ui.s(button_h + under), ui.s(86.0), ui.s(button_h)));
            pressed = ui.soft_button(button, label, ready);
        }
        Standing::Locked(missing) => {
            // Dimmed, locked, and why.
            style::round_rect(thumb, radius, Color::new(0.03, 0.02, 0.02, 0.55), Color::new(0.03, 0.02, 0.02, 0.55));
            padlock(ui, thumb.center());
            let names: Vec<_> = missing.iter().map(|b| building_name(content, b)).collect();
            let (first, second) = two_lines(ui, &format!("Needs {}", names.join(", ")), TINY, width);
            ui.text_fit(&first, x, r.y + ui.s(42.0), TINY, BAD, width);
            ui.text_fit(&second, x, r.y + ui.s(60.0), TINY, BAD, width);
        }
    }
    let ring = match state {
        Standing::Ready => Some((GOLD, style::BRASS_DARK)),
        Standing::Built => Some((Color::new(0.50, 0.68, 0.30, 0.8), Color::new(0.26, 0.36, 0.16, 0.8))),
        _ => None,
    };
    if let Some((top, bottom)) = ring {
        style::round_ring(r, radius, ui.line(1.5), top, bottom);
    }
    pressed
}

fn build_list(ui: &mut Ui, session: &GameSession, town: &Town, area: Rect) -> Option<Command> {
    let content = &session.content;
    let mut offered = offered_buildings(content, town);
    offered.retain(|b| shipyard::offered(session, town, b));
    let lines = offered.len().div_ceil(2).max(1);
    let pitch = (area.h / lines as f32).min(84.0);
    let card_w = (area.w - 6.0) / 2.0;
    let stock = session.current_player().resources;
    let rules = session.rules();
    let mut command = None;
    let mut hovered = None;
    for (i, building) in offered.iter().enumerate() {
        let (column, line) = ((i % 2) as f32, (i / 2) as f32);
        let r = ui.rect(area.x + column * (card_w + 6.0), area.y + line * pitch, card_w, pitch - 5.0);
        let check = can_build(town, &building.id, &stock, &rules);
        let state = standing(town, building, &check);
        if building_card(ui, content, town, building, &state, &stock, r) {
            command = Some(Command::Build(building.id.clone()));
        }
        if shipyard::boat_button(ui, session, town, building, r) {
            command = Some(Command::BuildBoat);
        }
        inspect::offer(ui, r, || {
            let mut card = cards::building(session, town, building, effect_lines(session, town.id, building));
            if state != Standing::Built && town.built_today {
                card.note = "This town has already built today: tomorrow.".to_string();
            } else if state == Standing::Ready {
                card.note = "Everything it needs is in place.".to_string();
            }
            Some(card)
        });
        if ui.hovered(r) {
            let mut lines = vec![building.name.clone(), format!("Cost: {}", cost_text(&building.cost))];
            lines.extend(effect_lines(session, town.id, building));
            if let Standing::Locked(missing) = &state {
                let names: Vec<_> = missing.iter().map(|b| building_name(content, b)).collect();
                lines.push(format!("Needs {}", names.join(", ")));
            } else if town.built_today && state != Standing::Built {
                lines.push("This town has already built today.".to_string());
            }
            hovered = Some(lines);
        }
    }
    if let Some(lines) = hovered {
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
    command
}

/// The buildings the town lists. A dwelling's upgrade takes the dwelling's place once the
/// dwelling stands, so the list stays the same length.
fn offered_buildings<'a>(content: &'a Content, town: &Town) -> Vec<&'a BuildingDef> {
    let upgrade_of = |dwelling: &BuildingDef| {
        content.buildings.iter().find(|u| {
            matches!((u.effect, dwelling.effect), (BuildingEffect::DwellingUpgrade { tier, .. }, BuildingEffect::Dwelling { tier: d }) if tier == d)
                && u.faction == dwelling.faction
                && u.requires.contains(&dwelling.id)
        })
    };
    content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref().is_none_or(|f| f == &town.faction))
        .filter(|b| !matches!(b.effect, BuildingEffect::DwellingUpgrade { .. }))
        .map(|b| match upgrade_of(b) {
            Some(up) if town.has_building(&b.id) => up,
            _ => b,
        })
        .collect()
}

// --- Forge Yard ------------------------------------------------------------------------------

/// The war machines on sale, one card each, for the hero standing in town.
fn forge_list(ui: &mut Ui, session: &GameSession, town: &Town, area: Rect) -> Option<Command> {
    let visitor = session
        .world
        .heroes
        .iter()
        .find(|h| h.position == town.position && Some(h.owner) == town.owner);
    let gold = session.current_player().resources.gold;
    let intro = ui.rect(area.x, area.y, area.w, 40.0);
    let words = match visitor {
        Some(h) => format!("War machines for {}. Each fights at the back of the field.", session.hero_name(h.id)),
        None => "A hero must stand in town to take war machines.".to_string(),
    };
    let (first, second) = two_lines(ui, &words, TINY, intro.w);
    ui.text_fit(&first, intro.x, intro.y + ui.s(14.0), TINY, TAN, intro.w);
    ui.text_fit(&second, intro.x, intro.y + ui.s(32.0), TINY, TAN, intro.w);
    let mut command = None;
    for (i, kind) in MachineKind::ALL.into_iter().enumerate() {
        let r = ui.rect(area.x, area.y + 48.0 + i as f32 * 96.0, area.w, 90.0);
        ui.row(r);
        let thumb = snap(Rect::new(r.x + ui.s(5.0), r.y + ui.s(5.0), ui.s(80.0), r.h - ui.s(10.0)));
        style::round_rect(thumb, ui.s(6.0), Color::new(0.42, 0.30, 0.13, 0.9), Color::new(0.22, 0.14, 0.07, 0.9));
        crate::machine_art::draw_with(ui.art, kind, vec2(thumb.center().x, thumb.bottom() - ui.s(8.0)), thumb.h * 0.72, false);
        let x = thumb.right() + ui.s(10.0);
        let width = r.right() - x - ui.s(8.0);
        ui.text_fit(kind.name(), x, r.y + ui.s(22.0), BODY, GOLD, width);
        ui.text_fit(kind.effect(), x, r.y + ui.s(44.0), TINY, CREAM, width);
        let stats = realm_combat::machine_stats(kind);
        ui.text_fit(&format!("{} health", stats.hit_points), x, r.y + ui.s(62.0), TINY, TAN, width);
        let owned = visitor.is_some_and(|h| h.machines.contains(&kind));
        let button = snap(Rect::new(r.right() - ui.s(124.0), r.bottom() - ui.s(32.0), ui.s(116.0), ui.s(26.0)));
        if owned {
            ui.text_right("In the baggage", button.right(), button.y + ui.s(18.0), SMALL, GOOD);
            continue;
        }
        let label = format!("Buy {}g", kind.cost());
        let ready = visitor.is_some() && gold >= kind.cost();
        if ui.soft_button(button, &label, ready) {
            command = Some(match visitor {
                Some(h) if ready => Command::BuyMachine(h.id, kind),
                Some(_) => Command::Explain("Not enough gold."),
                None => Command::Explain("A hero must stand in town to take war machines."),
            });
        }
    }
    command
}

// --- Recruitment -----------------------------------------------------------------------------

fn stats_text(unit: &UnitStats) -> String {
    format!(
        "Atk {}   Def {}   Dmg {}-{}   HP {}   Spd {}",
        unit.attack, unit.defense, unit.damage_min, unit.damage_max, unit.hit_points, unit.speed
    )
}

/// Each creature of the town's faction whose dwelling is not built, weakest first, with
/// that dwelling's name.
fn unbuilt_dwellings<'a>(content: &'a Content, town: &Town) -> Vec<(&'a UnitStats, &'a str)> {
    let mut missing: Vec<(&UnitStats, &str)> = content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref() == Some(&town.faction) && !town.has_building(&b.id))
        .filter_map(|b| match b.effect {
            BuildingEffect::Dwelling { tier } => content
                .units
                .iter()
                .find(|u| u.faction == town.faction && u.tier == tier)
                .map(|u| (u, b.name.as_str())),
            _ => None,
        })
        .collect();
    missing.sort_by_key(|(u, _)| u.tier);
    missing
}

/// A dimmed row for a creature that cannot be had here yet (`r` in design units).
fn locked_row(ui: &Ui, content: &Content, unit: &UnitStats, dwelling: &str, r: Rect) {
    let outer = ui.rect(r.x, r.y, r.w, r.h);
    inspect::offer(ui, outer, || {
        let mut card = cards::unit(content, unit, Count::Kind);
        card.note = format!("Build the {dwelling} to recruit them here");
        Some(card)
    });
    ui.row(outer);
    let portrait = ui.rect(r.x + 4.0, r.y + 4.0, r.h - 8.0, r.h - 8.0);
    paint::unit(ui, &unit.id, portrait);
    let veil = Color::new(0.04, 0.025, 0.02, 0.72);
    style::round_rect(portrait, ui.s(7.0), veil, veil);
    padlock(ui, portrait.center());
    let at = ui.rect(r.x + r.h + 6.0, r.y + r.h * 0.45, 0.0, 0.0);
    let width = outer.right() - at.x - ui.s(8.0);
    ui.heading(&unit.name, at.x, at.y, BODY - 3.0, width);
    ui.text_fit(&format!("Build the {dwelling} to recruit"), at.x, at.y + ui.s(24.0), TINY, TAN, width);
}

fn recruit_list(
    ui: &mut Ui,
    session: &GameSession,
    town: &Town,
    state: &mut TownState,
    area: Rect,
) -> Option<Command> {
    // The pool drops emptied entries and appends new ones, so order it by strength. Where
    // the dwelling's upgrade stands, the better creature is recruited from the same pool.
    let mut pool: Vec<(&UnitStats, u32)> = town
        .available
        .iter()
        .filter_map(|(id, n)| Some((session.content.unit(&session.recruit_choice(town.id, id))?, *n)))
        .collect();
    pool.sort_by_key(|(u, _)| u.tier);
    // Stacks in town that the dwelling upgrades can improve: one button for all of them, in
    // the last row (squeezing the rows only when every creature is on offer).
    let upgradable = session.upgradable_stacks(town.id);
    let mut command = None;
    let mut rows = 7;
    let area = if upgradable.is_empty() {
        area
    } else {
        let cost = upgradable.iter().fold(Resources::default(), |sum, (_, _, c)| sum + *c);
        let bar = Rect::new(area.x, area.bottom() - 40.0, area.w, 36.0);
        let label = if session.current_player().resources.covers(&cost) {
            format!("Upgrade troops ({}): {}", upgradable.len(), cost_text(&cost))
        } else {
            format!("Upgrade troops: as many as you can pay for (all: {})", cost_text(&cost))
        };
        if ui.button(ui.rect(bar.x, bar.y, bar.w, bar.h), &label, true) {
            command = Some(Command::UpgradeAll);
        }
        if pool.len() < 7 {
            rows = 6;
            area
        } else {
            Rect::new(area.x, area.y, area.w, area.h - 46.0)
        }
    };
    let pitch = (area.h / 7.0).min(108.0);
    // Rows squeezed below their usual height leave out the stats line (the portrait's
    // tooltip still has it) and lift the price into its place.
    let lift = if pitch < 100.0 { 18.0 } else { 0.0 };
    // Below the creatures on offer: those still waiting for a dwelling.
    let missing = unbuilt_dwellings(&session.content, town);
    for (i, (unit, dwelling)) in missing.iter().enumerate().take(rows - pool.len().min(rows)) {
        let row = pool.len() + i;
        locked_row(ui, &session.content, unit, dwelling, Rect::new(area.x, area.y + row as f32 * pitch, area.w, pitch - 5.0));
    }
    let stock = session.current_player().resources;
    let mut hovered = None;
    for (i, (unit, waiting)) in pool.into_iter().take(7).enumerate() {
        let (x, y, h) = (area.x, area.y + i as f32 * pitch, pitch - 5.0);
        let r = ui.rect(x, y, area.w, h);
        ui.row(r);
        if state.picked == Some(unit.tier) {
            style::gold_edge(r, ui.line(2.0));
        }

        inspect::offer(ui, r, || {
            let mut card = cards::unit(&session.content, unit, Count::Kind);
            card.badge = Some(waiting.to_string());
            card.note = format!("{waiting} waiting to be recruited in {}", town.name.split(" (").next().unwrap_or(&town.name));
            Some(card)
        });
        let portrait = ui.rect(x + 4.0, y + 4.0, h - 8.0, h - 8.0);
        style::round_rect(portrait, ui.s(7.0), Color::new(0.45, 0.33, 0.22, 0.95), Color::new(0.14, 0.09, 0.07, 0.95));
        style::ground_shadow(vec2(portrait.center().x, portrait.bottom() - ui.s(8.0)), portrait.w * 0.34);
        paint::unit(ui, &unit.id, portrait);
        style::round_ring(portrait, ui.s(7.0), ui.line(2.0), style::GOLD, style::BRASS_DARK);
        if ui.hovered(portrait) {
            let mut lines = vec![unit.name.clone(), stats_text(unit)];
            if let Some(base) = session.content.base_of(&unit.id).and_then(|b| session.content.unit(b)) {
                lines.push(format!("Upgraded {}", base.name));
            }
            lines.extend(unit.abilities.iter().map(|a| format!("{a:?}")));
            if unit.shots > 0 {
                lines.push(format!("{} shots", unit.shots));
            }
            hovered = Some(lines);
        }

        let left = x + h + 6.0;
        let right = x + area.w - 6.0;
        let name = ui.rect(left, y + 21.0, 0.0, 0.0);
        let edge = ui.s(right);
        let waiting_text = format!("{waiting} waiting");
        let name_w = edge - name.x - ui.width_of(&waiting_text, TINY) - ui.s(10.0);
        ui.heading(&unit.name, name.x, name.y, BODY - 1.0, name_w);
        ui.text_right(&waiting_text, edge, name.y, TINY, CREAM);
        if lift == 0.0 {
            ui.text_fit(&stats_text(unit), name.x, ui.s(y + 40.0), TINY, TAN, edge - name.x);
        }

        let most = max_recruit(waiting, &unit.cost, &stock);
        let count = state.counts.entry(unit.id.clone()).or_insert(0);
        *count = (*count).min(waiting);
        let by = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 10 } else { 1 };
        // The price of one, or of the number chosen.
        let (label, price) = match *count {
            0 => ("Each", unit.cost),
            n => ("Total", unit.cost.scaled(i64::from(n))),
        };
        ui.text(label, name.x, ui.s(y + 58.0 - lift), TINY, TAN);
        cost_row(ui, &price, &stock, name.x + ui.s(42.0), ui.s(y + 53.0 - lift));

        let span = right - left;
        let cell = |ui: &Ui, from: f32, w: f32| ui.rect(left + from, y + h - 31.0, w, 26.0);
        if ui.button(cell(ui, 0.0, 34.0), "-", *count > 0) {
            *count = count.saturating_sub(by);
        }
        let number = cell(ui, 38.0, 48.0);
        ui.row(number);
        ui.text_centered(&count.to_string(), number, SMALL, CREAM);
        if ui.button(cell(ui, 90.0, 34.0), "+", *count < waiting) {
            *count = (*count + by).min(waiting);
        }
        if ui.button(cell(ui, 130.0, 62.0), "Max", true) {
            *count = most;
        }
        let ready = *count > 0 && *count <= most;
        if ui.soft_button(cell(ui, 200.0, span - 200.0), "Recruit", ready) && *count > 0 {
            command = Some(Command::Recruit(unit.id.clone(), *count));
        }
    }
    if let Some(lines) = hovered {
        ui.tooltip(&lines, Rect::new(0.0, 0.0, screen_width(), screen_height()));
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_fill_the_row_and_give_long_labels_more_room() {
        let measure = |l: &str| l.len() as f32 * 9.0;
        let widths = tab_widths(&["Build", "Recruit (12)", "Spells", "Forge"], 400.0, 5.0, measure);
        let sum: f32 = widths.iter().sum();
        assert!((sum + 15.0 - 400.0).abs() < 0.01, "{widths:?}");
        assert!(widths[1] > widths[0] && widths[1] >= measure("Recruit (12)") + 22.0);
        let tight = tab_widths(&["Build", "Recruit (12)"], 50.0, 5.0, measure);
        assert!((tight.iter().sum::<f32>() - 45.0).abs() < 0.01, "{tight:?}");
    }

    #[test]
    fn the_layout_fills_every_window_shape_without_overlap() {
        // 1280x800, 1440x900 and 1728x1000 windows, in design units.
        for size in [vec2(1440.0, 900.0), vec2(1555.2, 900.0), vec2(1440.0, 1000.0)] {
            let l = layout(size);
            for r in [l.strip, l.scene, l.armies, l.side] {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= size.x && r.bottom() <= size.y, "{r:?}");
            }
            assert!(l.scene.right() < l.side.x && l.armies.right() < l.side.x);
            assert!(l.scene.bottom() < l.armies.y && l.strip.bottom() < l.scene.y);
            // The picture takes at least half the screen.
            assert!(l.scene.w * l.scene.h >= size.x * size.y * 0.5, "{size:?}");
        }
    }

    #[test]
    fn each_circle_says_how_it_is_come_by() {
        let content = Content::load_embedded().unwrap();
        assert_eq!(circle_heading(&content, 1, true), "Circle I  -  taught here");
        assert_eq!(circle_heading(&content, 2, false), "Circle II  -  build the Scriptorium");
        assert_eq!(fort_words(2), "+2 defense and a wall for the garrison or a hero defending the town");
    }

    #[test]
    fn a_missing_requirement_locks_before_money_matters() {
        let content = Content::load_embedded().unwrap();
        let exchequer = content.building(&BuildingId::new("common.grand_exchequer")).unwrap();
        let town = Town::new(
            TownId(0),
            "Test",
            realm_core::FactionId::new("emberkin"),
            realm_core::Tile::new(0, 0),
            None,
        );
        let state = standing(&town, exchequer, &Err(BuildError::CannotAfford));
        assert_eq!(state, Standing::Locked(vec![BuildingId::new("common.hall_of_tithes")]));
        let fort = content.building(&BuildingId::new("common.fort")).unwrap();
        assert_eq!(standing(&town, fort, &Ok(())), Standing::Ready);
        assert_eq!(standing(&town, fort, &Err(BuildError::AlreadyBuiltToday)), Standing::Waiting("Tomorrow"));
    }
}
