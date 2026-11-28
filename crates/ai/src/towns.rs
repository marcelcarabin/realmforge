//! Running towns: building, hiring, recruiting and gathering the army.

use crate::strength::{army_strength, stack_strength};
use crate::targets::main_hero;
use crate::threats::Threats;
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{
    Army, BuildingId, HeroId, MachineKind, PlayerId, ResourceKind, Resources, TownId, UnitId,
};
use realm_game::GameSession;
use realm_town::Town;

/// Gold that recruiting never touches.
const GOLD_RESERVE: i64 = 1000;
/// What a tavern charges for a hero (`GameSession::hire_hero`).
const HERO_COST: i64 = 2500;
/// In the opening a second hero is hired only with more gold than this.
const HIRE_ABOVE_GOLD: i64 = 5000;
/// After this day a second hero is hired as soon as it can be paid for: one army cannot
/// hold the mines and chase the rivals at once.
const SECOND_HERO_AFTER_DAY: u32 = 14;
/// Garrison troops the main hero cannot take, worth this share of its army in percent, are
/// given a hero of their own.
const STRANDED_PERCENT: u64 = 30;
/// Once a town has this many dwellings, income buildings come before the next one.
const INCOME_AFTER_DWELLINGS: usize = 3;
/// The most heroes hired to carry such troops.
const MOST_HEROES: usize = 4;
/// A third only with this much.
const HIRE_THIRD_ABOVE_GOLD: i64 = 20_000;

/// Runs every town the current player owns.
pub(crate) fn manage_all(session: &mut GameSession, threats: &Threats) {
    let player = session.world.current_player;
    let owned: Vec<TownId> = session
        .towns
        .iter()
        .filter(|t| t.owner == Some(player))
        .map(|t| t.id)
        .collect();
    for town in owned {
        manage(session, town, threats);
    }
}

/// Builds (once a day), hires, recruits and sorts out who carries the troops. Repeating it
/// spends nothing twice. A town a rival could take tomorrow spends every coin on defenders
/// first.
pub(crate) fn manage(session: &mut GameSession, town: TownId, threats: &Threats) {
    if threats.menacing(session, town) > 0 {
        recruit(session, town, true);
    }
    open_tavern(session, town);
    crate::naval::go_to_sea(session, town);
    build(session, town);
    crate::upgrades::build_upgrade(session, town);
    hire(session, town);
    recruit(session, town, false);
    gather(session, town);
    crate::upgrades::upgrade_troops(session, town);
    buy_machines(session, town);
}

/// War machines are bought only with gold this far beyond their price.
const MACHINES_ABOVE_GOLD: i64 = 8000;

/// A rich player equips the hero standing in a town with a Forge Yard: the Thornbow first,
/// then the tent, and the wagon only for an army with shooters.
fn buy_machines(session: &mut GameSession, town: TownId) {
    let Some(hero) = visitor(session, town) else {
        return;
    };
    for kind in session.machines_for_sale(town, hero) {
        let gold = session.current_player().resources.gold;
        if gold < kind.cost() + MACHINES_ABOVE_GOLD {
            return;
        }
        if kind == MachineKind::QuiverWagon && !has_shooters(session, hero) {
            continue;
        }
        // `machines_for_sale` only lists what the hero may buy; a refusal changes nothing.
        let _ = session.buy_machine(hero, kind);
    }
}

fn has_shooters(session: &GameSession, hero: HeroId) -> bool {
    session.world.hero(hero).is_some_and(|h| {
        h.army
            .stacks()
            .filter_map(|s| session.content.unit(&s.unit))
            .any(|u| u.shots > 0)
    })
}

/// How many heroes the player should have, given its gold. One whenever it can pay, two
/// once the opening is over, more when rich.
fn heroes_wanted(session: &GameSession) -> usize {
    let gold = session.current_player().resources.gold;
    let late = session.world.date.day > SECOND_HERO_AFTER_DAY;
    match gold {
        g if g > HIRE_THIRD_ABOVE_GOLD => 3,
        g if g > HIRE_ABOVE_GOLD => 2,
        g if late && g >= HERO_COST + GOLD_RESERVE => 2,
        _ => 1,
    }
}

