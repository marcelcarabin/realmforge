//! Balance and robustness harness: plays many computer-vs-computer games and prints statistics.
//!
//! `cargo run --release -p realm-game --example sim [-- --seeds N --multi-seeds N --max-day N]`
//!
//! `--trace SEED [--table 0,1 --medium 1 --every DAYS]` follows a single game, and `--seed-base N` moves
//! the whole suite to a fresh set of maps.
//!
//! `--wipe DAY` takes every hero away from the second seat when its turn comes on that day,
//! as if a stronger player had just beaten them all, to see whether the computer rebuilds.
//! `--idle 1` leaves the first seat to do nothing at all, to time how soon the computer
//! takes a passive player's towns. `--difficulty 0|1|2` plays Easy, Normal or Hard.
//!
//! Two-player games cover every faction pairing in both seat orders on Small and Medium maps;
//! three- and four-player games rotate the factions round the table.

use realm_ai::{play_turn, AiStatus};
use realm_content::{BuildingEffect, Content};
use realm_core::{Army, Controller, FactionId, PlayerId, ResourceKind, Resources};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Clone)]
struct Spec {
    factions: Vec<usize>,
    size: MapSize,
    seed: u64,
}

#[derive(Default)]
struct Record {
    winner: Option<usize>,
    days: u32,
    battles: u32,
    captures: u32,
    turns: u32,
    idle_turns: u32,
    errors: Vec<String>,
    /// Buildings that ever stood in an owned town.
    built: BTreeSet<String>,
    /// Creature types that ever served in a hero's army or an owned garrison.
    fielded: BTreeSet<String>,
    trades: u32,
    spells_learnt: u32,
    /// Longest single computer turn, in milliseconds, and all turns together.
    slowest_turn_ms: u128,
    turn_ms: u128,
    /// The first seat to take a town from a rival, and the day it did.
    first_blood: Option<(usize, u32)>,
    /// Per seat: most heroes at once.
    most_heroes: Vec<usize>,
    /// Final stockpiles of the players still standing.
    stock: Vec<Resources>,
    /// Per week, sampled after every turn of a player still in the game: turns sampled,
    /// heroes owned, turns ended with no hero at all, mines owned.
    weeks: BTreeMap<u32, [u64; 4]>,
    /// With `--wipe`: days the second seat went without a hero (`None` if it never hired
    /// again while still in the game).
    rehired_after: Option<Option<u32>>,
}

/// Everything the current player can change in a turn, to spot turns that did nothing.
fn snapshot(s: &GameSession, player: PlayerId) -> String {
    let heroes: Vec<_> = s
        .world
        .heroes
        .iter()
        .filter(|h| h.owner == player)
        .map(|h| (h.id, h.position, h.army.clone()))
        .collect();
    let towns: Vec<_> = s
        .towns
        .iter()
        .filter(|t| t.owner == Some(player))
        .map(|t| (t.id, t.built.len(), t.garrison.clone()))
        .collect();
    format!("{heroes:?}{towns:?}")
}

fn observe(s: &GameSession, r: &mut Record) {
    fn note(army: &Army, into: &mut BTreeSet<String>) {
        for stack in army.stacks() {
            if !into.contains(stack.unit.as_str()) {
                into.insert(stack.unit.to_string());
            }
        }
    }
    for t in s.towns.iter().filter(|t| t.owner.is_some()) {
        note(&t.garrison, &mut r.fielded);
        for b in &t.built {
            if !r.built.contains(b.as_str()) {
                r.built.insert(b.to_string());
            }
        }
    }
    for (seat, most) in r.most_heroes.iter_mut().enumerate() {
        let mine = s.world.heroes.iter().filter(|h| h.owner.0 as usize == seat);
        *most = (*most).max(mine.count());
    }
    for h in &s.world.heroes {
        note(&h.army, &mut r.fielded);
    }
}

fn check_save(s: &GameSession, content: &Content, r: &mut Record) {
    let loaded = s
        .save_json()
        .and_then(|json| GameSession::load_json(content.clone(), &json));
    match loaded {
        Ok(l) if l.world == s.world && l.towns == s.towns => {}
        Ok(_) => r.errors.push("save: loaded game differs".into()),
        Err(e) => r.errors.push(format!("save: {e}")),
    }
}

