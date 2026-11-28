//! Spells cast on the adventure map, through the public session API.

use realm_adventure::MapObject;
use realm_content::Content;
use realm_core::{Controller, HeroId, PlayerId, SpellId, Tile, TownId};
use realm_game::{GameError, GameSession, MapCast, MapSize, NewGame, PlayerSetup, SpellError};

fn game() -> GameSession {
    let content = Content::load_embedded().expect("content");
    let players = content
        .factions
        .iter()
        .take(2)
        .map(|f| PlayerSetup { name: f.name.clone(), faction: f.id.clone(), controller: Controller::Human })
        .collect();
    let setup = NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 5, difficulty: Default::default(), goal: Default::default() };
    GameSession::new_game(content, &setup).expect("starts")
}

/// The first player's hero, taught `spells` and given plenty of focus.
fn caster(s: &mut GameSession, spells: &[&str]) -> HeroId {
    let h = s.world.heroes.iter_mut().find(|h| h.owner == PlayerId(0)).expect("hero");
    h.spells.extend(spells.iter().map(|id| SpellId::new(*id)));
    h.focus = 100;
    h.id
}

fn spell(id: &str) -> SpellId {
    SpellId::new(id)
}

fn focus(s: &GameSession, hero: HeroId) -> i32 {
    s.world.hero(hero).expect("hero").focus
}

fn cost(s: &GameSession, id: &str) -> i32 {
    s.content.spell(&spell(id)).expect("spell").focus_cost
}

/// Ends turns until the first player's next turn.
fn next_day(s: &mut GameSession) {
    s.end_turn().expect("ends");
    while s.world.current_player != PlayerId(0) {
        s.end_turn().expect("ends");
    }
}

/// A free open tile at least `far` tiles from every town.
fn wilderness(s: &GameSession, far: i32) -> Tile {
    let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
    (0..h)
        .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
        .find(|&t| {
            s.world.map.passable(t)
                && !s.world.objects.contains_key(&t)
                && s.world.hero_at(t).is_none()
                && s.towns.iter().all(|town| (town.position.x - t.x).abs().max((town.position.y - t.y).abs()) >= far)
        })
        .expect("open ground")
}

fn own_town(s: &GameSession) -> TownId {
    s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).expect("town").id
}

#[test]
fn far_sight_lifts_the_fog_round_the_hero_and_costs_focus() {
    let mut s = game();
    let hero = caster(&mut s, &["kestrel_eye"]);
    let at = s.world.hero(hero).unwrap().position;
    let edge = (6..=12)
        .flat_map(|d| [Tile::new(at.x + d, at.y), Tile::new(at.x - d, at.y), Tile::new(at.x, at.y + d), Tile::new(at.x, at.y - d)])
        .find(|&t| s.world.map.contains(t) && !s.world.visible(PlayerId(0), t))
        .expect("fog within reach");
    let cast = s.cast_adventure_spell(hero, &spell("kestrel_eye"), None).expect("casts");
    assert!(matches!(cast, MapCast::Revealed { tiles } if tiles > 0), "{cast:?}");
    assert!(s.world.visible(PlayerId(0), edge));
    assert_eq!(focus(&s, hero), 100 - cost(&s, "kestrel_eye"));
    assert!(s.log.last().unwrap().contains("Kestrel's Eye"), "{:?}", s.log.last());
}

#[test]
fn each_map_spell_is_cast_once_a_day() {
    let mut s = game();
    let hero = caster(&mut s, &["kestrel_eye", "glimmer_dowsing"]);
    s.cast_adventure_spell(hero, &spell("kestrel_eye"), None).expect("first cast");
    let left = focus(&s, hero);
    assert_eq!(
        s.cast_adventure_spell(hero, &spell("kestrel_eye"), None),
        Err(GameError::Spell(SpellError::CastToday))
    );
    assert_eq!(focus(&s, hero), left, "a refused cast costs nothing");
    // Another spell is still free to cast today.
    s.cast_adventure_spell(hero, &spell("glimmer_dowsing"), None).expect("other spell");
    next_day(&mut s);
    s.cast_adventure_spell(hero, &spell("kestrel_eye"), None).expect("again the next day");
}