fn heroes_owned(session: &GameSession) -> usize {
    let player = session.world.current_player;
    session
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player)
        .count()
}

/// Gold kept back for a new hero: a player without any must hire before anything else.
fn hero_fund(session: &GameSession) -> i64 {
    if heroes_owned(session) == 0 {
        HERO_COST
    } else {
        0
    }
}

/// Puts up a tavern, before anything else today, when the player is short of heroes and
/// has no other town to hire them in.
fn open_tavern(session: &mut GameSession, town: TownId) {
    let owned = heroes_owned(session);
    if owned >= heroes_wanted(session)
        || (owned > 0 && session.world.date.day <= SECOND_HERO_AFTER_DAY)
    {
        return;
    }
    let player = session.world.current_player;
    let tavern_elsewhere = session
        .towns
        .iter()
        .filter(|t| t.owner == Some(player) && t.id != town)
        .any(|t| has_tavern(session, t));
    let Some(t) = session.town(town) else { return };
    if t.built_today || has_tavern(session, t) || tavern_elsewhere {
        return;
    }
    let tavern = session
        .content
        .buildings
        .iter()
        .find(|b| {
            b.effect == BuildingEffect::Tavern && b.requires.iter().all(|r| t.has_building(r))
        })
        .map(|b| b.id.clone());
    if let Some(tavern) = tavern {
        // Refused only if it cannot be paid for; then it waits for another day.
        let _ = session.build(town, &tavern);
    }
}

fn has_tavern(session: &GameSession, town: &Town) -> bool {
    town.built.iter().any(|b| {
        session
            .content
            .building(b)
            .is_some_and(|d| d.effect == BuildingEffect::Tavern)
    })
}

/// The current player's hero standing in the town.
fn visitor(session: &GameSession, town: TownId) -> Option<HeroId> {
    let position = session.town(town)?.position;
    let player = session.world.current_player;
    session
        .world
        .hero_at(position)
        .filter(|h| h.owner == player)
        .map(|h| h.id)
}

/// The main hero takes the best of what the town holds. Any other hero leaves all but its
/// weakest stack behind for the main hero to collect, unless the town holds troops the main
/// hero cannot carry (see [`stranded`]): then it takes them to the field as a second army.
fn gather(session: &mut GameSession, town: TownId) {
    let Some(hero) = visitor(session, town) else {
        return;
    };
    let carrier = session.town(town).is_some_and(|t| stranded(session, t));
    if carrier || main_hero(session, session.world.current_player) == Some(hero) {
        // Refused only if the hero is not in an owned town, which `visitor` rules out.
        let _ = session.take_garrison(hero);
        while swap_up(session, town, hero) {}
        return;
    }
    while let Some(slot) = session.world.hero(hero).and_then(|h| {
        (h.army.stacks().count() > 1)
            .then(|| strongest_slot(&session.content, &h.army))
            .flatten()
    }) {
        // A full garrison refuses; the hero then keeps the rest.
        if session.move_stack(hero, slot, true).is_err() {
            break;
        }
    }
}

fn slot_strength(content: &Content, army: &Army, slot: usize) -> Option<u64> {
    army.slots[slot]
        .as_ref()
        .map(|s| stack_strength(content, &s.unit, s.count))
}

fn strongest_slot(content: &Content, army: &Army) -> Option<usize> {
    (0..army.slots.len())
        .filter_map(|i| Some((slot_strength(content, army, i)?, i)))
        .max()
        .map(|(_, i)| i)
}

fn weakest_slot(content: &Content, army: &Army) -> Option<(u64, usize)> {
    (0..army.slots.len())
        .filter_map(|i| Some((slot_strength(content, army, i)?, i)))
        .min()
}