/// Takes every hero from seat 1 on `day`, once. Returns whether it happened this turn.
fn wipe(s: &mut GameSession, day: u32, done: &mut bool) -> bool {
    if *done || s.world.date.day < day || s.world.current_player != PlayerId(1) {
        return false;
    }
    *done = true;
    s.world.heroes.retain(|h| h.owner != PlayerId(1));
    true
}

fn sample(s: &GameSession, player: PlayerId, r: &mut Record) {
    if s.world.player(player).is_none_or(|p| p.defeated) {
        return;
    }
    let heroes = s.world.heroes.iter().filter(|h| h.owner == player).count() as u64;
    let mines = s
        .world
        .objects
        .values()
        .filter(|o| matches!(o, realm_adventure::MapObject::Mine { owner: Some(o), .. } if *o == player))
        .count() as u64;
    let week = r.weeks.entry(s.world.date.week()).or_default();
    week[0] += 1;
    week[1] += heroes;
    week[2] += u64::from(heroes == 0);
    week[3] += mines;
}

fn play(content: &Content, spec: &Spec, max_day: u32, trace: bool) -> Record {
    let wipe_day = arg("--wipe", 0) as u32;
    let mut wiped = false;
    let mut wiped_on: Option<u32> = None;
    let mut r = Record {
        most_heroes: vec![0; spec.factions.len()],
        ..Record::default()
    };
    let players = spec
        .factions
        .iter()
        .enumerate()
        .map(|(i, &f)| PlayerSetup {
            name: format!("P{i}"),
            faction: content.factions[f].id.clone(),
            controller: Controller::Computer,
        })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None,
        players,
        size: spec.size,
        seed: spec.seed,
        difficulty: realm_game::Difficulty::ALL[(arg("--difficulty", 1) as usize).min(2)],
        goal: Default::default(),
    };
    let idle = arg("--idle", 0) == 1;
    let mut s = match GameSession::new_game(content.clone(), &setup) {
        Ok(s) => s,
        Err(e) => {
            r.errors.push(format!("new_game: {e}"));
            return r;
        }
    };
    let mut last_saved_week = 0;
    let mut last_printed = 0;
    while s.winner().is_none() && s.world.date.day <= max_day {
        let player = s.world.current_player;
        if s.world.player(player).is_none_or(|p| p.defeated) {
            r.errors.push("a defeated player is on turn".into());
            break;
        }
        if wipe_day > 0 && wipe(&mut s, wipe_day, &mut wiped) {
            wiped_on = Some(s.world.date.day);
            r.rehired_after = Some(None);
        }
        let before = snapshot(&s, player);
        let owners: Vec<_> = s.towns.iter().map(|t| t.owner).collect();
        s.log.clear();
        let clock = std::time::Instant::now();
        let status = if idle && player == PlayerId(0) {
            match s.end_turn() {
                Ok(_) => AiStatus::TurnEnded,
                Err(_) => AiStatus::NeedsHumanBattle,
            }
        } else {
            play_turn(&mut s)
        };
        let spent = clock.elapsed().as_millis();
        r.slowest_turn_ms = r.slowest_turn_ms.max(spent);
        r.turn_ms += spent;
        r.turns += 1;
        for line in &s.log {
            let notable = ["battle", "captured", "joins", "wins", "defeated", "falls"];
            if trace && notable.iter().any(|w| line.contains(w)) {
                println!("  day {} P{}: {line}", s.world.date.day, player.0);
            }
            if line.ends_with("enters battle!") {
                r.battles += 1;
            }
            if line.ends_with("has been captured.") {
                r.captures += 1;
            }
            if line.starts_with("Traded ") {
                r.trades += 1;
            }
            if line.contains(" learns ") {
                r.spells_learnt += 1;
            }
            if line.contains("could not start") {
                r.errors.push(line.clone());
            }
        }
        if status == AiStatus::NeedsHumanBattle {
            let why = s.auto_resolve().err().map_or_else(
                || "battle left unresolved".to_string(),
                |e| format!("auto_resolve: {e}"),
            );
            r.errors.push(why);
            break;
        }
        if snapshot(&s, player) == before
            && owners == s.towns.iter().map(|t| t.owner).collect::<Vec<_>>()
        {
            r.idle_turns += 1;
        }
        let robbed = s
            .towns
            .iter()
            .zip(&owners)
            .any(|(t, &was)| was.is_some_and(|w| w != player) && t.owner == Some(player));
        if robbed && r.first_blood.is_none() {
            r.first_blood = Some((player.0 as usize, s.world.date.day));
        }
        observe(&s, &mut r);
        // The date may have moved on with the turn, so sample under the day it was played.
        let played_on = s.world.date;
        sample(&s, player, &mut r);
        if let (Some(on), Some(None)) = (wiped_on, r.rehired_after) {
            if player == PlayerId(1) && s.world.heroes.iter().any(|h| h.owner == player) {
                r.rehired_after = Some(Some(played_on.day - on));
            }
        }
        let day = s.world.date.day;
        if trace && day % (arg("--every", 10) as u32).max(1) == 0 && day != last_printed {
            last_printed = day;
            print_state(&s);
        }
        let week = s.world.date.week();
        if week >= last_saved_week + 4 {
            last_saved_week = week;
            check_save(&s, content, &mut r);
        }
        if r.turns > max_day * 8 + 8 {
            r.errors.push("the calendar stopped advancing".into());
            break;
        }
    }
    r.days = s.world.date.day;
    r.winner = s.winner().map(|p| p.0 as usize);
    r.stock = s
        .world
        .players
        .iter()
        .filter(|p| !p.defeated)
        .map(|p| p.resources)
        .collect();
    r
}

