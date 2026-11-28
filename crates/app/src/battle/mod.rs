//! The battle screen. Owned by `ui-battle`.
//!
//! [`frame`] reads input, drives the [`realm_game::GameSession`] and draws. `App` has no room
//! for screen state, so what must survive between frames is kept in a thread local here.

mod anim;
mod draw;
mod figures;
mod fx;
mod ground;
mod hud;
mod ink;
mod input;
mod layout;
mod paint;
mod panels;
mod siege;
mod skin;
#[cfg(test)]
mod testkit;
mod text;
mod theme;
mod token;
mod turns;
mod walls;

use crate::app::{App, Screen};
use crate::audio::{cue, Sfx};
use crate::settings::AnimationSpeed;
use anim::Animator;
use figures::Pictures;
use ink::Fonts;
use input::{click_action, command_step, key_command, Command, Mode, Step};
use layout::ScreenLayout;
use macroquad::prelude::*;
use panels::{action_buttons, command_at, continue_dialog, dialog, Button, Dialog};
use realm_combat::{Action, AttackKind, Battle, BattleEvent, BattleStack, Ending, Side};
use realm_core::{HeroDefId, HeroId, Hex, UnitId};
use realm_game::{GameSession, Opponent, PendingBattle};
use std::cell::RefCell;
use std::collections::VecDeque;
use text::Names;
use theme::Theme;

/// Pause between two of the computer's actions, in seconds.
const COMPUTER_DELAY: f32 = 0.35;
const LOG_LINES: usize = 5;
/// Longest step playback takes in one frame, so a stalled window does not skip it all.
const MAX_FRAME_SECONDS: f32 = 0.1;
/// Playback time given each frame with animations set to Instant: longer than any blow.
const INSTANT_SECONDS: f32 = 1_000.0;
/// Far more actions than any battle takes; stops auto-resolve from looping for ever.
const AUTO_LIMIT: u32 = 100_000;

const KEYS: [KeyCode; 18] = [
    KeyCode::W,
    KeyCode::D,
    KeyCode::C,
    KeyCode::R,
    KeyCode::A,
    KeyCode::Enter,
    KeyCode::Y,
    KeyCode::Escape,
    KeyCode::N,
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];

/// Tells one battle from another.
type BattleKey = (HeroId, Opponent, Vec<Hex>);

fn key_of(pending: &PendingBattle) -> BattleKey {
    (
        pending.attacker,
        pending.opponent,
        pending.battle.obstacles().to_vec(),
    )
}

/// The hero standing beside the field.
struct HeroArt {
    def: HeroDefId,
    name: String,
}

/// How a side is shown.
struct SideArt {
    /// Its owner's colour.
    color: Color,
    hero: Option<HeroArt>,
    /// Its strongest creature, shown when no hero leads it.
    champion: Option<UnitId>,
    /// What to call a side without a hero.
    title: &'static str,
    /// For the defender of a siege: the town's fortifications, for its banner.
    works: Option<(String, String)>,
}

/// What the screen remembers while a battle is fought.
struct Fight {
    key: BattleKey,
    names: Names,
    sides: [SideArt; 2],
    theme: Theme,
    animator: Animator,
    mode: Mode,
    log: VecDeque<String>,
    /// How long the computer has been waiting to act.
    thinking: f32,
    error: Option<String>,
    /// The result has been sounded.
    cheered: bool,
}

/// What to tell the player after the battle has been applied to the world.
struct Report {
    title: String,
    lines: Vec<String>,
    theme: Theme,
}