/// Exchanges the hero's weakest stack for a stronger one the garrison holds and the full
/// army has no room for. False when there is nothing to gain.
fn swap_up(session: &mut GameSession, town: TownId, hero: HeroId) -> bool {
    let Some((t, h)) = session.town(town).zip(session.world.hero(hero)) else {
        return false;
    };
    let Some(best) = strongest_slot(&session.content, &t.garrison) else {
        return false;
    };
    let Some((weak, slot)) = weakest_slot(&session.content, &h.army) else {
        return false;
    };
    if slot_strength(&session.content, &t.garrison, best).is_none_or(|s| s <= weak) {
        return false;
    }
    // `take_garrison` ran first, so a stack left behind means the army is full: make room.
    if session.move_stack(hero, slot, true).is_err() {
        return false;
    }
    session.move_stack(hero, best, false).is_ok()
}

/// Strength the main hero, now carrying `army`, would gain by calling at `town`: the
/// garrison plus what could be recruited right now, within six slots. When the army and the
/// garrison both fill every slot, stacks cannot change hands, so only creatures the army
/// already has count.
pub(crate) fn troops_waiting(session: &GameSession, town: &Town, army: &Army) -> u64 {
    let mut stock = session.current_player().resources;
    let deadlocked = !has_room(army) && !has_room(&town.garrison);
    let usable = |unit: &UnitId| !deadlocked || army.stacks().any(|s| &s.unit == unit);
    let mut totals: Vec<(UnitId, u32)> = Vec::new();
    let mut add = |unit: &UnitId, count: u32| match totals.iter_mut().find(|(u, _)| u == unit) {
        Some((_, n)) => *n = n.saturating_add(count),
        None => totals.push((unit.clone(), count)),
    };
    for stack in army.stacks() {
        add(&stack.unit, stack.count);
    }
    for stack in town.garrison.stacks().filter(|s| usable(&s.unit)) {
        add(&stack.unit, stack.count);
    }
    for (unit, waiting) in pool_by_tier(session, town) {
        if !usable(&unit) {
            continue;
        }
        let Some(cost) = session.content.unit(&unit).map(|u| u.cost) else {
            continue;
        };
        let count = affordable(&cost, &stock, GOLD_RESERVE, waiting);
        if count > 0 {
            stock -= cost.scaled(i64::from(count));
            add(&unit, count);
        }
    }
    let mut stacks: Vec<u64> = totals
        .iter()
        .map(|(u, n)| stack_strength(&session.content, u, *n))
        .collect();
    stacks.sort_unstable_by(|a, b| b.cmp(a));
    let best: u64 = stacks.iter().take(realm_core::ARMY_SLOTS).sum();
    best.saturating_sub(army_strength(&session.content, army))
}

fn has_room(army: &Army) -> bool {
    army.slots.iter().any(Option::is_none)
}

/// Whether the town holds troops the main hero cannot carry off that are worth an army of
/// their own: a share of the main army's strength, or any troops if there is no main hero.
fn stranded(session: &GameSession, town: &Town) -> bool {
    let garrison = army_strength(&session.content, &town.garrison);
    let main = main_hero(session, session.world.current_player)
        .and_then(|h| session.world.hero(h))
        .map(|h| {
            (
                troops_waiting(session, town, &h.army),
                army_strength(&session.content, &h.army),
            )
        });
    match main {
        None => garrison > 0,
        Some((usable, strength)) => {
            garrison.saturating_sub(usable) * 100 >= strength * STRANDED_PERCENT
        }
    }
}