fn strength(content: &Content, army: &Army) -> u64 {
    army.stacks()
        .filter_map(|st| {
            let u = content.unit(&st.unit)?;
            Some(u64::from(st.count) * u64::try_from(u.hit_points * (u.attack + u.defense)).ok()?)
        })
        .sum()
}

fn print_state(s: &GameSession) {
    println!("day {}", s.world.date.day);
    for p in &s.world.players {
        let res: Vec<_> = ResourceKind::ALL
            .iter()
            .map(|&k| p.resources.get(k))
            .collect();
        println!("  {} {} res {res:?}", p.id.0, p.faction);
        for h in s.world.heroes.iter().filter(|h| h.owner == p.id) {
            println!(
                "    hero {} at {:?} lvl {} str {}",
                h.id.0,
                (h.position.x, h.position.y),
                h.level,
                strength(&s.content, &h.army)
            );
        }
        for t in s.towns.iter().filter(|t| t.owner == Some(p.id)) {
            let dwell = t
                .built
                .iter()
                .filter(|b| b.as_str().contains("dwelling"))
                .count();
            println!(
                "    town {} at {:?} built {} dwell {dwell} garrison {}",
                t.id.0,
                (t.position.x, t.position.y),
                t.built.len(),
                strength(&s.content, &t.garrison)
            );
        }
    }
    let mines = s
        .world
        .objects
        .values()
        .filter(|o| matches!(o, realm_adventure::MapObject::Mine { .. }))
        .count();
    let guards = s
        .world
        .objects
        .values()
        .filter(|o| matches!(o, realm_adventure::MapObject::Guard { .. }))
        .count();
    println!("  mines {mines} guards left {guards}");
}

fn specs(factions: usize, base: u64, seeds: u64, multi_seeds: u64) -> Vec<Spec> {
    let mut all = Vec::new();
    for size in [MapSize::Small, MapSize::Medium] {
        for a in 0..factions {
            for b in (a + 1)..factions {
                for seed in 0..seeds {
                    // Both seat orders on the same map cancel out any seat advantage.
                    for pair in [[a, b], [b, a]] {
                        all.push(Spec {
                            factions: pair.to_vec(),
                            size,
                            seed: base + seed,
                        });
                    }
                }
            }
        }
        for count in [3, 4] {
            for seed in 0..multi_seeds {
                all.push(Spec {
                    factions: (0..count).map(|i| (i + seed as usize) % factions).collect(),
                    size,
                    seed: base + 4000 + seed,
                });
            }
        }
    }
    all
}

