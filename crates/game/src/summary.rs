//! The turn summary: what happened to a ruler between the start of one of their turns and the
//! next. Every ruler keeps a running account; when a human's turn begins, the account becomes
//! a [`TurnSummary`] for the app to show, and a new one is opened.

use crate::session::GameSession;
use realm_core::{Controller, HeroId, PlayerId, Resources, TownId, UnitId};
use serde::{Deserialize, Serialize};

/// How near a town, in tiles, an enemy hero counts as close by.
pub const NEAR_TOWN: i32 = 8;

/// A battle as it was fought, told from either side later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleNote {
    /// Whose turn it was.
    pub turn_of: PlayerId,
    pub attacker: String,
    pub attacker_owner: PlayerId,
    pub foe: String,
    pub foe_owner: Option<PlayerId>,
    pub attacker_won: bool,
}

/// One ruler's running account since their last turn began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub player: PlayerId,
    pub income: Resources,
    pub built: Vec<String>,
    pub recruited: Vec<(UnitId, u32)>,
    pub battles: Vec<BattleNote>,
    /// Towns held when the account was opened.
    pub towns: Vec<TownId>,
    /// Enemy heroes near those towns when the account was opened.
    pub sighted: Vec<HeroId>,
}

/// What the app shows when a human's turn begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnSummary {
    pub player: PlayerId,
    pub day: u32,
    /// Everything paid in since the last turn: this morning's income.
    pub income: Resources,
    pub built: Vec<String>,
    /// "12 Cinderlings" and so on.
    pub recruited: Vec<String>,
    pub battles: Vec<String>,
    pub gained: Vec<String>,
    pub lost: Vec<String>,
    pub sighted: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chronicle {
    #[serde(default)]
    pub ledgers: Vec<Ledger>,
    /// The summary waiting for the current human.
    #[serde(default)]
    pub pending: Option<TurnSummary>,
    /// The players asked not to see summaries again this game.
    #[serde(default)]
    pub hidden: Vec<PlayerId>,
}

fn short_name(name: &str) -> String {
    name.split(" (").next().unwrap_or(name).to_string()
}

impl GameSession {
    fn ledger_mut(&mut self, player: PlayerId) -> Option<&mut Ledger> {
        self.scenario.chronicle.ledgers.iter_mut().find(|l| l.player == player)
    }

    pub(crate) fn note_income(&mut self, player: PlayerId, income: Resources) {
        if let Some(l) = self.ledger_mut(player) {
            l.income += income;
        }
    }

    pub(crate) fn note_built(&mut self, player: PlayerId, name: &str) {
        if let Some(l) = self.ledger_mut(player) {
            l.built.push(name.to_string());
        }
    }

    pub(crate) fn note_recruited(&mut self, player: PlayerId, unit: &UnitId, count: u32) {
        if let Some(l) = self.ledger_mut(player) {
            match l.recruited.iter_mut().find(|(u, _)| u == unit) {
                Some((_, n)) => *n += count,
                None => l.recruited.push((unit.clone(), count)),
            }
        }
    }

    /// Describes the pending battle's sides before the outcome changes the world.
    pub(crate) fn battle_note(&self, pending: &crate::PendingBattle) -> Option<BattleNote> {
        let attacker_owner = self.world.hero(pending.attacker)?.owner;
        let (foe, foe_owner) = match pending.opponent {
            crate::Opponent::Guard(tile) => match self.world.objects.get(&tile).and_then(realm_adventure::MapObject::neutral) {
                Some((unit, count)) => {
                    let unit = self.content.unit(unit).map_or_else(|| unit.to_string(), |u| u.name.clone());
                    (format!("{count} {unit}"), None)
                }
                _ => ("guards".to_string(), None),
            },
            crate::Opponent::Hero(id) => (self.hero_name(id), self.world.hero(id).map(|h| h.owner)),
            crate::Opponent::Town(id) => {
                let t = self.town(id)?;
                (short_name(&t.name), t.owner)
            }
        };
        Some(BattleNote {
            turn_of: self.world.current_player,
            attacker: self.hero_name(pending.attacker),
            attacker_owner,
            foe,
            foe_owner,
            attacker_won: false,
        })
    }

    pub(crate) fn note_battle(&mut self, note: Option<BattleNote>, attacker_won: bool) {
        let Some(mut note) = note else { return };
        note.attacker_won = attacker_won;
        let sides = [Some(note.attacker_owner), note.foe_owner];
        for player in sides.into_iter().flatten() {
            let n = note.clone();
            if let Some(l) = self.ledger_mut(player) {
                l.battles.push(n);
            }
        }
    }

