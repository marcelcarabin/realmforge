//! Loads a saved game and lets the computer play every seat for a while, printing the state.
//! Handy for seeing what a computer rival does from a position a player reported.
//!
//! `cargo run --release -p realm-game --example replay -- SAVE.json [--days N]`

use realm_adventure::MapObject;
use realm_ai::{play_turn, AiStatus};
use realm_content::Content;
use realm_core::{Army, Controller};
use realm_game::GameSession;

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
        let mines = s
            .world
            .objects
            .values()
            .filter(|o| matches!(o, MapObject::Mine { owner: Some(o), .. } if *o == p.id))
            .count();
        println!(
            "  {} {} {:?} defeated {} gold {} mines {mines}",
            p.id.0, p.faction, p.controller, p.defeated, p.resources.gold
        );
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
            println!(
                "    town {} {:?} built {:?} garrison {}",
                t.id.0,
                (t.position.x, t.position.y),
                t.built,
                strength(&s.content, &t.garrison)
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(file) = args.get(1) else {
        eprintln!("usage: replay SAVE.json [--days N]");
        std::process::exit(2);
    };
    let days: u32 = args
        .iter()
        .position(|a| a == "--days")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let content = Content::load_embedded().expect("content");
    let json = std::fs::read_to_string(file).expect("read save");
    let mut s = GameSession::load_json(content, &json).expect("load save");
    print_state(&s);
    // Every seat is played by the computer from here on.
    for p in &mut s.world.players {
        p.controller = Controller::Computer;
    }
    let end = s.world.date.day + days;
    while s.winner().is_none() && s.world.date.day < end {
        if play_turn(&mut s) == AiStatus::NeedsHumanBattle && s.auto_resolve().is_err() {
            break;
        }
        for line in s.log.drain(..) {
            if line.contains("battle") || line.contains("joins") || line.contains("captured") {
                println!("  | {line}");
            }
        }
        if s.world.current_player.0 == 0 {
            print_state(&s);
        }
    }
    println!("winner {:?}", s.winner());
}