/// The building to put up today, if any. The town works towards its next dwelling,
/// prerequisites first; while that is out of reach it only builds things that leave the
/// resources the dwelling needs alone.
fn next_building(session: &GameSession, town: &Town) -> Option<BuildingId> {
    let mut stock = session.current_player().resources;
    stock.gold -= hero_fund(session);
    // A shipyard is put up only when there is something to sail to: see `naval`.
    let mine = |b: &&BuildingDef| {
        b.faction.as_ref().is_none_or(|f| f == &town.faction) && b.effect != BuildingEffect::Shipyard
    };
    let missing: Vec<&BuildingDef> = session
        .content
        .buildings
        .iter()
        .filter(mine)
        .filter(|b| !town.has_building(&b.id))
        .collect();
    let ready =
        |b: &BuildingDef| b.requires.iter().all(|r| town.has_building(r)) && stock.covers(&b.cost);

    let chain = dwelling_chain(session, town);
    // Income pays for itself within days and for everything after, so once the town has
    // its first few creatures to defend itself it comes first.
    let dwellings = town
        .built
        .iter()
        .filter_map(|b| session.content.building(b))
        .filter(|b| matches!(b.effect, BuildingEffect::Dwelling { .. }))
        .count();
    let income = missing
        .iter()
        .filter(|b| matches!(b.effect, BuildingEffect::Income(_)) && ready(b))
        .min_by_key(|b| (b.cost.gold, b.id.clone()));
    if let Some(income) = income.filter(|_| dwellings >= INCOME_AFTER_DWELLINGS) {
        return Some(income.id.clone());
    }
    if let Some(step) = chain.iter().find(|b| ready(b)) {
        return Some(step.id.clone());
    }
    // Only resources in the way: a market turns gold into them.
    if session.markets_owned(session.world.current_player) == 0 {
        if let Some(market) = missing
            .iter()
            .find(|b| b.effect == BuildingEffect::Market && ready(b))
        {
            let wanting = chain.iter().any(|step| {
                step.requires.iter().all(|r| town.has_building(r))
                    && !stock.covers(&step.cost)
                    && stock.gold >= step.cost.gold + market.cost.gold
            });
            if wanting {
                return Some(market.id.clone());
            }
        }
    }

    let reserved = chain
        .iter()
        .fold(Resources::default(), |sum, b| sum + b.cost);
    let spares_the_goal = |b: &BuildingDef| {
        ResourceKind::ALL
            .iter()
            .filter(|&&k| k != ResourceKind::Gold && b.cost.get(k) > 0)
            .all(|&k| stock.get(k) - b.cost.get(k) >= reserved.get(k))
    };
    missing
        .iter()
        .filter(|b| ready(b) && (chain.is_empty() || spares_the_goal(b)))
        // Income pays for everything else, and a fort and its first stone walls guard it if
        // the gold is spare. The rest waits until every dwelling stands.
        .filter(|b| {
            chain.is_empty()
                || match b.effect {
                    BuildingEffect::Income(_) => true,
                    BuildingEffect::Fort { .. } | BuildingEffect::Fortification { level: 1 } => {
                        stock.gold >= reserved.gold + b.cost.gold
                    }
                    _ => false,
                }
        })
        .min_by_key(|b| (priority(b), b.id.clone()))
        .map(|b| b.id.clone())
}

/// `goal` and everything it still needs, prerequisites before what needs them.
fn unbuilt_chain<'a>(
    session: &'a GameSession,
    town: &Town,
    goal: &'a BuildingDef,
) -> Vec<&'a BuildingDef> {
    let mut chain: Vec<&BuildingDef> = Vec::new();
    let mut open = vec![goal];
    while let Some(next) = open.pop() {
        // Seen again through a second route: it must move ahead of both dependants.
        chain.retain(|b| b.id != next.id);
        chain.push(next);
        open.extend(
            next.requires
                .iter()
                .filter(|r| !town.has_building(r))
                .filter_map(|r| session.content.building(r)),
        );
    }
    chain.reverse();
    chain
}

/// Among buildings that are not on the way to a dwelling, lower sorts first.
fn priority(building: &BuildingDef) -> (u8, i64) {
    match building.effect {
        BuildingEffect::Dwelling { tier } => (0, i64::from(tier)),
        BuildingEffect::Income(income) => (1, income.gold),
        BuildingEffect::DwellingUpgrade { tier, .. } => (2, i64::from(tier)),
        BuildingEffect::Fort { .. } => (3, 0),
        BuildingEffect::Fortification { level } => (3, i64::from(level)),
        BuildingEffect::Tavern => (4, 0),
        BuildingEffect::SpellGuild { level } => (5, i64::from(level)),
        BuildingEffect::Market => (6, 0),
        BuildingEffect::ForgeYard => (7, 0),
        BuildingEffect::Ledger => (8, 0),
        BuildingEffect::Shipyard => (9, 0),
    }
}