enum Stage {
    Fighting(Box<Fight>),
    Report(Report),
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

/// Everything the renderer needs for one frame of fighting.
struct View<'a> {
    pictures: Pictures<'a>,
    theme: Theme,
    sides: &'a [SideArt; 2],
    screen: &'a ScreenLayout,
    battle: &'a Battle,
    legal: &'a [Action],
    names: &'a Names,
    animator: &'a Animator,
    mode: &'a Mode,
    log: &'a VecDeque<String>,
    error: Option<&'a str>,
    buttons: &'a [Button],
    dialog: Option<&'a Dialog>,
    pointer: Vec2,
    hovered: Option<Hex>,
    /// What a click would do now.
    intent: Option<&'a Action>,
    /// What the planned attack is expected to do, one fact per line.
    tooltip: Option<&'a [text::TipLine]>,
    /// A person is to act.
    human: bool,
    /// Playback has caught up with the rules.
    idle: bool,
}

impl View<'_> {
    fn active(&self) -> Option<&BattleStack> {
        self.battle.active().and_then(|id| self.battle.stack(id))
    }
}

/// Draws and handles input for `Screen::Battle`, one frame. When the battle has an outcome
/// and the player dismisses the result, call `session.finish_battle()` then `app.after_battle()`.
pub fn frame(app: &mut App) {
    let stage = STAGE.with(|cell| cell.borrow_mut().take());
    let next = step_stage(app, stage);
    STAGE.with(|cell| *cell.borrow_mut() = next);
}

/// Runs one frame and returns what to remember for the next.
fn step_stage(app: &mut App, stage: Option<Stage>) -> Option<Stage> {
    if let Some(Stage::Report(report)) = stage {
        return show_report(app, report);
    }
    let Some(session) = app.session.as_mut() else {
        app.screen = Screen::MainMenu;
        return None;
    };
    let Some(pending) = session.battle.as_ref() else {
        app.after_battle();
        return None;
    };
    let key = key_of(pending);
    let mut fight = match stage {
        Some(Stage::Fighting(fight)) if fight.key == key => fight,
        _ => Box::new(Fight {
            key,
            names: names_of(session, pending),
            sides: sides_of(session, pending),
            theme: theme_of(session, pending),
            animator: Animator::new(&pending.battle),
            mode: Mode::Normal,
            log: VecDeque::new(),
            thinking: 0.0,
            error: None,
            cheered: false,
        }),
    };
    // A quick battle chosen on the map is played out before anything is shown.
    if std::mem::take(&mut app.quick_battle) {
        fight.auto_resolve(session);
    }
    let fonts = Fonts::load();
    let pictures = Pictures {
        art: &app.art,
        fonts: &fonts,
    };
    let next = match fight.run(session, pictures, app.settings.animation_speed) {
        Some(report) => Some(Stage::Report(report)),
        None => Some(Stage::Fighting(fight)),
    };
    // The card of the stack the right button is held on, over everything.
    crate::world::show_inspection(&app.art);
    next
}

fn show_report(app: &mut App, report: Report) -> Option<Stage> {
    let screen = ScreenLayout::new(screen_width(), screen_height());
    let pointer = Vec2::from(mouse_position());
    let height = hud::lines_height(report.lines.len(), &screen);
    let done = continue_dialog(&screen, &report.title, height);
    let confirmed = is_key_pressed(KeyCode::Enter)
        || (is_mouse_button_pressed(MouseButton::Left)
            && command_at(&done.buttons, pointer).is_some());
    let fonts = Fonts::load();
    let pictures = Pictures {
        art: &app.art,
        fonts: &fonts,
    };
    clear_background(skin::NIGHT);
    ground::backdrop(pictures, report.theme, &screen.full_ground());
    hud::window_frame(pictures, &screen);
    hud::message_box(pictures, &screen, &done, &report.lines, pointer);
    if confirmed {
        app.after_battle();
        None
    } else {
        Some(Stage::Report(report))
    }
}

fn player_name(session: &GameSession, hero: HeroId) -> Option<String> {
    let owner = session.world.hero(hero)?.owner;
    session.world.player(owner).map(|p| p.name.clone())
}

