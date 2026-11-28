//! Weekly events: at the start of every week after the first, a seeded event is rolled that
//! changes the rules for that week (income, growth, movement, sight, experience, guards).

use crate::session::GameSession;
use realm_adventure::MapObject;
use realm_core::{Controller, FactionId, PlayerId, Resources, UnitId};
use serde::{Deserialize, Serialize};

/// Extra movement each day during the Week of Long Roads.
pub const LONG_ROADS_MOVEMENT: i32 = 300;
/// How much farther heroes see during the Week of Clear Skies.
pub const CLEAR_SKIES_SIGHT: i32 = 3;
/// Gold each owned town adds every day of the Fair Week.
pub const FAIR_GOLD: i64 = 250;

/// What shapes the current week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeekEvent {
    /// Nothing out of the ordinary.
    Quiet,
    /// Gold mines pay double.
    GlintingVein,
    /// Timber and stone mines pay double.
    SapAndStone,
    /// Every hero walks farther each day.
    LongRoads,
    /// Every hero sees farther.
    ClearSkies,
    /// One people's dwellings grow by half again.
    Kindred(FactionId),
    /// Every owned town pays extra gold each day.
    Fair,
    /// Battles teach half again as much.
    LanternOwl,
    /// Neutral guards swell by a quarter when the week begins.
    RestlessWilds,
    /// Creatures grow by only half.
    WitheredField,
}

impl WeekEvent {
    pub fn name(&self) -> String {
        match self {
            WeekEvent::Quiet => "A Quiet Week".into(),
            WeekEvent::GlintingVein => "Week of the Glinting Vein".into(),
            WeekEvent::SapAndStone => "Week of Sap and Stone".into(),
            WeekEvent::LongRoads => "Week of Long Roads".into(),
            WeekEvent::ClearSkies => "Week of Clear Skies".into(),
            WeekEvent::Kindred(f) => match f.as_str() {
                "emberkin" => "Week of the Ember Moth".into(),
                "tidewardens" => "Week of the Silver Shoal".into(),
                "thornfolk" => "Week of the Bramble Bloom".into(),
                other => format!("Week of the {other}"),
            },
            WeekEvent::Fair => "Fair Week".into(),
            WeekEvent::LanternOwl => "Week of the Lantern Owl".into(),
            WeekEvent::RestlessWilds => "Week of Restless Wilds".into(),
            WeekEvent::WitheredField => "Week of the Withered Field".into(),
        }
    }

    /// What the week does, in one line. `people` names the faction of a Kindred week.
    pub fn effect(&self, people: &str) -> String {
        match self {
            WeekEvent::Quiet => "Nothing stirs. The realm goes about its business.".into(),
            WeekEvent::GlintingVein => "Gold mines pay double.".into(),
            WeekEvent::SapAndStone => "Timber and stone mines pay double.".into(),
            WeekEvent::LongRoads => format!("Every hero gains +{LONG_ROADS_MOVEMENT} movement each day."),
            WeekEvent::ClearSkies => format!("Every hero sees {CLEAR_SKIES_SIGHT} tiles farther."),
            WeekEvent::Kindred(_) => format!("{people} dwellings grew by half again this week."),
            WeekEvent::Fair => format!("Every town pays +{FAIR_GOLD} gold a day."),
            WeekEvent::LanternOwl => "Heroes gain half again as much experience.".into(),
            WeekEvent::RestlessWilds => "Neutral guards have swelled by a quarter.".into(),
            WeekEvent::WitheredField => "Creatures grew by only half this week.".into(),
        }
    }

    /// A line of colour for the announcement.
    pub fn flavour(&self) -> &'static str {
        match self {
            WeekEvent::Quiet => "Rain on the roofs, smoke from the chimneys.",
            WeekEvent::GlintingVein => "Miners sing of a seam that shines like the dawn.",
            WeekEvent::SapAndStone => "Sap runs thick and the quarries split clean.",
            WeekEvent::LongRoads => "Dry ground and long days call the wanderers out.",
            WeekEvent::ClearSkies => "Not a cloud from one horizon to the other.",
            WeekEvent::Kindred(_) => "The omens favour one people above the rest.",
            WeekEvent::Fair => "Merchants raise their tents in every market square.",
            WeekEvent::LanternOwl => "The pale owl is seen at dusk: lessons come easily.",
            WeekEvent::RestlessWilds => "Something stirs the wild things into gathering.",
            WeekEvent::WitheredField => "A dry wind has browned the pastures.",
        }
    }
}

