//! The Whisper Ledger: every ruler's standing, as far as the owner of Rumor Halls can tell.
//! Figures are bands for one hall and exact for two or more. Places are exact either way.

use crate::session::{army_power, GameSession};
use realm_adventure::{Map, Visibility};
use realm_content::BuildingEffect;
use realm_core::{Controller, PlayerId, ResourceKind, Tile};

/// Rumor Halls needed before the ledger shows exact figures.
const EXACT_FROM: u32 = 2;
/// Places that earn a medal: gold, silver and bronze.
const MEDALS: u32 = 3;
/// Percent steps of the explored share when it is shown as a band.
const PERCENT_STEP: u64 = 10;

/// How much the viewer can see: bands with one hall, exact figures with two or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Bands,
    Exact,
}

/// The detail the owner of `halls` Rumor Halls gets; `None` without any hall.
pub fn detail_for(halls: u32) -> Option<Detail> {
    match halls {
        0 => None,
        n if n >= EXACT_FROM => Some(Detail::Exact),
        _ => Some(Detail::Bands),
    }
}

/// A figure as the viewer sees it: exact, or somewhere in `low..=high`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Exact(u64),
    Band { low: u64, high: u64 },
}

impl Figure {
    /// `value` at `detail`. Bands run 1, 2, 5, 10, 20, 50, ... times a power of ten.
    pub fn of(value: u64, detail: Detail) -> Self {
        match detail {
            Detail::Exact => Figure::Exact(value),
            Detail::Bands => band(value),
        }
    }

    /// An explored share in percent: exact, or a band of [`PERCENT_STEP`] points.
    fn percent(value: u64, detail: Detail) -> Self {
        match detail {
            Detail::Exact => Figure::Exact(value),
            Detail::Bands => {
                let low = value / PERCENT_STEP * PERCENT_STEP;
                Figure::Band { low, high: (low + PERCENT_STEP).min(100) }
            }
        }
    }
}

/// The band `value` falls in: `low <= value < high`. Zero is exact.
pub fn band(value: u64) -> Figure {
    if value == 0 {
        return Figure::Exact(0);
    }
    let mut low = 0;
    for scale in (0..=18u32).map(|k| 10u64.pow(k)) {
        for step in [1, 2, 5] {
            let rung = step * scale;
            if rung > value {
                return Figure::Band { low, high: rung };
            }
            low = rung;
        }
    }
    Figure::Band { low, high: u64::MAX }
}

/// What a ledger ranks rulers on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// Gold in the treasury.
    Wealth,
    /// Strength of every army, heroes' and garrisons'.
    Army,
    /// Towns held.
    Towns,
    /// Share of the map explored.
    Explored,
    /// Level of the best hero.
    Champion,
}

impl Category {
    pub const ALL: [Category; 5] = [Self::Wealth, Self::Army, Self::Towns, Self::Explored, Self::Champion];

    fn index(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// One ruler's line in the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rival {
    pub player: PlayerId,
    pub name: String,
    pub controller: Controller,
    pub defeated: bool,
    pub gold: Figure,
    /// Every resource except gold, in [`ResourceKind::ALL`] order.
    pub resources: Vec<(ResourceKind, Figure)>,
    pub army: Figure,
    pub towns: u32,
    pub heroes: u32,
    /// Level of the best hero, 0 without heroes.
    pub best_level: u32,
    /// Share of the map explored, in percent.
    pub explored: Figure,
    /// Place per [`Category`]; `None` for no place (zero, or defeated).
    places: [Option<u32>; 5],
}

impl Rival {
    /// The ruler's place in `category`: 1 is first. Ties share a place.
    pub fn place(&self, category: Category) -> Option<u32> {
        self.places[category.index()]
    }
}

/// The whole ledger, as seen by one viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    pub viewer: PlayerId,
    pub detail: Detail,
    /// Every ruler in turn order, the viewer included.
    pub rivals: Vec<Rival>,
}