    fn open_ledger(&self, player: PlayerId) -> Ledger {
        Ledger {
            player,
            towns: self.towns.iter().filter(|t| t.owner == Some(player)).map(|t| t.id).collect(),
            sighted: self.enemies_near(player).into_iter().map(|(h, _)| h).collect(),
            income: Resources::default(),
            built: Vec::new(),
            recruited: Vec::new(),
            battles: Vec::new(),
        }
    }

    /// Opens an account for every ruler. Call once the game is set up.
    pub(crate) fn open_chronicle(&mut self) {
        let players: Vec<PlayerId> = self.world.players.iter().map(|p| p.id).collect();
        self.scenario.chronicle.ledgers = players.into_iter().map(|p| self.open_ledger(p)).collect();
    }

    /// Enemy heroes standing near `player`'s towns, with the town they are near.
    fn enemies_near(&self, player: PlayerId) -> Vec<(HeroId, TownId)> {
        let towns: Vec<_> = self.towns.iter().filter(|t| t.owner == Some(player)).collect();
        self.world
            .heroes
            .iter()
            .filter(|h| h.owner != player)
            .filter_map(|h| {
                let near = towns.iter().find(|t| {
                    (t.position.x - h.position.x).abs().max((t.position.y - h.position.y).abs()) <= NEAR_TOWN
                })?;
                Some((h.id, near.id))
            })
            .collect()
    }

    /// Closes `player`'s account as their turn begins: humans get a summary to read.
    pub(crate) fn chronicle_turn_start(&mut self, player: PlayerId) {
        self.scenario.chronicle.pending = None;
        let fresh = self.open_ledger(player);
        let Some(index) = self.scenario.chronicle.ledgers.iter().position(|l| l.player == player) else {
            // A game saved before summaries: start keeping the account now.
            self.scenario.chronicle.ledgers.push(fresh);
            return;
        };
        let old = std::mem::replace(&mut self.scenario.chronicle.ledgers[index], fresh);
        let human = self.world.player(player).is_some_and(|p| p.controller == Controller::Human);
        if !human || self.scenario.chronicle.hidden.contains(&player) {
            return;
        }
        self.scenario.chronicle.pending = Some(self.summarise(player, &old));
    }

    fn summarise(&self, player: PlayerId, old: &Ledger) -> TurnSummary {
        let rival = |p: PlayerId| self.world.player(p).map_or(String::new(), |p| p.name.clone());
        let town_name = |id: TownId| self.town(id).map_or(String::new(), |t| short_name(&t.name));
        let now: Vec<TownId> = self.towns.iter().filter(|t| t.owner == Some(player)).map(|t| t.id).collect();
        let battles = old
            .battles
            .iter()
            .filter(|b| b.turn_of != player)
            .map(|b| {
                if b.attacker_owner == player {
                    let result = if b.attacker_won { "beat" } else { "was beaten by" };
                    format!("{} {result} {}.", b.attacker, b.foe)
                } else {
                    let result = if b.attacker_won { "and won" } else { "and was driven off" };
                    format!("{} ({}) attacked {} {result}.", b.attacker, rival(b.attacker_owner), b.foe)
                }
            })
            .collect();
        let sighted = self
            .enemies_near(player)
            .into_iter()
            .filter(|(h, _)| !old.sighted.contains(h))
            .filter(|(h, _)| self.world.hero(*h).is_some_and(|h| self.world.visible(player, h.position)))
            .map(|(h, t)| {
                let owner = self.world.hero(h).map_or(String::new(), |h| rival(h.owner));
                format!("{} ({owner}) near {}", self.hero_name(h), town_name(t))
            })
            .collect();
        TurnSummary {
            player,
            day: self.world.date.day,
            income: old.income,
            built: old.built.clone(),
            recruited: old
                .recruited
                .iter()
                .map(|(u, n)| format!("{n} {}", self.content.unit(u).map_or_else(|| u.to_string(), |s| s.name.clone())))
                .collect(),
            battles,
            gained: now.iter().filter(|t| !old.towns.contains(t)).map(|&t| town_name(t)).collect(),
            lost: old.towns.iter().filter(|t| !now.contains(t)).map(|&t| town_name(t)).collect(),
            sighted,
        }
    }

    /// The summary waiting for the current human, if any.
    pub fn turn_summary(&self) -> Option<&TurnSummary> {
        self.scenario.chronicle.pending.as_ref().filter(|s| s.player == self.world.current_player)
    }

    /// Puts the summary away; with `for_good`, none are shown to this ruler again this game.
    pub fn dismiss_summary(&mut self, for_good: bool) {
        self.scenario.chronicle.pending = None;
        let me = self.world.current_player;
        if for_good && !self.scenario.chronicle.hidden.contains(&me) {
            self.scenario.chronicle.hidden.push(me);
        }
    }
}