fn names_of(session: &GameSession, pending: &PendingBattle) -> Names {
    let attacker = player_name(session, pending.attacker).unwrap_or_else(|| "Attacker".to_owned());
    let defender = match pending.opponent {
        Opponent::Guard(_) => "Wild".to_owned(),
        Opponent::Hero(id) => player_name(session, id).unwrap_or_else(|| "Defender".to_owned()),
        Opponent::Town(id) => session
            .town(id)
            .and_then(|t| t.owner)
            .and_then(|owner| session.world.player(owner))
            .map_or_else(|| "Garrison".to_owned(), |p| p.name.clone()),
    };
    Names {
        sides: [attacker, defender],
    }
}

/// The ground under the defender, or failing that the defender's home ground.
fn theme_of(session: &GameSession, pending: &PendingBattle) -> Theme {
    let tile = match pending.opponent {
        Opponent::Guard(tile) => Some(tile),
        Opponent::Hero(id) => session.world.hero(id).map(|h| h.position),
        Opponent::Town(id) => session.town(id).map(|t| t.position),
    };
    let terrain = tile.and_then(|t| session.world.map.terrain(t));
    let faction = pending
        .battle
        .stacks()
        .iter()
        .find(|s| s.side == Side::Defender)
        .map(|s| &s.stats.faction);
    Theme::choose(terrain, faction)
}

/// A side's highest-tier stack.
fn champion_of(battle: &Battle, side: Side) -> Option<UnitId> {
    battle
        .stacks()
        .iter()
        .filter(|s| s.side == side && !s.is_machine())
        .max_by_key(|s| (s.stats.tier, s.initial_count))
        .map(|s| s.stats.id.clone())
}

/// Each side's colour and hero, attacker first.
fn sides_of(session: &GameSession, pending: &PendingBattle) -> [SideArt; 2] {
    [Side::Attacker, Side::Defender].map(|side| {
        let hero = hero_of(pending, side);
        let from_town = match (side, pending.opponent) {
            (Side::Defender, Opponent::Town(id)) => session.town(id).and_then(|t| t.owner),
            _ => None,
        };
        let owner = hero
            .and_then(|id| session.world.hero(id))
            .map(|h| h.owner)
            .or(from_town);
        SideArt {
            color: token::banner_color(owner),
            hero: hero.and_then(|id| {
                let def = session.world.hero(id)?.def.clone();
                Some(HeroArt {
                    def,
                    name: session.hero_name(id),
                })
            }),
            champion: champion_of(&pending.battle, side),
            title: match pending.opponent {
                Opponent::Town(_) => "Town Garrison",
                _ => "Wild Creatures",
            },
            works: match side {
                Side::Defender => works_of(session, pending),
                Side::Attacker => None,
            },
        }
    })
}

/// The banner line for a besieged town: its fortification's name and what it holds.
fn works_of(session: &GameSession, pending: &PendingBattle) -> Option<(String, String)> {
    let siege = pending.battle.siege()?;
    let town = match pending.opponent {
        Opponent::Town(id) => session.town(id),
        Opponent::Hero(id) => session.world.hero(id).and_then(|h| session.town_at(h.position)),
        Opponent::Guard(_) => None,
    };
    let name = town.and_then(|t| {
        t.built
            .iter()
            .filter_map(|b| session.content.building(b))
            .filter_map(|b| match b.effect {
                realm_content::BuildingEffect::Fortification { level } => Some((level, b.name.as_str())),
                _ => None,
            })
            .max()
            .map(|(_, name)| name)
    });
    Some(walls::works_tag(name, siege.towers().len(), !siege.moat().is_empty()))
}

/// The hero leading a side, if it has one.
fn hero_of(pending: &PendingBattle, side: Side) -> Option<HeroId> {
    match (side, pending.opponent) {
        (Side::Attacker, _) => Some(pending.attacker),
        (Side::Defender, Opponent::Hero(id)) => Some(id),
        (Side::Defender, _) => None,
    }
}