impl Ledger {
    /// The medal winners in `category` as (ruler, place), best place first; places 1 to 3 only.
    pub fn medallists(&self, category: Category) -> Vec<(PlayerId, u32)> {
        let mut out: Vec<(PlayerId, u32)> = self
            .rivals
            .iter()
            .filter_map(|r| r.place(category).filter(|p| *p <= MEDALS).map(|p| (r.player, p)))
            .collect();
        out.sort_by_key(|(_, place)| *place);
        out
    }
}

/// The exact numbers behind a ruler's line.
struct Tally {
    gold: u64,
    resources: Vec<(ResourceKind, u64)>,
    army: u64,
    towns: u32,
    heroes: u32,
    best_level: u32,
    explored: u64,
}

impl GameSession {
    /// Rumor Halls `player` owns: one per town that has one.
    pub fn rumor_halls(&self, player: PlayerId) -> u32 {
        let halls = self
            .towns
            .iter()
            .filter(|t| t.owner == Some(player))
            .filter(|t| {
                t.built.iter().any(|b| {
                    self.content
                        .building(b)
                        .is_some_and(|d| d.effect == BuildingEffect::Ledger)
                })
            })
            .count();
        u32::try_from(halls).unwrap_or(u32::MAX)
    }

    /// The ledger `viewer` reads, or `None` without a Rumor Hall.
    pub fn ledger(&self, viewer: PlayerId) -> Option<Ledger> {
        let detail = detail_for(self.rumor_halls(viewer))?;
        let tallies: Vec<Tally> = self.world.players.iter().map(|p| self.tally(p.id)).collect();
        let alive: Vec<bool> = self.world.players.iter().map(|p| !p.defeated).collect();
        let mut places = vec![[None; 5]; tallies.len()];
        for category in Category::ALL {
            let values: Vec<u64> = tallies.iter().map(|t| value(t, category)).collect();
            for (i, place) in ranks(&values, &alive).into_iter().enumerate() {
                places[i][category.index()] = place;
            }
        }
        let total = self.world.map.playable_tiles();
        let rivals = self
            .world
            .players
            .iter()
            .zip(tallies.iter().zip(places))
            .map(|(p, (t, places))| Rival {
                player: p.id,
                name: p.name.clone(),
                controller: p.controller,
                defeated: p.defeated,
                gold: Figure::of(t.gold, detail),
                resources: t
                    .resources
                    .iter()
                    .map(|(kind, amount)| (*kind, Figure::of(*amount, detail)))
                    .collect(),
                army: Figure::of(t.army, detail),
                towns: t.towns,
                heroes: t.heroes,
                best_level: t.best_level,
                explored: Figure::percent(percent(t.explored, total), detail),
                places,
            })
            .collect();
        Some(Ledger { viewer, detail, rivals })
    }

    /// Every number the ledger ranks or shows for one ruler.
    fn tally(&self, player: PlayerId) -> Tally {
        let wallet = self.world.player(player).map(|p| p.resources);
        let gold = wallet.map_or(0, |r| u64::try_from(r.gold).unwrap_or(0));
        let resources = ResourceKind::ALL
            .into_iter()
            .filter(|k| *k != ResourceKind::Gold)
            .map(|k| (k, wallet.map_or(0, |r| u64::try_from(r.get(k)).unwrap_or(0))))
            .collect();
        let heroes = self.world.heroes.iter().filter(|h| h.owner == player);
        let (hero_count, best_level, hero_army) = heroes.fold((0u32, 0u32, 0u64), |(n, best, army), h| {
            (n + 1, best.max(h.level), army + army_power(&self.content, &h.army))
        });
        let garrisons: u64 = self
            .towns
            .iter()
            .filter(|t| t.owner == Some(player))
            .map(|t| army_power(&self.content, &t.garrison))
            .sum();
        let towns = self.towns.iter().filter(|t| t.owner == Some(player)).count();
        let explored = self
            .world
            .players
            .iter()
            .position(|p| p.id == player)
            .and_then(|i| self.world.visibility.get(i))
            .map_or(0, |vis| explored_tiles(vis, &self.world.map));
        Tally {
            gold,
            resources,
            army: hero_army + garrisons,
            towns: u32::try_from(towns).unwrap_or(u32::MAX),
            heroes: hero_count,
            best_level,
            explored,
        }
    }
}