fn arg(name: &str, default: u64) -> u64 {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn percent(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}

fn main() {
    let content = match Content::load_embedded() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("content: {e}");
            std::process::exit(1);
        }
    };
    let max_day = arg("--max-day", 200) as u32;
    // `--trace SEED`: print one two-player game every ten days instead of running the suite.
    if std::env::args().any(|a| a == "--trace") {
        // `--table 1,2,0` seats those factions in that order.
        let args: Vec<String> = std::env::args().collect();
        let table = args
            .iter()
            .position(|a| a == "--table")
            .and_then(|i| args.get(i + 1))
            .map_or_else(
                || vec![0, 1],
                |t| t.split(',').filter_map(|n| n.parse().ok()).collect(),
            );
        let spec = Spec {
            factions: table,
            size: if arg("--medium", 0) == 1 {
                MapSize::Medium
            } else {
                MapSize::Small
            },
            seed: arg("--trace", 1000),
        };
        let r = play(&content, &spec, max_day, true);
        println!(
            "winner {:?} day {} battles {} captures {}",
            r.winner, r.days, r.battles, r.captures
        );
        return;
    }
    let all = specs(
        content.factions.len(),
        arg("--seed-base", 1000),
        arg("--seeds", 60),
        arg("--multi-seeds", 45),
    );
    let started = std::time::Instant::now();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Result<Record, String>)>> = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(spec) = all.get(i) else { break };
                let outcome =
                    catch_unwind(AssertUnwindSafe(|| play(&content, spec, max_day, false)))
                        .map_err(|p| {
                            p.downcast_ref::<String>()
                                .cloned()
                                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                                .unwrap_or_else(|| "unknown panic".into())
                        });
                results
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((i, outcome));
            });
        }
    });
    let mut results = results.into_inner().unwrap_or_else(|e| e.into_inner());
    results.sort_by_key(|(i, _)| *i);
    report(&content, &all, &results);
    eprintln!(
        "({:.0}s on {workers} threads)",
        started.elapsed().as_secs_f64()
    );
}

fn describe(content: &Content, spec: &Spec) -> String {
    let names: Vec<_> = spec
        .factions
        .iter()
        .map(|&f| content.factions[f].id.to_string())
        .collect();
    format!("{:?} seed {} [{}]", spec.size, spec.seed, names.join(", "))
}