/// What a played-back battle event sounds like.
fn event_sound(event: &BattleEvent) -> Option<Sfx> {
    match event {
        BattleEvent::Moved { .. } => Some(Sfx::Step),
        BattleEvent::Attacked {
            kind: AttackKind::Shot,
            ..
        } => Some(Sfx::Shot),
        BattleEvent::Attacked { .. } => Some(Sfx::Melee),
        BattleEvent::SpellCast { .. } => Some(Sfx::Spell),
        BattleEvent::Died { .. } => Some(Sfx::Death),
        _ => None,
    }
}

/// True when a person owns `side`.
fn human_owns(session: &GameSession, pending: &PendingBattle, side: Side) -> bool {
    let owner = match (side, hero_of(pending, side), pending.opponent) {
        (_, Some(hero), _) => session.world.hero(hero).map(|h| h.owner),
        (Side::Defender, None, Opponent::Town(id)) => session.town(id).and_then(|t| t.owner),
        _ => None,
    };
    owner
        .and_then(|id| session.world.player(id))
        .is_some_and(|p| p.controller == realm_core::Controller::Human)
}

/// Title and casualty lists shown when the fighting stops.
fn result_text(session: &GameSession, battle: &Battle, fight: &Fight) -> (String, Vec<String>) {
    let Some(outcome) = battle.outcome() else {
        return (String::new(), Vec::new());
    };
    let title = format!("Victory: {}", fight.names.side(outcome.winner));
    let mut lines = Vec::new();
    match outcome.ending {
        Ending::Retreated => lines.push(format!(
            "{} retreated from the field.",
            fight.names.side(outcome.winner.opponent())
        )),
        Ending::RoundLimit => lines.push("The defenders held out until nightfall.".to_owned()),
        Ending::Eliminated => {}
    }
    for side in [Side::Attacker, Side::Defender] {
        lines.push(format!("-- {} casualties --", fight.names.side(side)));
        let losses: Vec<_> = text::casualties(battle, side)
            .into_iter()
            .filter(|l| l.lost > 0)
            .collect();
        if losses.is_empty() {
            lines.push("None".to_owned());
        }
        for loss in losses {
            lines.push(format!(
                "{}: lost {} of {}",
                loss.name, loss.lost, loss.started
            ));
        }
    }
    let victor = session
        .battle
        .as_ref()
        .and_then(|p| hero_of(p, outcome.winner));
    if let Some(hero) = victor {
        lines.push(format!(
            "{} earns {} experience.",
            session.hero_name(hero),
            outcome.experience
        ));
    }
    (title, lines)
}

/// Applies the finished battle to the world and words what changed.
fn finish(session: &mut GameSession, names: &Names, theme: Theme) -> Result<Report, String> {
    let pending = session.battle.as_ref().ok_or("there is no battle")?;
    let heroes = [Side::Attacker, Side::Defender]
        .map(|side| hero_of(pending, side).map(|id| (id, session.hero_name(id))));
    let report = session.finish_battle().map_err(|e| e.to_string())?;
    let winner = if report.attacker_won {
        Side::Attacker
    } else {
        Side::Defender
    };
    let mut lines = Vec::new();
    if let Some((_, name)) = &heroes[winner.index()] {
        if report.level_ups > 0 {
            let levels = if report.level_ups == 1 {
                "a level".to_owned()
            } else {
                format!("{} levels", report.level_ups)
            };
            lines.push(format!("{name} gains {levels}!"));
        }
    }
    if let Some(town) = report.captured_town.and_then(|id| session.town(id)) {
        lines.push(format!("{} has been captured!", town.name));
    }
    for (id, name) in heroes.iter().flatten() {
        if session.world.hero(*id).is_none() {
            lines.push(format!("{name} is lost."));
        }
    }
    if lines.is_empty() {
        lines.push("The dust settles.".to_owned());
    }
    Ok(Report {
        title: format!("The field belongs to {}", names.side(winner)),
        lines,
        theme,
    })
}