#[test]
fn stride_adds_movement_with_arcana() {
    let mut s = game();
    let hero = caster(&mut s, &["tailwind_stride"]);
    let (before, arcana) = {
        let h = s.world.hero(hero).unwrap();
        (h.movement, h.effective_attributes().arcana)
    };
    let cast = s.cast_adventure_spell(hero, &spell("tailwind_stride"), None).expect("casts");
    let points = 400 + 40 * arcana;
    assert_eq!(cast, MapCast::Movement { points });
    assert_eq!(s.world.hero(hero).unwrap().movement, before + points);
}

#[test]
fn dowsing_finds_hidden_treasure_nearby_but_not_far_away() {
    let mut s = game();
    let hero = caster(&mut s, &["glimmer_dowsing"]);
    let at = s.world.hero(hero).unwrap().position;
    // Only our own two treasures on the map: one hidden 15 tiles off, one far beyond reach.
    s.world.objects.retain(|_, o| !matches!(o, MapObject::Pile { .. } | MapObject::Chest { .. } | MapObject::Relic { .. }));
    let hidden = |s: &GameSession, t: Tile| s.world.map.contains(t) && !s.world.visible(PlayerId(0), t) && !s.world.objects.contains_key(&t);
    let near = [Tile::new(at.x + 15, at.y), Tile::new(at.x - 15, at.y), Tile::new(at.x, at.y + 15), Tile::new(at.x, at.y - 15)]
        .into_iter()
        .find(|&t| hidden(&s, t))
        .expect("a hidden tile 15 away");
    s.world.objects.insert(near, MapObject::Chest { gold: 500 });
    let far = (0..s.world.map.height as i32)
        .flat_map(|y| (0..s.world.map.width as i32).map(move |x| Tile::new(x, y)))
        .find(|&t| hidden(&s, t) && (t.x - at.x).pow(2) + (t.y - at.y).pow(2) > 30 * 30)
        .expect("a far tile");
    s.world.objects.insert(far, MapObject::Pile { kind: realm_core::ResourceKind::Gold, amount: 300 });

    let cast = s.cast_adventure_spell(hero, &spell("glimmer_dowsing"), None).expect("casts");
    assert_eq!(cast, MapCast::Treasures { found: 1 });
    assert!(s.world.visible(PlayerId(0), near));
    assert!(!s.world.visible(PlayerId(0), far));
}

#[test]
fn hearth_call_carries_the_hero_to_the_nearest_town_and_ends_its_day() {
    let mut s = game();
    let hero = caster(&mut s, &["hearth_call"]);
    let home = own_town(&s);
    // A second town of ours, far from where the hero will stand.
    let second = s.towns.iter().find(|t| t.owner != Some(PlayerId(0))).expect("other town").id;
    s.towns[second.0 as usize].owner = Some(PlayerId(0));
    let gate = s.town(home).unwrap().position;
    // Out in the wild, nearer home than the second town.
    let spot = {
        let other = s.town(second).unwrap().position;
        let d = |a: Tile, b: Tile| (a.x - b.x).pow(2) + (a.y - b.y).pow(2);
        let (w, h) = (s.world.map.width as i32, s.world.map.height as i32);
        (0..h)
            .flat_map(|y| (0..w).map(move |x| Tile::new(x, y)))
            .filter(|&t| s.world.map.passable(t) && !s.world.objects.contains_key(&t) && s.world.hero_at(t).is_none())
            .find(|&t| d(t, gate) >= 36 && d(t, gate) < d(t, other))
            .expect("a spot nearer home")
    };
    s.world.hero_mut(hero).unwrap().position = spot;
    assert_eq!(s.homeward_towns(hero).first(), Some(&home));

    // The plain spell cannot be steered elsewhere.
    assert_eq!(
        s.cast_adventure_spell(hero, &spell("hearth_call"), Some(second)),
        Err(GameError::Spell(SpellError::BadTown))
    );
    let cast = s.cast_adventure_spell(hero, &spell("hearth_call"), None).expect("casts");
    assert_eq!(cast, MapCast::Teleported { town: home });
    let h = s.world.hero(hero).unwrap();
    assert_eq!((h.position, h.movement), (gate, 0));
    assert!(s.log.last().unwrap().contains("arrives in"), "{:?}", s.log.last());
}