/// The ranked number of `tally` in `category`.
fn value(tally: &Tally, category: Category) -> u64 {
    match category {
        Category::Wealth => tally.gold,
        Category::Army => tally.army,
        Category::Towns => u64::from(tally.towns),
        Category::Explored => tally.explored,
        Category::Champion => u64::from(tally.best_level),
    }
}

/// Competition places: the highest value is 1, equal values share a place. Defeated rulers
/// and zeros get none.
fn ranks(values: &[u64], alive: &[bool]) -> Vec<Option<u32>> {
    let contenders = || values.iter().zip(alive).filter(|&(_, &a)| a).map(|(&w, _)| w);
    values
        .iter()
        .zip(alive)
        .map(|(&v, &placed)| {
            if !placed || v == 0 {
                return None;
            }
            let ahead = contenders().filter(|&w| w > v).count();
            u32::try_from(ahead + 1).ok()
        })
        .collect()
}

/// Tiles the viewer has seen, counted over the whole map.
fn explored_tiles(vis: &Visibility, map: &Map) -> u64 {
    let mut seen = 0;
    for y in 0..map.height as i32 {
        for x in 0..map.width as i32 {
            if vis.is_visible(Tile::new(x, y)) {
                seen += 1;
            }
        }
    }
    seen
}

/// `part` of `total` in whole percent.
fn percent(part: u64, total: u64) -> u64 {
    (part * 100).checked_div(total).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::Difficulty;
    use crate::session::{MapSize, NewGame, PlayerSetup};
    use realm_content::Content;
    use realm_core::BuildingId;

    fn game() -> GameSession {
        let content = Content::load_embedded().expect("content");
        let factions: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let setup = NewGame { water: Default::default(), underground: None,
            players: vec![
                PlayerSetup { name: "Red".into(), faction: factions[0].clone(), controller: Controller::Human },
                PlayerSetup { name: "Blue".into(), faction: factions[1].clone(), controller: Controller::Computer },
            ],
            size: MapSize::Small,
            seed: 11,
            difficulty: Difficulty::Normal,
            goal: Default::default(),
        };
        GameSession::new_game(content, &setup).expect("game starts")
    }

    /// Gives the `nth` town of `player` a Rumor Hall, taking a town from elsewhere if needed.
    fn hall(s: &mut GameSession, player: PlayerId, nth: usize) {
        if s.towns.iter().filter(|t| t.owner == Some(player)).count() <= nth {
            if let Some(taken) = s.towns.iter_mut().find(|t| t.owner != Some(player)) {
                taken.owner = Some(player);
            }
        }
        let town = s.towns.iter_mut().filter(|t| t.owner == Some(player)).nth(nth).expect("a town");
        town.built.push(BuildingId::new("common.rumor_hall"));
    }

    #[test]
    fn bands_follow_the_one_two_five_ladder() {
        assert_eq!(band(0), Figure::Exact(0));
        assert_eq!(band(1), Figure::Band { low: 1, high: 2 });
        assert_eq!(band(7), Figure::Band { low: 5, high: 10 });
        assert_eq!(band(10), Figure::Band { low: 10, high: 20 });
        assert_eq!(band(999), Figure::Band { low: 500, high: 1000 });
        assert_eq!(band(u64::MAX), Figure::Band { low: 5 * 10u64.pow(18), high: u64::MAX });
    }

    #[test]
    fn detail_grows_with_the_halls_owned() {
        assert_eq!(detail_for(0), None);
        assert_eq!(detail_for(1), Some(Detail::Bands));
        assert_eq!(detail_for(2), Some(Detail::Exact));
        assert_eq!(detail_for(5), Some(Detail::Exact));
    }

    #[test]
    fn no_hall_no_ledger() {
        let s = game();
        assert_eq!(s.rumor_halls(PlayerId(0)), 0);
        assert!(s.ledger(PlayerId(0)).is_none());
    }

    #[test]
    fn one_hall_shows_bands_that_hold_the_truth() {
        let mut s = game();
        hall(&mut s, PlayerId(0), 0);
        let ledger = s.ledger(PlayerId(0)).expect("ledger");
        assert_eq!(ledger.detail, Detail::Bands);
        let gold = s.world.player(PlayerId(1)).expect("rival").resources.gold as u64;
        match ledger.rivals[1].gold {
            Figure::Band { low, high } => assert!(low <= gold && gold < high, "{gold} in {low}..{high}"),
            Figure::Exact(_) => panic!("one hall must not show exact gold"),
        }
    }

    #[test]
    fn two_halls_show_exact_figures() {
        let mut s = game();
        hall(&mut s, PlayerId(0), 0);
        hall(&mut s, PlayerId(0), 1);
        let ledger = s.ledger(PlayerId(0)).expect("ledger");
        assert_eq!(ledger.detail, Detail::Exact);
        let gold = s.world.player(PlayerId(1)).expect("rival").resources.gold as u64;
        assert_eq!(ledger.rivals[1].gold, Figure::Exact(gold));
        assert_eq!(ledger.rivals[1].towns, s.towns.iter().filter(|t| t.owner == Some(PlayerId(1))).count() as u32);
    }

    #[test]
    fn richest_ruler_takes_the_gold_medal_and_ties_share_a_place() {
        let mut s = game();
        hall(&mut s, PlayerId(0), 0);
        s.world.players[0].resources.gold = 1_000;
        s.world.players[1].resources.gold = 5_000;
        let ledger = s.ledger(PlayerId(0)).expect("ledger");
        assert_eq!(ledger.rivals[1].place(Category::Wealth), Some(1));
        assert_eq!(ledger.rivals[0].place(Category::Wealth), Some(2));
        assert_eq!(ledger.medallists(Category::Wealth), vec![(PlayerId(1), 1), (PlayerId(0), 2)]);

        s.world.players[0].resources.gold = 5_000;
        let tied = s.ledger(PlayerId(0)).expect("ledger");
        assert_eq!(tied.rivals[0].place(Category::Wealth), Some(1));
        assert_eq!(tied.rivals[1].place(Category::Wealth), Some(1));
    }

    #[test]
    fn defeated_rulers_are_not_placed() {
        let mut s = game();
        hall(&mut s, PlayerId(0), 0);
        s.world.players[1].resources.gold = 100_000;
        s.world.players[1].defeated = true;
        let ledger = s.ledger(PlayerId(0)).expect("ledger");
        assert_eq!(ledger.rivals[1].place(Category::Wealth), None);
        assert_eq!(ledger.rivals[0].place(Category::Wealth), Some(1));
    }

    #[test]
    fn explored_share_is_a_percentage_of_the_map() {
        let mut s = game();
        hall(&mut s, PlayerId(0), 0);
        hall(&mut s, PlayerId(0), 1);
        let ledger = s.ledger(PlayerId(0)).expect("ledger");
        let Figure::Exact(share) = ledger.rivals[0].explored else { panic!("two halls are exact") };
        assert!(share > 0 && share <= 100, "share {share}");
    }

    #[test]
    fn percent_bands_round_down_to_the_step() {
        assert_eq!(Figure::percent(37, Detail::Bands), Figure::Band { low: 30, high: 40 });
        assert_eq!(Figure::percent(100, Detail::Bands), Figure::Band { low: 100, high: 100 });
        assert_eq!(Figure::percent(37, Detail::Exact), Figure::Exact(37));
    }

    #[test]
    fn ranks_skip_zeros_and_the_defeated() {
        let places = ranks(&[0, 30, 30, 10], &[true, true, true, false]);
        assert_eq!(places, vec![None, Some(1), Some(1), None]);
    }
}