fn build(session: &mut GameSession, town: TownId) {
    barter_for_next_step(session, town);
    let choice = session
        .town(town)
        .filter(|t| !t.built_today)
        .and_then(|t| next_building(session, t));
    if let Some(building) = choice {
        // `next_building` only offers what the town accepts; a refusal changes nothing.
        let _ = session.build(town, &building);
    }
}

/// Buys what tomorrow's step towards the next dwelling is short of, selling only what the
/// dwelling does not need. Trades nothing unless that covers the whole shortfall.
fn barter_for_next_step(session: &mut GameSession, town: TownId) {
    let player = session.world.current_player;
    let Some(t) = session.town(town).filter(|t| !t.built_today) else {
        return;
    };
    let chain = dwelling_chain(session, t);
    let Some(step) = chain
        .iter()
        .find(|b| b.requires.iter().all(|r| t.has_building(r)))
    else {
        return;
    };
    let wanted = step.cost;
    let mut reserved = chain
        .iter()
        .fold(Resources::default(), |sum, b| sum + b.cost);
    // Gold keeps coming in, so only today's price is held back.
    reserved.gold = wanted.gold + GOLD_RESERVE;
    if let Some(trades) = shopping_list(session, player, &wanted, &reserved) {
        for (give, get, amount) in trades {
            // Priced from the same stock and rates just above; a refusal changes nothing.
            let _ = session.trade(player, give, get, amount);
        }
    }
}

/// Trades, as `(give, get, offer)`, that would leave the player able to pay `wanted`
/// without dipping into what is `reserved`. `None` if trading cannot get there.
fn shopping_list(
    session: &GameSession,
    player: PlayerId,
    wanted: &Resources,
    reserved: &Resources,
) -> Option<Vec<(ResourceKind, ResourceKind, i64)>> {
    let mut stock = session.world.player(player)?.resources;
    let mut trades = Vec::new();
    for get in ResourceKind::ALL {
        // Other resources go first, so that gold is spent only when they run out.
        let sources = ResourceKind::ALL
            .into_iter()
            .skip(1)
            .chain([ResourceKind::Gold]);
        for give in sources.filter(|&give| give != get) {
            let short = wanted.get(get) - stock.get(get);
            let spare = stock.get(give) - reserved.get(give).max(wanted.get(give));
            if short <= 0 || spare <= 0 {
                continue;
            }
            let price = session.trade_price(player, give, get, short).ok()?;
            let Ok(trade) = session.trade_quote(player, give, get, price.min(spare)) else {
                continue;
            };
            *stock.get_mut(give) -= trade.paid;
            *stock.get_mut(get) += trade.received;
            trades.push((give, get, trade.paid));
        }
        if stock.get(get) < wanted.get(get) {
            return None;
        }
    }
    Some(trades)
}

/// Buys the other resources a creature costs when gold is plentiful, for as many of the
/// `waiting` creatures as the spare gold covers.
fn barter_for_recruits(session: &mut GameSession, cost: &Resources, reserve: i64, waiting: u32) {
    let player = session.world.current_player;
    if session.markets_owned(player) == 0 {
        return;
    }
    if ResourceKind::ALL.iter().skip(1).all(|&k| cost.get(k) == 0) {
        return;
    }
    let stock = session.current_player().resources;
    for count in (1..=waiting).rev() {
        let mut wanted = cost.scaled(i64::from(count));
        // Everything but spare gold stays put.
        wanted.gold += reserve;
        let mut reserved = stock;
        reserved.gold = wanted.gold;
        if stock.covers(&wanted) {
            return;
        }
        if let Some(trades) = shopping_list(session, player, &wanted, &reserved) {
            for (give, get, amount) in trades {
                let _ = session.trade(player, give, get, amount);
            }
            return;
        }
    }
}

fn hire(session: &mut GameSession, town: TownId) {
    let owned = heroes_owned(session);
    let carrier = owned < MOST_HEROES && session.town(town).is_some_and(|t| stranded(session, t));
    if owned < heroes_wanted(session) || carrier {
        // Refused without a tavern, enough gold, or with someone standing at the gate.
        let _ = session.hire_hero(town);
    }
}