#[test]
fn lantern_road_goes_to_any_free_town_the_caster_names() {
    let mut s = game();
    let hero = caster(&mut s, &["lantern_road"]);
    let rival = s.towns.iter().find(|t| t.owner == Some(PlayerId(1))).expect("rival town").id;
    let far = wilderness(&s, 6);
    s.world.hero_mut(hero).unwrap().position = far;
    // Not a rival's town.
    assert_eq!(
        s.cast_adventure_spell(hero, &spell("lantern_road"), Some(rival)),
        Err(GameError::Spell(SpellError::BadTown))
    );
    // A second town of ours, which need not be the nearest.
    let second = s.towns.iter().find(|t| t.owner.is_none() || t.id == rival).expect("another town").id;
    s.towns[second.0 as usize].owner = Some(PlayerId(0));
    let towns = s.homeward_towns(hero);
    assert_eq!(towns.len(), 2);
    let pick = towns[1];
    assert_eq!(s.cast_adventure_spell(hero, &spell("lantern_road"), Some(pick)), Ok(MapCast::Teleported { town: pick }));
    assert_eq!(s.world.hero(hero).unwrap().position, s.town(pick).unwrap().position);
    // Standing in one of its two towns, only the other is on offer.
    assert_eq!(s.homeward_towns(hero), vec![towns[0]]);
}

#[test]
fn a_town_holding_another_hero_is_not_free() {
    let mut s = game();
    let hero = caster(&mut s, &["hearth_call"]);
    let home = own_town(&s);
    let far = wilderness(&s, 6);
    s.world.hero_mut(hero).unwrap().position = far;
    // Someone else stands in the gate.
    let gate = s.town(home).unwrap().position;
    let other = s.world.heroes.iter_mut().find(|h| h.owner == PlayerId(1)).unwrap();
    other.position = gate;
    assert_eq!(s.cast_adventure_spell(hero, &spell("hearth_call"), None), Err(GameError::Spell(SpellError::NoTown)));
    assert_eq!(focus(&s, hero), 100);
}

#[test]
fn refusals_say_why_and_change_nothing() {
    let mut s = game();
    let hero = caster(&mut s, &["ember_spark"]);
    assert_eq!(s.cast_adventure_spell(hero, &spell("kestrel_eye"), None), Err(GameError::Spell(SpellError::NotKnown)));
    assert_eq!(s.cast_adventure_spell(hero, &spell("ember_spark"), None), Err(GameError::Spell(SpellError::BattleOnly)));
    assert_eq!(s.cast_adventure_spell(hero, &spell("no_such"), None), Err(GameError::Spell(SpellError::UnknownSpell)));
    s.world.hero_mut(hero).unwrap().spells.push(spell("kestrel_eye"));
    s.world.hero_mut(hero).unwrap().focus = 1;
    assert_eq!(
        s.cast_adventure_spell(hero, &spell("kestrel_eye"), None),
        Err(GameError::Spell(SpellError::NotEnoughFocus))
    );
    assert_eq!(s.map_spell_refusal(hero, &spell("kestrel_eye")), Some(GameError::Spell(SpellError::NotEnoughFocus)));
    let rival = s.world.heroes.iter().find(|h| h.owner == PlayerId(1)).unwrap().id;
    assert_eq!(s.cast_adventure_spell(rival, &spell("kestrel_eye"), None), Err(GameError::NotYourTurn));
    assert_eq!(focus(&s, hero), 1);
    assert!(s.world.hero(hero).unwrap().cast_today.is_empty());
}

#[test]
fn casting_is_deterministic() {
    let run = || {
        let mut s = game();
        let hero = caster(&mut s, &["kestrel_eye", "glimmer_dowsing", "tailwind_stride"]);
        let casts: Vec<_> = ["kestrel_eye", "glimmer_dowsing", "tailwind_stride"]
            .iter()
            .map(|id| s.cast_adventure_spell(hero, &spell(id), None).unwrap())
            .collect();
        (casts, s.save_json().unwrap())
    };
    assert_eq!(run(), run());
}

#[test]
fn guilds_offer_map_spells_as_the_weeks_go_by() {
    let mut s = game();
    let town = own_town(&s);
    let mut offered = std::collections::HashSet::new();
    for week in 0..12 {
        s.world.date.day = 1 + 7 * week;
        offered.extend((1..=4).flat_map(|level| s.guild_spells(town, level)));
    }
    for id in ["kestrel_eye", "tailwind_stride", "glimmer_dowsing", "hearth_call", "lantern_road"] {
        assert!(offered.contains(&spell(id)), "{id} never offered");
    }
}