/// The week's event and who has been told about it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekState {
    /// `None` in the first week, and in games saved before weekly events.
    #[serde(default)]
    pub event: Option<WeekEvent>,
    #[serde(default)]
    pub week: u32,
    /// Humans who have seen this week's announcement.
    #[serde(default)]
    pub announced: Vec<PlayerId>,
}

/// SplitMix64: a small, well mixed hash for seeding the weekly roll.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The event for `week` of a game started with `seed`. Kindred weeks pick one of
/// `factions`. The same seed and week always give the same event.
pub fn roll_event(seed: u64, week: u32, factions: &[FactionId]) -> WeekEvent {
    let r = mix(seed ^ mix(u64::from(week)));
    // Quiet weeks are the most common; the rest share the remainder.
    const TABLE: [(u64, u8); 10] = [(4, 0), (2, 1), (2, 2), (2, 3), (2, 4), (3, 5), (2, 6), (2, 7), (2, 8), (1, 9)];
    let total: u64 = TABLE.iter().map(|(w, _)| w).sum();
    let mut pick = r % total;
    let mut kind = 0;
    for (weight, k) in TABLE {
        if pick < weight {
            kind = k;
            break;
        }
        pick -= weight;
    }
    match kind {
        1 => WeekEvent::GlintingVein,
        2 => WeekEvent::SapAndStone,
        3 => WeekEvent::LongRoads,
        4 => WeekEvent::ClearSkies,
        5 if !factions.is_empty() => WeekEvent::Kindred(factions[((r >> 32) % factions.len() as u64) as usize].clone()),
        6 => WeekEvent::Fair,
        7 => WeekEvent::LanternOwl,
        8 => WeekEvent::RestlessWilds,
        9 => WeekEvent::WitheredField,
        _ => WeekEvent::Quiet,
    }
}

impl GameSession {
    /// The event shaping this week, if any.
    pub fn week_event(&self) -> Option<&WeekEvent> {
        self.scenario.week.event.as_ref()
    }

    /// The faction name a Kindred event favours, or "".
    pub fn week_event_people(&self) -> String {
        match self.week_event() {
            Some(WeekEvent::Kindred(f)) => self.content.faction(f).map_or_else(|| f.to_string(), |d| d.name.clone()),
            _ => String::new(),
        }
    }

    /// The week's event for the current player to hear about, once: `Some` while they are
    /// human and have not dismissed it yet.
    pub fn week_news(&self) -> Option<&WeekEvent> {
        let me = self.world.current_player;
        let human = self.world.player(me).is_some_and(|p| p.controller == Controller::Human && !p.defeated);
        self.week_event().filter(|_| human && !self.scenario.week.announced.contains(&me))
    }

    /// The current player has read this week's announcement.
    pub fn dismiss_week_news(&mut self) {
        let me = self.world.current_player;
        if !self.scenario.week.announced.contains(&me) {
            self.scenario.week.announced.push(me);
        }
    }

    /// Rolls the event for a new week. Call before the new day's income is paid.
    pub(crate) fn begin_week_event(&mut self, week: u32) {
        let factions: Vec<FactionId> = self.content.factions.iter().map(|f| f.id.clone()).collect();
        let event = roll_event(self.scenario.seed, week, &factions);
        let line = format!("{}: {}", event.name(), {
            let people = match &event {
                WeekEvent::Kindred(f) => self.content.faction(f).map_or_else(|| f.to_string(), |d| d.name.clone()),
                _ => String::new(),
            };
            event.effect(&people)
        });
        self.scenario.week = WeekState { event: Some(event), week, announced: Vec::new() };
        if self.scenario.week.event == Some(WeekEvent::RestlessWilds) {
            for object in self.world.objects.values_mut() {
                if let MapObject::Guard { count, .. } = object {
                    *count += (*count).div_ceil(4);
                }
            }
        }
        self.log(line);
    }