/// How many of `unit` the stockpile pays for while keeping `reserve` gold, up to `limit`.
fn affordable(cost: &Resources, stock: &Resources, reserve: i64, limit: u32) -> u32 {
    ResourceKind::ALL
        .iter()
        .filter(|&&k| cost.get(k) > 0)
        .map(|&k| {
            let keep = if k == ResourceKind::Gold { reserve } else { 0 };
            let most = (stock.get(k) - keep).max(0) / cost.get(k);
            u32::try_from(most).unwrap_or(u32::MAX)
        })
        .fold(limit, u32::min)
}

/// The town's pool, best tier first.
fn pool_by_tier(session: &GameSession, town: &Town) -> Vec<(UnitId, u32)> {
    let mut pool = town.available.clone();
    pool.sort_by_key(|(unit, _)| {
        let tier = session.content.unit(unit).map_or(0, |u| u.tier);
        (std::cmp::Reverse(tier), unit.clone())
    });
    pool
}

/// Gold recruiting leaves unspent: enough that tomorrow's building can still be paid for,
/// when its other resources are already in hand.
fn gold_reserve(session: &GameSession, town: TownId) -> i64 {
    let Some(town) = session.town(town) else {
        return GOLD_RESERVE;
    };
    let stock = session.current_player().resources;
    let unlimited_gold = Resources {
        gold: i64::MAX / 2,
        ..stock
    };
    next_step(session, town)
        .filter(|step| unlimited_gold.covers(&step.cost))
        .map_or(GOLD_RESERVE, |step| step.cost.gold.max(GOLD_RESERVE))
}

/// The first unbuilt building on the way to the town's next dwelling.
fn next_step<'a>(session: &'a GameSession, town: &Town) -> Option<&'a BuildingDef> {
    dwelling_chain(session, town).first().copied()
}

/// Everything still to be built up to and including the lowest missing dwelling.
fn dwelling_chain<'a>(session: &'a GameSession, town: &Town) -> Vec<&'a BuildingDef> {
    session
        .content
        .buildings
        .iter()
        .filter(|b| b.faction.as_ref() == Some(&town.faction) && !town.has_building(&b.id))
        .filter_map(|b| match b.effect {
            BuildingEffect::Dwelling { tier } => Some((tier, b)),
            _ => None,
        })
        .min_by_key(|(tier, _)| *tier)
        .map_or_else(Vec::new, |(_, goal)| unbuilt_chain(session, town, goal))
}

/// Recruits the best creatures the gold pays for. `all_in` spends down to the last coin, for
/// a town about to be attacked; otherwise gold for the next building and, for a player
/// without heroes, for a new hero stays put.
fn recruit(session: &mut GameSession, town: TownId, all_in: bool) {
    let Some(t) = session.town(town) else { return };
    for (unit, waiting) in pool_by_tier(session, t) {
        // The better creature, once the town can recruit it.
        let unit = session.recruit_choice(town, &unit);
        let Some(cost) = session.content.unit(&unit).map(|u| u.cost) else {
            continue;
        };
        let reserve = if all_in {
            0
        } else {
            gold_reserve(session, town).max(hero_fund(session))
        };
        barter_for_recruits(session, &cost, reserve, waiting);
        let count = affordable(&cost, &session.current_player().resources, reserve, waiting);
        if count > 0 {
            make_room(session, town, &unit, count);
            // Only a full army refuses here; other units may still fit.
            let _ = session.recruit(town, &unit, count);
        }
    }
}