impl Fight {
    /// One frame of the battle. Returns the report once the player has closed the result.
    fn run(&mut self, session: &mut GameSession, pictures: Pictures, speed: AnimationSpeed) -> Option<Report> {
        let screen = ScreenLayout::new(screen_width(), screen_height());
        let pointer = crate::world::pointer();
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        let seconds = get_frame_time().min(MAX_FRAME_SECONDS);
        // Faster settings play the blows back quicker; Instant shows each one's end at once.
        let (playback, delay) = match speed.battle_rate() {
            Some(rate) => (seconds * rate, COMPUTER_DELAY / rate),
            None => (INSTANT_SECONDS, 0.0),
        };

        let pending = session.battle.as_ref()?;
        for event in self.animator.update(playback, &pending.battle) {
            if let Some(sfx) = event_sound(&event) {
                cue(sfx);
            }
            self.note(&event, &pending.battle);
        }
        let over = pending.battle.outcome().is_some();

        if !over {
            self.play(session, &screen, pointer, clicked, seconds, delay);
        }
        self.render(session, pictures, &screen, pointer);

        // The result box waits for the last blows to be shown.
        let pending = session.battle.as_ref()?;
        if pending.battle.outcome().is_none() || !self.animator.idle() {
            return None;
        }
        if let (false, Some(outcome)) = (self.cheered, pending.battle.outcome()) {
            self.cheered = true;
            cue(if human_owns(session, pending, outcome.winner) {
                Sfx::Victory
            } else {
                Sfx::Defeat
            });
        }
        let (title, lines) = result_text(session, &pending.battle, self);
        let done = continue_dialog(&screen, &title, hud::lines_height(lines.len(), &screen));
        hud::message_box(pictures, &screen, &done, &lines, pointer);
        // A key or click that ended the battle must not also close the result.
        let confirmed = over
            && (is_key_pressed(KeyCode::Enter)
                || (clicked && command_at(&done.buttons, pointer).is_some()));
        if !confirmed {
            return None;
        }
        match finish(session, &self.names, self.theme) {
            Ok(report) => Some(report),
            Err(why) => {
                self.error = Some(why);
                None
            }
        }
    }

    /// Handles this frame's input, or lets the computer act.
    fn play(
        &mut self,
        session: &mut GameSession,
        screen: &ScreenLayout,
        pointer: Vec2,
        clicked: bool,
        seconds: f32,
        delay: f32,
    ) {
        let human = session.battle_wants_human();
        let ready = self.animator.idle();
        let Some(pending) = session.battle.as_ref() else {
            return;
        };
        let battle = &pending.battle;
        let legal = battle.legal_actions();

        let mut commands: Vec<Command> = KEYS
            .iter()
            .filter(|&&k| is_key_pressed(k))
            .filter_map(|&k| key_command(k))
            .collect();
        let mut board_click = false;
        if clicked {
            match dialog(screen, battle, &legal, &self.mode) {
                Some(open) => commands.extend(command_at(&open.buttons, pointer)),
                None => {
                    let buttons = action_buttons(screen, battle, &legal, human && ready);
                    commands.extend(command_at(&buttons, pointer));
                    board_click = true;
                }
            }
        }
        // A right click cancels, except on a stack: there it inspects.
        let on_stack = screen.hex.hex_at(pointer).and_then(|h| battle.stack_at(h)).is_some_and(|s| s.alive());
        if is_mouse_button_pressed(MouseButton::Right) && !on_stack {
            commands.push(Command::Cancel);
        }

        let mut chosen = None;
        // One command per frame: the next one must see the state the first one left.
        if let Some(&command) = commands.first() {
            match command_step(battle, &legal, &self.mode, command) {
                Step::AutoResolve => {
                    self.auto_resolve(session);
                    return;
                }
                // Everything but auto-resolve waits for the player's turn.
                _ if !(human && ready) => {}
                Step::Act(action) => chosen = Some(action),
                Step::Enter(mode) => self.mode = mode,
                Step::Nothing => {}
            }
        } else if board_click && human && ready {
            let melee = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            chosen = click_action(battle, &legal, &self.mode, &screen.hex, pointer, melee);
        }

        if human {
            self.thinking = 0.0;
            if let Some(action) = chosen {
                let result = session.battle_action(action);
                self.mode = Mode::Normal;
                self.take(result);
            }
        } else if ready {
            self.mode = Mode::Normal;
            self.thinking += seconds;
            if self.thinking >= delay {
                self.thinking = 0.0;
                let result = session.battle_ai_step();
                self.take(result);
            }
        }
    }