    /// Recruit pools of every town, to compare with after the weekly growth.
    pub(crate) fn pools(&self) -> Vec<Vec<(UnitId, u32)>> {
        self.towns.iter().map(|t| t.available.clone()).collect()
    }

    /// Adjusts the growth just added on top of `before` for this week's event.
    pub(crate) fn week_growth(&mut self, before: &[Vec<(UnitId, u32)>]) {
        let event = self.week_event().cloned();
        for (town, before) in self.towns.iter_mut().zip(before) {
            let favoured = match &event {
                Some(WeekEvent::Kindred(f)) => *f == town.faction,
                Some(WeekEvent::WitheredField) => true,
                _ => false,
            };
            if !favoured {
                continue;
            }
            for (unit, count) in &mut town.available {
                let had = before.iter().find(|(u, _)| u == unit).map_or(0, |(_, n)| *n);
                let grown = count.saturating_sub(had);
                match &event {
                    Some(WeekEvent::WitheredField) => *count -= grown / 2,
                    _ => *count += grown.div_ceil(2),
                }
            }
        }
    }

    /// Extra mine income for the week's event, on top of what the map just paid.
    pub(crate) fn week_mine_bonus(&mut self, player: PlayerId, paid: &Resources) -> Resources {
        let bonus = match self.week_event() {
            Some(WeekEvent::GlintingVein) => Resources::gold(paid.gold),
            Some(WeekEvent::SapAndStone) => Resources { timber: paid.timber, stone: paid.stone, ..Resources::default() },
            _ => Resources::default(),
        };
        if bonus != Resources::default() {
            if let Some(p) = self.world.player_mut(player) {
                p.resources += bonus;
            }
        }
        bonus
    }

    /// Extra town income for the week's event, added to each owner's share of the day.
    pub(crate) fn week_town_bonus(&self, income: &mut Vec<(PlayerId, Resources)>) {
        if self.week_event() == Some(&WeekEvent::Fair) {
            for t in &self.towns {
                if let Some(owner) = t.owner {
                    income.push((owner, Resources::gold(FAIR_GOLD)));
                }
            }
        }
    }

    /// Battle experience, raised in the Week of the Lantern Owl.
    pub(crate) fn week_experience(&self, amount: u64) -> u64 {
        match self.week_event() {
            Some(WeekEvent::LanternOwl) => amount * 3 / 2,
            _ => amount,
        }
    }

    /// The incoming player's heroes get the week's movement and sight.
    pub(crate) fn week_turn_start(&mut self, player: PlayerId) {
        if self.week_event() == Some(&WeekEvent::LongRoads) {
            for h in self.world.heroes.iter_mut().filter(|h| h.owner == player) {
                h.movement += LONG_ROADS_MOVEMENT;
            }
        }
        let heroes: Vec<_> = self.world.heroes.iter().filter(|h| h.owner == player).map(|h| h.id).collect();
        for hero in heroes {
            self.week_sight(hero);
        }
    }

    /// Reveals the farther view of the Week of Clear Skies around `hero`.
    pub(crate) fn week_sight(&mut self, hero: realm_core::HeroId) {
        if self.week_event() != Some(&WeekEvent::ClearSkies) {
            return;
        }
        if let Some(h) = self.world.hero(hero) {
            let (owner, at, sight) = (h.owner, h.position, realm_adventure::hero_sight(h) + CLEAR_SKIES_SIGHT);
            self.world.reveal(owner, at, sight);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roll_is_seeded_and_varied() {
        let factions = vec![FactionId::new("emberkin"), FactionId::new("thornfolk")];
        assert_eq!(roll_event(5, 3, &factions), roll_event(5, 3, &factions));
        let mut seen = std::collections::HashSet::new();
        for week in 2..200 {
            seen.insert(std::mem::discriminant(&roll_event(5, week, &factions)));
        }
        assert_eq!(seen.len(), 10, "every event comes up");
    }
}