/// Recruits join a visiting hero. If its army is full of weaker troops than the newcomers,
/// the weakest stack moves to the garrison.
fn make_room(session: &mut GameSession, town: TownId, unit: &UnitId, count: u32) {
    let Some(hero) = visitor(session, town) else {
        return;
    };
    let Some(h) = session.world.hero(hero) else {
        return;
    };
    let fits = h.army.slots.iter().any(Option::is_none) || h.army.stacks().any(|s| &s.unit == unit);
    if fits {
        return;
    }
    if let Some((weak, slot)) = weakest_slot(&session.content, &h.army) {
        if stack_strength(&session.content, unit, count) > weak {
            // A full garrison refuses, and then the recruit is refused too.
            let _ = session.move_stack(hero, slot, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::two_computers;

    #[test]
    fn affordable_keeps_the_gold_reserve() {
        let cost = Resources {
            gold: 100,
            stone: 2,
            ..Resources::default()
        };
        let stock = Resources {
            gold: 1550,
            stone: 100,
            ..Resources::default()
        };
        assert_eq!(affordable(&cost, &stock, 1000, 50), 5);
        assert_eq!(affordable(&cost, &stock, 1000, 3), 3);
        assert_eq!(
            affordable(&cost, &Resources::gold(5000), 1000, 50),
            0,
            "no stone"
        );
        assert_eq!(affordable(&cost, &Resources::gold(900), 1000, 50), 0);
    }

    #[test]
    fn the_main_hero_gathers_the_army_and_others_leave_theirs() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .clone();
        let main = s.world.heroes[0].id;
        s.world.players[0].resources.gold = 100_000;
        s.build(town.id, &BuildingId::new("common.tavern"))
            .expect("tavern");
        let second = s.hire_hero(town.id).expect("hire");
        let units: Vec<UnitId> = s
            .content
            .units_of(&town.faction)
            .map(|u| u.id.clone())
            .collect();

        // At the gate the newcomer keeps one stack and leaves the stronger ones.
        s.world
            .hero_mut(second)
            .expect("second")
            .army
            .add(&units[1], 3);
        gather(&mut s, town.id);
        assert_eq!(
            s.world.hero(second).expect("second").army.stacks().count(),
            1
        );
        assert!(!s.town(town.id).expect("town").garrison.is_empty());

        // With a full army of weaklings the main hero still takes the best creature home.
        s.world.hero_mut(second).expect("second").position =
            s.world.hero(main).expect("main").position;
        let h = s.world.hero_mut(main).expect("main");
        h.position = town.position;
        h.army = Army::default();
        for unit in &units[..6] {
            h.army.add(unit, 40);
        }
        let garrison = &mut s.towns[town.id.0 as usize].garrison;
        *garrison = Army::default();
        garrison.add(&units[6], 5);
        gather(&mut s, town.id);
        let army = &s.world.hero(main).expect("main").army;
        assert!(army.stacks().any(|x| x.unit == units[6]), "{army:?}");
    }

    /// Buying every creature in sight would leave the next dwelling forever out of reach.
    #[test]
    fn recruiting_keeps_back_the_gold_for_the_next_building() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        let next = next_step(&s, s.town(town).expect("town")).expect("a dwelling is missing");
        let cost = next.cost.gold;
        s.world.players[0].resources.timber = 100;
        s.world.players[0].resources.stone = 100;
        s.world.players[0].resources.gold = cost + 100;
        recruit(&mut s, town, false);
        assert!(s.world.players[0].resources.gold >= cost);
    }

    /// A town with a market, plenty of gold and nothing else, whose next dwelling needs
    /// timber it does not have.
    fn short_of_timber() -> (GameSession, TownId) {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        s.world.players[0].resources = Resources {
            gold: 100_000,
            timber: 100,
            ..Resources::default()
        };
        let step = next_step(&s, s.town(town).expect("town")).expect("a step");
        assert!(step.cost.timber > 0, "{}", step.id);
        s.world.players[0].resources.timber = 0;
        (s, town)
    }

    #[test]
    fn buys_what_the_next_dwelling_lacks() {
        let (mut s, town) = short_of_timber();
        s.world.players[0].resources.timber = 100;
        s.build(town, &BuildingId::new("common.market"))
            .expect("market");
        s.towns[town.0 as usize].built_today = false;
        s.world.players[0].resources.timber = 0;
        let next = next_step(&s, s.town(town).expect("town"))
            .expect("a step")
            .id
            .clone();
        build(&mut s, town);
        assert!(
            s.town(town).expect("town").has_building(&next),
            "{:?}",
            s.log
        );
    }

    /// Once its dwellings stand and the treasury is full, a town walls itself in, level by
    /// level.
    #[test]
    fn a_rich_town_builds_its_fortifications() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        let faction = s.town(town).expect("town").faction.clone();
        let dwellings: Vec<BuildingId> = s
            .content
            .buildings
            .iter()
            .filter(|b| b.faction.as_ref() == Some(&faction))
            .filter(|b| matches!(b.effect, BuildingEffect::Dwelling { .. }))
            .map(|b| b.id.clone())
            .collect();
        s.towns[town.0 as usize].built.extend(dwellings);
        let top = BuildingId::new(format!("{faction}.fortification_3"));
        for _ in 0..40 {
            s.world.players[0].resources = Resources {
                gold: 100_000,
                timber: 200,
                stone: 200,
                ..Resources::default()
            };
            for kind in ResourceKind::ALL {
                if s.world.players[0].resources.get(kind) == 0 {
                    *s.world.players[0].resources.get_mut(kind) = 50;
                }
            }
            s.towns[town.0 as usize].built_today = false;
            build(&mut s, town);
            if s.town(town).expect("town").has_building(&top) {
                break;
            }
        }
        assert_eq!(s.fortification_level(town), 3, "{:?}", s.town(town).expect("town").built);
    }

    #[test]
    fn puts_up_a_market_when_a_resource_is_all_that_is_missing() {
        let (mut s, town) = short_of_timber();
        let market = BuildingId::new("common.market");
        // Enough timber for the market itself, not enough for the dwelling.
        s.world.players[0].resources.timber =
            s.content.building(&market).expect("market").cost.timber;
        build(&mut s, town);
        assert!(
            s.town(town).expect("town").has_building(&market),
            "{:?}",
            s.log
        );
    }

    #[test]
    fn does_not_trade_unless_the_whole_shortfall_can_be_covered() {
        let (mut s, town) = short_of_timber();
        s.world.players[0].resources.timber = 100;
        s.build(town, &BuildingId::new("common.market"))
            .expect("market");
        s.towns[town.0 as usize].built_today = false;
        s.world.players[0].resources = Resources::gold(GOLD_RESERVE + 10);
        let before = s.world.players[0].resources;
        build(&mut s, town);
        assert_eq!(s.world.players[0].resources, before);
    }

    #[test]
    fn a_player_without_heroes_saves_up_for_one() {
        let mut s = two_computers();
        s.world.heroes.retain(|h| h.owner != PlayerId(0));
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        s.world.players[0].resources = Resources {
            gold: HERO_COST + 400,
            timber: 100,
            stone: 100,
            ..Resources::default()
        };
        build(&mut s, town);
        recruit(&mut s, town, false);
        assert!(s.world.players[0].resources.gold >= HERO_COST);
        // With the hero in hand, the same gold goes on creatures.
        s.world.players[0].resources.gold = HERO_COST + 400;
        s.spawn_hero(
            PlayerId(0),
            &s.towns[0].faction.clone(),
            s.towns[0].position,
            false,
        )
        .expect("hero");
        let before = s.world.players[0].resources.gold;
        recruit(&mut s, town, false);
        assert!(s.world.players[0].resources.gold < before);
    }

    #[test]
    fn a_town_under_threat_spends_everything_on_defenders() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        s.world.players[0].resources = Resources::gold(GOLD_RESERVE + 500);
        recruit(&mut s, town, true);
        assert!(s.world.players[0].resources.gold < GOLD_RESERVE);
    }

    #[test]
    fn hires_a_hero_when_rich_and_the_gate_is_free() {
        let mut s = two_computers();
        let town = s
            .towns
            .iter()
            .find(|t| t.owner == Some(PlayerId(0)))
            .expect("town")
            .id;
        s.world.players[0].resources.gold = 10_000;
        s.build(town, &BuildingId::new("common.tavern"))
            .expect("tavern");
        let mine = |s: &GameSession| {
            s.world
                .heroes
                .iter()
                .filter(|h| h.owner == PlayerId(0))
                .count()
        };
        // The starter stands beside the town, so the gate is free for one hire.
        manage(&mut s, town, &Threats::none());
        assert_eq!(mine(&s), 2);
        // The new hero now blocks the gate.
        manage(&mut s, town, &Threats::none());
        assert_eq!(mine(&s), 2);
    }
}
