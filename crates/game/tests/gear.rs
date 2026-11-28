//! Wearing, packing and handing over treasures, and old saves' plain lists of them.

use realm_content::Content;
use realm_core::{ArtifactId, Controller, HeroId, Place, PlayerId, Slot};
use realm_game::{GameSession, MapSize, NewGame, PlayerSetup};

fn game() -> GameSession {
    let content = Content::load_embedded().expect("content");
    let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
    let players = vec![
        PlayerSetup { name: "A".into(), faction: f[0].clone(), controller: Controller::Human },
        PlayerSetup { name: "B".into(), faction: f[1].clone(), controller: Controller::Computer },
    ];
    let setup = NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() };
    GameSession::new_game(content, &setup).expect("game starts")
}

fn hero_of(s: &GameSession, player: u8) -> HeroId {
    s.world.heroes.iter().find(|h| h.owner == PlayerId(player)).expect("hero").id
}

/// A second hero of player 0 beside the first.
fn companion(s: &mut GameSession, of: HeroId) -> HeroId {
    let at = s.world.hero(of).unwrap().position;
    let spot = at
        .neighbors()
        .into_iter()
        .find(|t| s.world.map.passable(*t) && s.world.hero_at(*t).is_none() && !s.world.objects.contains_key(t))
        .expect("room");
    let faction = s.current_player().faction.clone();
    s.spawn_hero(PlayerId(0), &faction, spot, false).expect("spawned")
}

fn give(s: &mut GameSession, hero: HeroId, id: &str) {
    let item = s.content.item(&ArtifactId::new(id)).expect("artifact");
    s.world.hero_mut(hero).unwrap().gear.receive(item).expect("room");
}

fn worn(s: &GameSession, hero: HeroId, slot: Slot) -> Option<String> {
    s.world.hero(hero).unwrap().gear.worn(slot).map(|a| a.id.to_string())
}

fn packed(s: &GameSession, hero: HeroId) -> Vec<String> {
    s.world.hero(hero).unwrap().gear.pack().iter().map(|a| a.id.to_string()).collect()
}

#[test]
fn a_hero_swaps_its_own_gear_and_keeps_no_focus_it_cannot_hold() {
    let mut s = game();
    let a = hero_of(&s, 0);
    give(&mut s, a, "moonwell_diadem"); // +2 lore, worn
    give(&mut s, a, "watchfire_helm");
    let full = s.world.hero(a).unwrap().max_focus();
    s.world.hero_mut(a).unwrap().focus = full;
    s.move_gear(a, Place::Pack(0), a, Place::Worn(Slot::Head)).unwrap();
    assert_eq!(worn(&s, a, Slot::Head).as_deref(), Some("watchfire_helm"));
    assert_eq!(packed(&s, a), ["moonwell_diadem"]);
    let h = s.world.hero(a).unwrap();
    assert_eq!((h.max_focus(), h.focus), (full - 20, full - 20));
    assert!(s.move_gear(a, Place::Pack(0), a, Place::Worn(Slot::Feet)).is_err(), "not boots");
}

#[test]
fn gear_moves_only_for_the_player_on_turn_and_between_heroes_who_meet() {
    let mut s = game();
    let (a, rival) = (hero_of(&s, 0), hero_of(&s, 1));
    give(&mut s, a, "tin_gorget");
    give(&mut s, rival, "ember_signet");
    assert!(s.move_gear(rival, Place::Worn(Slot::LeftRing), rival, Place::Pack(0)).is_err(), "not their turn");
    assert!(s.move_gear(a, Place::Worn(Slot::Neck), rival, Place::Pack(0)).is_err());
    let b = companion(&mut s, a);
    s.world.hero_mut(b).unwrap().position.x += 9;
    assert!(s.give_gear(a, Place::Worn(Slot::Neck), b).is_err(), "too far apart");
    assert_eq!(worn(&s, a, Slot::Neck).as_deref(), Some("tin_gorget"));
}

#[test]
fn a_gift_is_worn_if_there_is_a_place_and_a_drag_swaps_across() {
    let mut s = game();
    let a = hero_of(&s, 0);
    let b = companion(&mut s, a);
    give(&mut s, a, "tin_gorget");
    give(&mut s, a, "chalk_charm");
    give(&mut s, b, "millpond_pendant");
    s.give_gear(a, Place::Pack(0), b).unwrap();
    assert_eq!(packed(&s, b), ["chalk_charm"], "the neck is taken");
    s.move_gear(a, Place::Worn(Slot::Neck), b, Place::Worn(Slot::Neck)).unwrap();
    assert_eq!(worn(&s, b, Slot::Neck).as_deref(), Some("tin_gorget"));
    assert_eq!(worn(&s, a, Slot::Neck).as_deref(), Some("millpond_pendant"));
    assert!(s.give_gear(a, Place::Pack(3), b).is_err(), "nothing there");
}

#[test]
fn an_old_saves_list_goes_into_slots_where_it_fits_and_the_pack_where_it_does_not() {
    let mut s = game();
    let a = hero_of(&s, 0);
    let mut json: serde_json::Value = serde_json::from_str(&s.save_json().unwrap()).unwrap();
    let old = ["drovers_boots", "whetted_spur", "watchfire_helm", "signal_hatchet", "nightwatch_mantle", "ember_signet"];
    let list: Vec<serde_json::Value> = old
        .iter()
        .map(|id| {
            let bonus = s.content.artifact(&ArtifactId::new(*id)).unwrap().bonus;
            // Exactly what old saves held: an id and a bonus.
            serde_json::json!({ "id": id, "bonus": bonus })
        })
        .collect();
    for hero in json["world"]["heroes"].as_array_mut().unwrap() {
        let hero = hero.as_object_mut().unwrap();
        hero.remove("gear");
        if hero["id"] == serde_json::json!(a) {
            hero.insert("artifacts".into(), list.clone().into());
        }
    }
    s = GameSession::load_json(Content::load_embedded().unwrap(), &json.to_string()).expect("old save loads");
    assert_eq!(worn(&s, a, Slot::Feet).as_deref(), Some("drovers_boots"));
    assert_eq!(packed(&s, a), ["whetted_spur"]);
    assert_eq!(worn(&s, a, Slot::LeftRing).as_deref(), Some("ember_signet"));
    let h = s.world.hero(a).unwrap();
    assert!(h.loose_artifacts.is_empty());
    assert_eq!(h.gear.len(), old.len());
    assert_eq!(h.gear.complete_sets().len(), 1, "the set is known again from the content");
    let again = s.save_json().unwrap();
    assert!(!again.contains("\"artifacts\":"), "the old field is never written");
    let reloaded = GameSession::load_json(Content::load_embedded().unwrap(), &again).unwrap();
    assert_eq!(reloaded.world.hero(a), s.world.hero(a));
}
