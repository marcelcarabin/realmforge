//! Weekly events: at the start of every week after the first, a seeded event is rolled that
//! changes the rules for that week (income, growth, movement, sight, experience, guards).

use crate::session::GameSession;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use realm_adventure::MapObject;
use realm_content::WeekRollDef;
use realm_core::{Controller, FactionId, PlayerId, Resources, Tile, UnitId};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// Extra movement each day during the Week of Long Roads.
pub const LONG_ROADS_MOVEMENT: i32 = 300;
/// How much farther heroes see during the Week of Clear Skies.
pub const CLEAR_SKIES_SIGHT: i32 = 3;
/// Gold each owned town adds every day of the Fair Week.
pub const FAIR_GOLD: i64 = 250;
/// Creatures added to each recruit pool that stocks the Swarm's creature.
pub const SWARM_GROWTH: u32 = 3;
/// Neutral guards grow by this percent of their size each week, rounded, and at least one.
pub const GUARD_GROWTH_PERCENT: u32 = 10;
/// Neutral guards stop growing once a stack reaches this many creatures.
pub const GUARD_CAP: u32 = 80;
/// Stacks a Wandering Host sets loose on free ground.
pub const WANDERING_STACKS: usize = 3;
/// Creatures in each stack of a Wandering Host.
pub const WANDERING_COUNT: RangeInclusive<u32> = 6..=12;
/// Highest creature tier a Swarm week may breed.
pub const SWARM_MAX_TIER: u8 = 3;
/// Highest creature tier a Wandering Host draws from.
pub const WANDERING_MAX_TIER: u8 = 3;
/// Tiles a Wandering Host keeps from every town and hero.
pub const WANDERING_CLEARANCE: i32 = 4;
/// The weekly table kind that is drawn only in a month's first week.
pub const WANDERING_HOST_KIND: &str = "wandering_host";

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
    /// One creature breeds up: every recruit pool that stocks it gains extra each week.
    Swarm(UnitId),
    /// Roaming stacks of neutral creatures appear on free ground at the start of the week.
    WanderingHost,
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
            WeekEvent::Swarm(_) => "Week of the Swarm".into(),
            WeekEvent::WanderingHost => "Wandering Host".into(),
        }
    }

    /// What the week does, in one line. `subject` names the people of a Kindred week or the
    /// creature of a Swarm week.
    pub fn effect(&self, subject: &str) -> String {
        match self {
            WeekEvent::Quiet => "Nothing stirs. The realm goes about its business.".into(),
            WeekEvent::GlintingVein => "Gold mines pay double.".into(),
            WeekEvent::SapAndStone => "Timber and stone mines pay double.".into(),
            WeekEvent::LongRoads => format!("Every hero gains +{LONG_ROADS_MOVEMENT} movement each day."),
            WeekEvent::ClearSkies => format!("Every hero sees {CLEAR_SKIES_SIGHT} tiles farther."),
            WeekEvent::Kindred(_) => format!("{subject} dwellings grew by half again this week."),
            WeekEvent::Fair => format!("Every town pays +{FAIR_GOLD} gold a day."),
            WeekEvent::LanternOwl => "Heroes gain half again as much experience.".into(),
            WeekEvent::RestlessWilds => "Neutral guards have swelled by a quarter.".into(),
            WeekEvent::WitheredField => "Creatures grew by only half this week.".into(),
            WeekEvent::Swarm(_) => format!("{subject} breed up: +{SWARM_GROWTH} in each pool that stocks them."),
            WeekEvent::WanderingHost => "Roaming stacks of neutral creatures settle on free ground.".into(),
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
            WeekEvent::Swarm(_) => "Something in the grass is humming, and it is everywhere.",
            WeekEvent::WanderingHost => "An unbannered column of travellers passes every crossroads.",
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

/// Whether `week` opens a month: every fourth week from the fifth.
pub fn is_month_start(week: u32) -> bool {
    week > 4 && (week - 1).is_multiple_of(4)
}

/// A generator seeded for `week` of a game started with `seed`.
pub fn week_rng(seed: u64, week: u32) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(mix(seed ^ mix(u64::from(week))))
}

/// The event for `week` of a game started with `seed`, drawn by weight from `table`. Kindred
/// weeks pick one of `factions`, Swarm weeks one of `units`. The same seed and week always
/// give the same event. Wandering Host lines count only in a month's first week.
pub fn roll_event(seed: u64, week: u32, table: &[WeekRollDef], factions: &[FactionId], units: &[UnitId]) -> WeekEvent {
    let r = mix(seed ^ mix(u64::from(week)));
    let month = is_month_start(week);
    let lines: Vec<&WeekRollDef> = table.iter().filter(|l| l.kind != WANDERING_HOST_KIND || month).collect();
    let total: u64 = lines.iter().map(|l| u64::from(l.weight)).sum();
    if total == 0 {
        return WeekEvent::Quiet;
    }
    let mut pick = r % total;
    let mut kind = "quiet";
    for line in lines {
        let weight = u64::from(line.weight);
        if pick < weight {
            kind = line.kind.as_str();
            break;
        }
        pick -= weight;
    }
    let choice = (r >> 32) as usize;
    match kind {
        "glinting_vein" => WeekEvent::GlintingVein,
        "sap_and_stone" => WeekEvent::SapAndStone,
        "long_roads" => WeekEvent::LongRoads,
        "clear_skies" => WeekEvent::ClearSkies,
        "kindred" if !factions.is_empty() => WeekEvent::Kindred(factions[choice % factions.len()].clone()),
        "fair" => WeekEvent::Fair,
        "lantern_owl" => WeekEvent::LanternOwl,
        "restless_wilds" => WeekEvent::RestlessWilds,
        "withered_field" => WeekEvent::WitheredField,
        "swarm" if !units.is_empty() => WeekEvent::Swarm(units[choice % units.len()].clone()),
        WANDERING_HOST_KIND => WeekEvent::WanderingHost,
        _ => WeekEvent::Quiet,
    }
}

/// One week of growth for a neutral stack of `count` creatures: `percent` of it, rounded,
/// at least one more, and never past [`GUARD_CAP`]. Stacks already at the cap stay put.
pub fn grown_guard(count: u32, percent: u32) -> u32 {
    if count >= GUARD_CAP {
        return count;
    }
    let step = ((u64::from(count) * u64::from(percent) + 50) / 100).max(1) as u32;
    (count + step).min(GUARD_CAP)
}

/// Chebyshev distance within one layer: the number of steps a hero needs, diagonals
/// included. Tiles on different layers are never near each other.
fn steps(map: &realm_adventure::Map, a: Tile, b: Tile) -> i32 {
    if map.layer_of(a) != map.layer_of(b) {
        return i32::MAX;
    }
    let (a, b) = (map.local(a), map.local(b));
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

impl GameSession {
    /// The event shaping this week, if any.
    pub fn week_event(&self) -> Option<&WeekEvent> {
        self.scenario.week.event.as_ref()
    }

    /// The people a Kindred week favours, or the creature a Swarm week breeds; "" otherwise.
    pub fn week_event_subject(&self) -> String {
        self.week_event().map_or_else(String::new, |e| self.event_subject(e))
    }

    /// The name `effect` needs for `event`.
    fn event_subject(&self, event: &WeekEvent) -> String {
        match event {
            WeekEvent::Kindred(f) => self.content.faction(f).map_or_else(|| f.to_string(), |d| d.name.clone()),
            WeekEvent::Swarm(u) => self.content.unit(u).map_or_else(|| u.to_string(), |d| d.name.clone()),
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

    /// The event this game's table gives `week` for `seed`, as [`roll_event`] draws it.
    pub fn rolled_event(&self, seed: u64, week: u32) -> WeekEvent {
        let factions: Vec<FactionId> = self.content.factions.iter().map(|f| f.id.clone()).collect();
        // Only the common creatures swarm: a top-tier breed tripling in a week would decide games.
        let units: Vec<UnitId> =
            self.content.units.iter().filter(|u| u.tier <= SWARM_MAX_TIER).map(|u| u.id.clone()).collect();
        roll_event(seed, week, &self.content.weeks, &factions, &units)
    }

    /// Rolls the event for a new week, then applies what it does to the map at its start.
    /// Call before the new day's income is paid.
    pub(crate) fn begin_week_event(&mut self, week: u32) {
        let event = self.rolled_event(self.scenario.seed, week);
        let line = format!("{}: {}", event.name(), event.effect(&self.event_subject(&event)));
        self.scenario.week = WeekState { event: Some(event), week, announced: Vec::new() };
        if self.scenario.week.event == Some(WeekEvent::RestlessWilds) {
            self.grow_guards(25);
        }
        if self.scenario.week.event == Some(WeekEvent::WanderingHost) {
            let spawned = self.spawn_wanderers(week);
            self.log(format!("{spawned} wandering stacks have settled on free ground."));
        }
        self.grow_guards(GUARD_GROWTH_PERCENT);
        self.log(line);
    }

    /// Every neutral stack on the map grows by `percent` of its size, within [`GUARD_CAP`].
    pub(crate) fn grow_guards(&mut self, percent: u32) {
        for object in self.world.objects.values_mut() {
            if let MapObject::Guard { count, .. } = object {
                *count = grown_guard(*count, percent);
            }
        }
    }

    /// Sets loose [`WANDERING_STACKS`] stacks of low-tier creatures on free land, away from
    /// towns and heroes. Returns how many it placed. The same seed and week place the same stacks.
    pub(crate) fn spawn_wanderers(&mut self, week: u32) -> usize {
        let mut rng = week_rng(self.scenario.seed, week);
        let anchors: Vec<Tile> = self.towns.iter().map(|t| t.position).chain(self.world.heroes.iter().map(|h| h.position)).collect();
        let map = &self.world.map;
        let mut free: Vec<Tile> = Vec::new();
        for y in 0..map.height as i32 {
            for x in 0..map.width as i32 {
                let at = Tile::new(x, y);
                if map.passable(at) && !self.world.objects.contains_key(&at) && anchors.iter().all(|a| steps(map, *a, at) >= WANDERING_CLEARANCE) {
                    free.push(at);
                }
            }
        }
        let kinds: Vec<UnitId> = self.content.units.iter().filter(|u| u.tier <= WANDERING_MAX_TIER).map(|u| u.id.clone()).collect();
        if kinds.is_empty() {
            return 0;
        }
        let mut spawned = 0;
        for _ in 0..WANDERING_STACKS {
            if free.is_empty() {
                break;
            }
            let at = free.swap_remove(rng.gen_range(0..free.len()));
            let unit = kinds[rng.gen_range(0..kinds.len())].clone();
            let count = rng.gen_range(WANDERING_COUNT);
            self.world.objects.insert(at, MapObject::Guard { unit, count });
            spawned += 1;
        }
        spawned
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

    /// The Swarm's creature gains extra recruits in every town whose pool stocks it.
    pub(crate) fn week_swarm(&mut self) {
        let Some(WeekEvent::Swarm(unit)) = self.week_event().cloned() else { return };
        for town in &mut self.towns {
            if town.available.iter().any(|(u, _)| *u == unit) {
                town.add_to_pool(&unit, SWARM_GROWTH);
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
        let table = realm_content::Content::load_embedded().expect("embedded content").weeks;
        let units = vec![UnitId::new("emberkin.cinderling"), UnitId::new("thornfolk.sprout")];
        assert_eq!(roll_event(5, 3, &table, &factions, &units), roll_event(5, 3, &table, &factions, &units));
        let mut seen = std::collections::HashSet::new();
        for week in 2..400 {
            seen.insert(std::mem::discriminant(&roll_event(5, week, &table, &factions, &units)));
        }
        assert_eq!(seen.len(), 12, "every event comes up");
    }
    fn embedded_table() -> Vec<WeekRollDef> {
        realm_content::Content::load_embedded().expect("embedded content").weeks
    }

    fn game(seed: u64) -> GameSession {
        use crate::session::{MapSize, NewGame, PlayerSetup};
        let content = realm_content::Content::load_embedded().expect("content");
        let factions: Vec<FactionId> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame { water: Default::default(), underground: None,
            players: vec![
                PlayerSetup { name: "Red".into(), faction: factions[0].clone(), controller: Controller::Human },
                PlayerSetup { name: "Blue".into(), faction: factions[1].clone(), controller: Controller::Computer },
            ],
            size: MapSize::Small,
            seed,
            difficulty: crate::difficulty::Difficulty::Normal,
            goal: Default::default(),
        };
        GameSession::new_game(content, &setup).expect("game starts")
    }

    #[test]
    fn wandering_host_is_drawn_only_in_month_starts() {
        let table = embedded_table();
        let units = vec![UnitId::new("emberkin.cinderling")];
        let mut month_hosts = 0;
        for week in 2..400 {
            let event = roll_event(5, week, &table, &[], &units);
            if event == WeekEvent::WanderingHost {
                assert!(is_month_start(week), "week {week} is not a month start");
                month_hosts += 1;
            }
        }
        assert!(month_hosts > 0, "some month starts bring a host");
        assert!(is_month_start(5) && is_month_start(9) && !is_month_start(4) && !is_month_start(6));
    }

    #[test]
    fn the_table_is_read_from_its_weights() {
        let units = vec![UnitId::new("emberkin.cinderling")];
        let only_fair = vec![WeekRollDef { kind: "fair".into(), weight: 1 }, WeekRollDef { kind: "unknown".into(), weight: 0 }];
        for week in 2..50 {
            assert_eq!(roll_event(9, week, &only_fair, &[], &units), WeekEvent::Fair);
        }
        assert_eq!(roll_event(9, 2, &[], &[], &units), WeekEvent::Quiet, "an empty table is a quiet week");
    }

    #[test]
    fn guards_grow_by_a_tenth_rounded_at_least_one_and_capped() {
        assert_eq!(grown_guard(5, GUARD_GROWTH_PERCENT), 6, "half a step rounds up");
        assert_eq!(grown_guard(4, GUARD_GROWTH_PERCENT), 5, "a small stack still gains one");
        assert_eq!(grown_guard(40, GUARD_GROWTH_PERCENT), 44);
        assert_eq!(grown_guard(79, GUARD_GROWTH_PERCENT), GUARD_CAP);
        let mut count = 3;
        for _ in 0..500 {
            count = grown_guard(count, GUARD_GROWTH_PERCENT);
        }
        assert_eq!(count, GUARD_CAP, "growth stops at the cap");
        assert_eq!(grown_guard(120, GUARD_GROWTH_PERCENT), 120, "stacks already past the cap are left alone");
    }

    #[test]
    fn a_week_grows_every_neutral_stack() {
        let mut s = game(11);
        let before: Vec<(Tile, u32)> = s
            .world
            .objects
            .iter()
            .filter_map(|(t, o)| if let MapObject::Guard { count, .. } = o { Some((*t, *count)) } else { None })
            .collect();
        assert!(!before.is_empty());
        s.grow_guards(GUARD_GROWTH_PERCENT);
        for (tile, count) in before {
            let Some(MapObject::Guard { count: now, .. }) = s.world.objects.get(&tile) else { panic!("guard lost") };
            assert_eq!(*now, grown_guard(count, GUARD_GROWTH_PERCENT));
        }
    }

    #[test]
    fn a_wandering_host_sets_stacks_on_free_ground_away_from_towns_and_heroes() {
        let mut s = game(7);
        let guards = |s: &GameSession| s.world.objects.values().filter(|o| matches!(o, MapObject::Guard { .. })).count();
        let before = guards(&s);
        let placed = s.spawn_wanderers(9);
        assert_eq!(placed, WANDERING_STACKS);
        assert_eq!(guards(&s), before + WANDERING_STACKS);
        let anchors: Vec<Tile> = s.towns.iter().map(|t| t.position).chain(s.world.heroes.iter().map(|h| h.position)).collect();
        for (tile, object) in &s.world.objects {
            if let MapObject::Guard { count, .. } = object {
                if !(WANDERING_COUNT).contains(count) {
                    continue;
                }
                assert!(s.world.map.passable(*tile));
                assert!(anchors.iter().all(|a| steps(&s.world.map, *a, *tile) >= WANDERING_CLEARANCE));
            }
        }
        let again = game(7);
        let mut twin = game(7);
        twin.spawn_wanderers(9);
        let tiles = |s: &GameSession| {
            let mut t: Vec<String> = s.world.objects.iter().map(|(t, o)| format!("{t:?}{o:?}")).collect();
            t.sort();
            t
        };
        assert_eq!(tiles(&twin), tiles(&{ let mut g = again; g.spawn_wanderers(9); g }), "same seed, same host");
    }

    #[test]
    fn a_swarm_feeds_only_the_pools_that_stock_its_creature() {
        let mut s = game(3);
        let unit = s.towns.iter().find_map(|t| t.available.first().map(|(u, _)| u.clone())).expect("a town stocks a creature");
        let before: Vec<u32> = s.towns.iter().map(|t| t.pool_count(&unit)).collect();
        s.scenario.week.event = Some(WeekEvent::Swarm(unit.clone()));
        s.week_swarm();
        for (town, was) in s.towns.iter().zip(before) {
            let stocks = was > 0;
            let expected = if stocks { was + SWARM_GROWTH } else { 0 };
            assert_eq!(town.pool_count(&unit), expected);
        }
        assert!(WeekEvent::Swarm(unit).effect("Cinderling").contains("Cinderling"));
    }

    #[test]
    fn week_state_from_older_saves_and_new_events_round_trip() {
        let state: WeekState = serde_json::from_str("{}").expect("old save without a week");
        assert_eq!(state, WeekState::default());
        for event in [WeekEvent::Swarm(UnitId::new("emberkin.cinderling")), WeekEvent::WanderingHost] {
            let text = serde_json::to_string(&event).expect("encodes");
            assert_eq!(serde_json::from_str::<WeekEvent>(&text).expect("decodes"), event);
        }
    }
}