    /// Queues the events of an applied action, or shows why it failed.
    fn take<E: std::fmt::Display>(&mut self, result: Result<Vec<BattleEvent>, E>) {
        match result {
            Ok(events) => {
                self.error = None;
                self.animator.push(events);
            }
            Err(why) => {
                cue(Sfx::Error);
                self.error = Some(format!("That order failed: {why}"));
            }
        }
    }

    /// Has the computer play both sides to the end, without playback.
    fn auto_resolve(&mut self, session: &mut GameSession) {
        // Log what was still waiting to be shown, then everything the computer does.
        if let Some(pending) = session.battle.as_ref() {
            for event in self.animator.update(f32::from(u16::MAX), &pending.battle) {
                self.note(&event, &pending.battle);
            }
        }
        let mut steps = 0;
        while steps < AUTO_LIMIT
            && session
                .battle
                .as_ref()
                .is_some_and(|p| p.battle.outcome().is_none())
        {
            let result = session.battle_ai_step();
            let Some(pending) = session.battle.as_ref() else {
                break;
            };
            match result {
                Ok(events) => {
                    for event in &events {
                        self.note(event, &pending.battle);
                    }
                }
                Err(why) => {
                    self.error = Some(format!("Auto-resolve failed: {why}"));
                    break;
                }
            }
            steps += 1;
        }
        if let Some(pending) = session.battle.as_ref() {
            self.animator = Animator::new(&pending.battle);
        }
        self.mode = Mode::Normal;
    }

    fn note(&mut self, event: &BattleEvent, battle: &Battle) {
        self.log
            .push_back(text::describe(event, battle, &self.names));
        while self.log.len() > LOG_LINES {
            self.log.pop_front();
        }
    }

    fn render(
        &self,
        session: &GameSession,
        pictures: Pictures,
        screen: &ScreenLayout,
        pointer: Vec2,
    ) {
        let Some(pending) = session.battle.as_ref() else {
            return;
        };
        let battle = &pending.battle;
        let legal = battle.legal_actions();
        let idle = self.animator.idle();
        let human = session.battle_wants_human();
        let buttons = action_buttons(screen, battle, &legal, human && idle);
        let open = dialog(screen, battle, &legal, &self.mode);
        let hovered = screen.hex.hex_at(pointer).filter(|_| open.is_none());
        if let Some(stack) = hovered.and_then(|h| battle.stack_at(h)).filter(|s| s.alive()) {
            let content = &session.content;
            crate::world::inspect_stack(content, stack, |id| content.spell(id).map_or_else(|| id.to_string(), |s| s.name.clone()));
        }
        let melee = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let intent = (human && idle && open.is_none())
            .then(|| click_action(battle, &legal, &self.mode, &screen.hex, pointer, melee))
            .flatten();
        let tooltip = intent.as_ref().and_then(|a| text::estimate(battle, a));
        draw::battlefield(&View {
            pictures,
            theme: self.theme,
            sides: &self.sides,
            screen,
            battle,
            legal: &legal,
            names: &self.names,
            animator: &self.animator,
            mode: &self.mode,
            log: &self.log,
            error: self.error.as_deref(),
            buttons: &buttons,
            dialog: open.as_ref(),
            pointer,
            hovered,
            intent: intent.as_ref(),
            tooltip: tooltip.as_deref(),
            human,
            idle,
        });
    }
}