fn report(content: &Content, all: &[Spec], results: &[(usize, Result<Record, String>)]) {
    let id = |f: usize| -> &FactionId { &content.factions[f].id };
    let games: Vec<(&Spec, &Record)> = results
        .iter()
        .filter_map(|(i, r)| r.as_ref().ok().map(|r| (&all[*i], r)))
        .collect();
    let panics: Vec<_> = results
        .iter()
        .filter_map(|(i, r)| r.as_ref().err().map(|e| (&all[*i], e)))
        .collect();
    println!("games: {}   panics: {}", results.len(), panics.len());
    for (spec, why) in panics.iter().take(10) {
        println!("  PANIC {}: {why}", describe(content, spec));
    }
    let mut errors: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    for (spec, r) in &games {
        for e in &r.errors {
            errors
                .entry(e)
                .or_insert_with(|| (0, describe(content, spec)))
                .0 += 1;
        }
    }
    println!(
        "session errors: {}",
        errors.values().map(|e| e.0).sum::<usize>()
    );
    for (e, (n, first)) in errors.iter().take(15) {
        println!("  {n} x {e}   (first: {first})");
    }

    println!("\ntwo-player pairings (win rate of the first-named faction among decided games)");
    for size in [None, Some(MapSize::Small), Some(MapSize::Medium)] {
        println!(
            "  {}",
            size.map_or("all sizes".to_string(), |s| format!("{s:?}"))
        );
        for a in 0..content.factions.len() {
            for b in (a + 1)..content.factions.len() {
                let (mut games_n, mut won_a, mut won_b) = (0, 0, 0);
                for (spec, r) in &games {
                    let f = &spec.factions;
                    if f.len() != 2
                        || size.is_some_and(|s| s != spec.size)
                        || !(f.contains(&a) && f.contains(&b))
                    {
                        continue;
                    }
                    games_n += 1;
                    match r.winner.map(|w| f[w]) {
                        Some(w) if w == a => won_a += 1,
                        Some(_) => won_b += 1,
                        None => {}
                    }
                }
                println!(
                    "    {:>11} vs {:<11} {:5.1}%  ({won_a}-{won_b}, {} undecided of {games_n})",
                    id(a).as_str(),
                    id(b).as_str(),
                    percent(won_a, won_a + won_b),
                    games_n - won_a - won_b,
                );
            }
        }
    }
    for count in [2, 3, 4] {
        let of: Vec<_> = games
            .iter()
            .filter(|(s, _)| s.factions.len() == count)
            .collect();
        let mut seats = vec![0usize; count];
        let mut wins = vec![0usize; content.factions.len()];
        let mut seated = vec![0usize; content.factions.len()];
        for (spec, r) in &of {
            for &f in &spec.factions {
                seated[f] += 1;
            }
            if let Some(w) = r.winner {
                seats[w] += 1;
                wins[spec.factions[w]] += 1;
            }
        }
        let by_faction: Vec<_> = (0..wins.len())
            .map(|f| format!("{} {:.1}%", id(f), percent(wins[f], seated[f])))
            .collect();
        println!(
            "\n{count} players: {} games; wins per seat taken: {}\n  wins by seat: {seats:?}",
            of.len(),
            by_faction.join(", ")
        );
    }

    println!("\nseat fairness (share of decided games won by each seat; fair share in brackets)");
    for count in [2, 3, 4] {
        let of: Vec<&Record> = games
            .iter()
            .filter(|(s, _)| s.factions.len() == count)
            .map(|(_, r)| *r)
            .collect();
        let decided = of.iter().filter(|r| r.winner.is_some()).count();
        if decided == 0 {
            continue;
        }
        let share = |seat| {
            percent(
                of.iter().filter(|r| r.winner == Some(seat)).count(),
                decided,
            )
        };
        let shares: Vec<String> = (0..count).map(|s| format!("{:.1}%", share(s))).collect();
        let first: Vec<_> = of.iter().filter(|r| r.first_blood.is_some()).collect();
        let strikers: Vec<usize> = (0..count)
            .map(|s| {
                first
                    .iter()
                    .filter(|r| r.first_blood.is_some_and(|f| f.0 == s))
                    .count()
            })
            .collect();
        let paid = first
            .iter()
            .filter(|r| r.first_blood.map(|f| f.0) == r.winner)
            .count();
        println!(
            "  {count}p: [{}] (fair {:.1}%)  first rival town taken by seat {strikers:?}; that seat then wins {:.1}%",
            shares.join(", "),
            100.0 / count as f64,
            percent(paid, first.len()),
        );
    }

    println!("\ngame length and activity");
    for size in [MapSize::Small, MapSize::Medium] {
        for count in [2, 3, 4] {
            let of: Vec<_> = games
                .iter()
                .filter(|(s, _)| s.size == size && s.factions.len() == count)
                .collect();
            if of.is_empty() {
                continue;
            }
            let n = of.len();
            let decided: Vec<u32> = of
                .iter()
                .filter(|(_, r)| r.winner.is_some())
                .map(|(_, r)| r.days)
                .collect();
            let sum = |f: fn(&Record) -> u32| of.iter().map(|(_, r)| u64::from(f(r))).sum::<u64>();
            println!(
                "  {size:?} {count}p: stalemates {} ({:.1}%), avg decided length {:.1} days, battles/game {:.1}, town captures/game {:.1}, idle AI turns {:.1}%",
                n - decided.len(),
                percent(n - decided.len(), n),
                decided.iter().sum::<u32>() as f64 / decided.len().max(1) as f64,
                sum(|r| r.battles) as f64 / n as f64,
                sum(|r| r.captures) as f64 / n as f64,
                100.0 * sum(|r| r.idle_turns) as f64 / sum(|r| r.turns).max(1) as f64,
            );
        }
    }
    if let Some((spec, r)) = games.iter().max_by_key(|(_, r)| r.slowest_turn_ms) {
        let turns: u64 = games.iter().map(|(_, r)| u64::from(r.turns)).sum();
        println!(
            "  computer turn time: average {:.1} ms, slowest {} ms ({}) with {} threads busy",
            games.iter().map(|(_, r)| r.turn_ms).sum::<u128>() as f64 / turns.max(1) as f64,
            r.slowest_turn_ms,
            describe(content, spec),
            std::thread::available_parallelism().map_or(4, |n| n.get()),
        );
    }
    let per_game = |f: fn(&Record) -> u32| {
        games.iter().map(|(_, r)| u64::from(f(r))).sum::<u64>() as f64 / games.len().max(1) as f64
    };
    println!(
        "  per game: spells learnt {:.1}, market trades {:.1}",
        per_game(|r| r.spells_learnt),
        per_game(|r| r.trades),
    );
    println!("  stalemate examples:");
    for (spec, r) in games
        .iter()
        .filter(|(_, r)| r.winner.is_none() && r.errors.is_empty())
        .take(6)
    {
        println!(
            "    {} battles {} captures {}",
            describe(content, spec),
            r.battles,
            r.captures
        );
    }

    println!("\nper week, players still in the game (2-player games): heroes, turns ended without a hero, mines");
    let mut weeks: BTreeMap<u32, [u64; 4]> = BTreeMap::new();
    for (_, r) in games.iter().filter(|(s, _)| s.factions.len() == 2) {
        for (w, v) in &r.weeks {
            let into = weeks.entry(*w).or_default();
            for i in 0..4 {
                into[i] += v[i];
            }
        }
    }
    for (w, v) in weeks.iter().take(10) {
        println!(
            "  week {w:>2}: heroes {:.2}, heroless turns {:5.1}%, mines {:.2}  ({} turns)",
            v[1] as f64 / v[0].max(1) as f64,
            percent(v[2] as usize, v[0] as usize),
            v[3] as f64 / v[0].max(1) as f64,
            v[0]
        );
    }
    let wiped: Vec<Option<u32>> = games.iter().filter_map(|(_, r)| r.rehired_after).collect();
    if !wiped.is_empty() {
        let back: Vec<u32> = wiped.iter().flatten().copied().collect();
        println!(
            "  wiped seats: {}, hired again: {} ({:.1}%), days without a hero on average {:.1}",
            wiped.len(),
            back.len(),
            percent(back.len(), wiped.len()),
            back.iter().sum::<u32>() as f64 / back.len().max(1) as f64
        );
        for (spec, _) in games
            .iter()
            .filter(|(_, r)| r.rehired_after == Some(None))
            .take(4)
        {
            println!("    never hired again: {}", describe(content, spec));
        }
    }

    let seats: usize = games.iter().map(|(s, _)| s.factions.len()).sum();
    let hired = games
        .iter()
        .flat_map(|(_, r)| &r.most_heroes)
        .filter(|&&n| n > 1)
        .count();
    println!(
        "\nseats that ever had a second hero: {:.1}%",
        percent(hired, seats)
    );

    println!("\nbuildings (share of games with the faction in which it was built)");
    let mut never = Vec::new();
    for b in &content.buildings {
        let eligible: Vec<_> = games
            .iter()
            .filter(|(s, _)| {
                b.faction
                    .as_ref()
                    .is_none_or(|f| s.factions.iter().any(|&i| id(i) == f))
            })
            .collect();
        let with = eligible
            .iter()
            .filter(|(_, r)| r.built.contains(b.id.as_str()))
            .count();
        if with == 0 {
            never.push(b.id.to_string());
        }
        if matches!(b.effect, BuildingEffect::Dwelling { tier } if tier >= 5) || b.faction.is_none()
        {
            println!(
                "  {:<28} {:5.1}%",
                b.id.as_str(),
                percent(with, eligible.len())
            );
        }
    }
    println!("  never built: {never:?}");

    println!("\ncreatures (share of games with the faction in which it was fielded)");
    let mut unused = Vec::new();
    for u in &content.units {
        let eligible: Vec<_> = games
            .iter()
            .filter(|(s, _)| s.factions.iter().any(|&i| id(i) == &u.faction))
            .collect();
        let with = eligible
            .iter()
            .filter(|(_, r)| r.fielded.contains(u.id.as_str()))
            .count();
        if with == 0 {
            unused.push(u.id.to_string());
        }
        if u.tier >= 5 {
            println!(
                "  {:<28} {:5.1}%",
                u.id.as_str(),
                percent(with, eligible.len())
            );
        }
    }
    println!("  never recruited: {unused:?}");

    println!("\nstockpiles of surviving players at game end (average / largest)");
    let stocks: Vec<&Resources> = games.iter().flat_map(|(_, r)| &r.stock).collect();
    for kind in ResourceKind::ALL {
        let total: i64 = stocks.iter().map(|s| s.get(kind)).sum();
        let most = stocks.iter().map(|s| s.get(kind)).max().unwrap_or(0);
        println!(
            "  {kind:?}: {} / {most}",
            total / stocks.len().max(1) as i64
        );
    }
}
