//! What the inspection cards say about each kind of thing: creatures, heroes, map objects,
//! town buildings, treasures and skills. See [`super::inspect`] for how they are shown.

use super::format::{building_name, cost_text, resource_name};
use super::guard_size::{self, GuardSize};
use super::inspect::{Card, Line, Picture, Tone};
use super::paint;
use super::spells::numeral;
use super::town_scene;
use realm_adventure::{daily_income, daily_movement, MapObject};
use realm_combat::{BattleStack, BuffKind};
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_core::{Ability, ArtifactId, Hero, PlayerId, SkillKind, Tile, UnitStats};
use realm_game::{army_power, stack_power, GameSession, Odds};
use realm_town::Town;

/// How many creatures a card says there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// None: the creature in general, as in a recruiting list.
    Kind,
    Exact(u32),
    /// Only a size word: a neutral guard, or a rival's troops.
    Vague(u32),
}

/// An ability's name and what it does.
pub fn ability(a: Ability) -> (&'static str, &'static str) {
    match a {
        Ability::Flying => ("Flying", "flies over obstacles and other stacks"),
        Ability::Ranged => ("Ranged", "shoots from afar instead of walking up"),
        Ability::Unanswerable => ("Unanswerable", "its targets cannot strike back"),
        Ability::Cleave => ("Cleave", "also hits whoever stands behind the target"),
        Ability::Vigilant => ("Vigilant", "strikes back at every attacker, not only the first"),
        Ability::Regenerate => ("Regenerate", "the wounded creature heals at the start of its turn"),
        Ability::Spellproof => ("Spellproof", "no spell touches it, for good or ill"),
        Ability::Large => ("Large", "takes up two hexes on the battlefield"),
    }
}

fn faction_name(content: &Content, unit: &UnitStats) -> String {
    content.faction(&unit.faction).map_or_else(|| unit.faction.to_string(), |f| f.name.clone())
}

fn damage(unit: &UnitStats) -> String {
    if unit.damage_min == unit.damage_max {
        unit.damage_min.to_string()
    } else {
        format!("{}-{}", unit.damage_min, unit.damage_max)
    }
}

/// A creature's card: its figures, abilities and price.
pub fn unit(content: &Content, unit: &UnitStats, count: Count) -> Card {
    let mut card = Card {
        picture: Picture::Unit(unit.id.clone()),
        title: unit.name.clone(),
        kind: format!("{}  -  tier {} creature", faction_name(content, unit), unit.tier),
        ..Card::default()
    };
    let base = content.base_of(&unit.id).and_then(|b| content.unit(b));
    card.note = match (count, base) {
        (Count::Exact(n), _) => format!("{n} in this stack"),
        (Count::Vague(n), _) => {
            let size = GuardSize::of(n);
            format!("{} of them: {} at a guess", size.word(), size.range())
        }
        (Count::Kind, Some(base)) => format!("The upgraded form of the {}", base.name),
        (Count::Kind, None) => String::new(),
    };
    card.badge = match count {
        Count::Exact(n) => Some(n.to_string()),
        Count::Vague(n) => Some(GuardSize::of(n).word().to_string()),
        Count::Kind => None,
    };
    card.stat("Attack", unit.attack.to_string());
    card.stat("Defense", unit.defense.to_string());
    card.stat("Damage", damage(unit));
    card.stat("Health", unit.hit_points.to_string());
    card.stat("Speed", unit.speed.to_string());
    card.stat("Shots", if unit.shots > 0 { unit.shots.to_string() } else { "-".to_string() });
    let abilities = unit
        .abilities
        .iter()
        .map(|&a| {
            let (name, what) = ability(a);
            Line::plain(format!("{name}: {what}"))
        })
        .collect();
    card.section("Abilities", abilities);
    let mut keep = vec![
        Line::plain(format!("Costs {} each", cost_text(&unit.cost))),
        Line::plain(format!("{} more gather at its dwelling each week", unit.weekly_growth)),
    ];
    if let Some(up) = content.upgrade_of(&unit.id) {
        keep.push(Line::faint(format!("Can be upgraded to the {}", up.name)));
    }
    card.section("Recruiting", keep);
    card
}

/// A creature on the battlefield: its figures as they stand now, its wounds and spells.
pub fn battle_stack(content: &Content, stack: &BattleStack, spell_name: impl Fn(&realm_core::SpellId) -> String) -> Card {
    let mut card = unit(content, &stack.stats, Count::Exact(stack.count));
    let lost = stack.initial_count.saturating_sub(stack.count);
    card.note = match lost {
        0 => format!("{} in this stack, none lost", stack.count),
        n => format!("{} in this stack, {n} of {} fallen", stack.count, stack.initial_count),
    };
    let buff = |kind: BuffKind| stack.buffs.iter().filter(|b| b.kind == kind).map(|b| b.amount).sum::<i32>();
    let tone = |n: i32| match n.signum() {
        1 => Tone::Good,
        -1 => Tone::Bad,
        _ => Tone::Gold,
    };
    for (label, kind, base) in [("Attack", BuffKind::Attack, stack.stats.attack), ("Defense", BuffKind::Defense, stack.stats.defense)] {
        let n = buff(kind);
        if let Some(cell) = card.stats.iter_mut().find(|c| c.0 == label) {
            *cell = (label.to_string(), (base + n).to_string(), tone(n));
        }
    }
    let speed = stack.speed();
    if let Some(cell) = card.stats.iter_mut().find(|c| c.0 == "Speed") {
        *cell = ("Speed".to_string(), speed.to_string(), tone(speed - stack.stats.speed));
    }
    if stack.stats.shots > 0 {
        if let Some(cell) = card.stats.iter_mut().find(|c| c.0 == "Shots") {
            cell.1 = format!("{}/{}", stack.shots_left, stack.stats.shots);
        }
    }
    if let Some(cell) = card.stats.iter_mut().find(|c| c.0 == "Health") {
        let wounded = stack.alive() && stack.top_hp < stack.stats.hit_points;
        *cell = ("Health".to_string(), format!("{}/{}", stack.top_hp.max(0), stack.stats.hit_points), if wounded { Tone::Bad } else { Tone::Gold });
    }

    let mut now = vec![Line::plain(format!("{} health in all", stack.total_hp()))];
    for b in &stack.buffs {
        let what = match b.kind {
            BuffKind::Attack => "attack",
            BuffKind::Defense => "defense",
            BuffKind::Speed => "speed",
        };
        let rounds = if b.rounds_left == 1 { "this round".to_string() } else { format!("{} rounds", b.rounds_left) };
        let tone = if b.amount >= 0 { Tone::Good } else { Tone::Bad };
        now.push(Line::tinted(format!("{}: {:+} {what}, {rounds}", spell_name(&b.spell), b.amount), tone));
    }
    if stack.stunned {
        now.push(Line::tinted("Stunned: loses its next turn", Tone::Bad));
    }
    if stack.defending {
        now.push(Line::tinted("Defending this round", Tone::Good));
    }
    if stack.waited {
        now.push(Line::faint("Waiting to act later this round"));
    }
    if stack.retaliated && !stack.stats.has(Ability::Vigilant) {
        now.push(Line::faint("Has already struck back this round"));
    }
    // In battle the price matters less than how the stack stands.
    card.sections.retain(|s| s.heading != "Recruiting");
    card.sections.insert(0, super::inspect::Section { heading: "In battle".into(), lines: now });
    card
}

/// The hero's class as its faction names it, e.g. "Forgemarshal (Warden)".
fn class_name(content: &Content, hero: &Hero) -> String {
    match content.hero(&hero.def) {
        Some(d) => format!("{} ({:?})", content.class_def(&d.faction, d.class).title, d.class),
        None => "Hero".to_string(),
    }
}

fn stack_line(content: &Content, unit: &realm_core::UnitId, count: u32, exact: bool) -> String {
    let name = content.unit(unit).map_or_else(|| unit.to_string(), |u| u.name.clone());
    guard_size::named(count, &name, exact)
}

/// A hero's card. A rival's hero shows only what can be seen from afar.
pub fn hero(session: &GameSession, hero: &Hero, viewer: PlayerId) -> Card {
    let content = &session.content;
    let own = hero.owner == viewer;
    let faction = paint::hero_faction(content, &hero.def)
        .and_then(|f| content.faction(&f).map(|f| f.name.clone()))
        .unwrap_or_default();
    let owner = session.world.player(hero.owner).map_or_else(String::new, |p| p.name.clone());
    let mut card = Card {
        picture: Picture::Hero(hero.def.clone()),
        title: session.hero_name(hero.id),
        kind: format!("Level {} {} of the {faction}", hero.level, class_name(content, hero)),
        ..Card::default()
    };
    let specialty = session.specialty_lines(&hero.def);
    card.note = match (&specialty, own) {
        (Some(_), true) => format!("{} experience, {} for the next level", hero.experience, realm_game::experience_for_level(hero.level)),
        (Some([title, ..]), false) => format!("{title}. Serves {owner}"),
        (None, true) => format!("{} experience, {} for the next level", hero.experience, realm_game::experience_for_level(hero.level)),
        (None, false) => format!("Serves {owner}"),
    };

    let a = hero.effective_attributes();
    let base = hero.attributes;
    for (label, value, mine) in [("Might", a.might, base.might), ("Ward", a.ward, base.ward), ("Arcana", a.arcana, base.arcana), ("Lore", a.lore, base.lore)] {
        let tone = if own && value > mine { Tone::Good } else { Tone::Gold };
        card.stats.push((label.to_string(), value.to_string(), tone));
    }
    if let Some([title, skill, perk]) = &specialty {
        card.section("Specialty", vec![Line::tinted(title.clone(), Tone::Gold), Line::plain(format!("{perk}. {skill}."))]);
    }
    let army: Vec<Line> = hero.army.stacks().map(|s| Line::plain(stack_line(content, &s.unit, s.count, own))).collect();
    card.section("Army", if army.is_empty() { vec![Line::faint("No troops")] } else { army });
    if !own {
        card.section("From afar", vec![Line::faint("A rival's skills, treasures and plans stay hidden.")]);
        return card;
    }
    let skills = hero
        .skills
        .iter()
        .map(|s| Line::plain(format!("{} {}: {} per rank", s.kind.name(), numeral(s.rank), s.kind.effect())))
        .collect::<Vec<_>>();
    card.section("Skills", if skills.is_empty() { vec![Line::faint("None yet: each new level teaches one")] } else { skills });
    let named = |t: &realm_core::Artifact| content.artifact(&t.id).map_or_else(|| t.id.to_string(), |d| d.name.clone());
    let mut treasures: Vec<Line> = hero
        .gear
        .worn_items()
        .map(|(_, t)| Line::plain(format!("{}: {}", named(t), super::adventure_panel::bonus_text(t.bonus))))
        .collect();
    for set in hero.gear.complete_sets() {
        let text = format!("{}: {}", set.name, super::adventure_panel::bonus_text(set.bonus));
        treasures.push(Line::tinted(text, Tone::Good));
    }
    if !hero.gear.pack().is_empty() {
        let packed: Vec<String> = hero.gear.pack().iter().map(named).collect();
        treasures.push(Line::faint(format!("In the backpack (no bonus): {}", packed.join(", "))));
    }
    card.section("Treasures", treasures);
    let full = daily_movement(hero);
    let mut road = vec![
        Line::plain(format!("Movement {} of {full} left today", hero.movement)),
        Line::plain(format!("Focus {} of {}, {} spells known", hero.focus, hero.max_focus(), hero.spells.len())),
    ];
    if session.is_asleep(hero.id) {
        road.push(Line::faint("Asleep: skipped when choosing the next hero"));
    }
    card.section("Today", road);
    card
}

/// A treasure's card.
pub fn artifact(content: &Content, id: &ArtifactId, bonus: realm_core::Bonus) -> Card {
    let def = content.artifact(id);
    let rarity = def.map_or(1, |d| d.rarity);
    let word = match rarity {
        3 => "Rare treasure",
        2 => "Uncommon treasure",
        _ => "Common treasure",
    };
    let mut card = Card {
        picture: Picture::Artifact { id: id.clone(), bonus, rarity },
        title: def.map_or_else(|| id.to_string(), |d| d.name.clone()),
        kind: word.to_string(),
        note: def.map_or_else(String::new, |d| d.description.clone()),
        ..Card::default()
    };
    let worn = def.map_or_else(|| "While worn".to_string(), |d| format!("Worn: {}", d.slot.name()));
    card.section(worn, vec![Line::tinted(super::adventure_panel::bonus_text(bonus), Tone::Good)]);
    if let Some(set) = def.and_then(|d| d.set.as_ref()).and_then(|id| content.set(id)) {
        let pieces: Vec<&str> = content.pieces_of(&set.id).map(|p| p.name.as_str()).collect();
        let lines = vec![
            Line::plain(pieces.join(", ")),
            Line::tinted(format!("All worn: {}", super::adventure_panel::bonus_text(set.bonus)), Tone::Gold),
        ];
        card.section(set.name.clone(), lines);
    }
    card
}

/// A skill's card at `rank` (0 for one not yet learned).
pub fn skill(kind: SkillKind, rank: u8) -> Card {
    let mut card = Card {
        picture: Picture::Skill(kind.name().to_string()),
        title: if rank > 0 { format!("{} {}", kind.name(), numeral(rank)) } else { kind.name().to_string() },
        kind: if rank > 0 { format!("Hero skill: {} (rank {rank} of {})", realm_core::rank_name(rank), realm_core::MAX_SKILL_RANK) } else { "Hero skill".to_string() },
        note: kind.effect().to_string(),
        ..Card::default()
    };
    let mut lines: Vec<Line> = (1..=realm_core::MAX_SKILL_RANK)
        .map(|r| {
            let text = format!("{}: {}", realm_core::rank_name(r), kind.rank_effect(r));
            if r == rank { Line::tinted(text, Tone::Good) } else { Line::plain(text) }
        })
        .collect();
    if kind == SkillKind::Scouting {
        lines.push(Line::plain(format!(
            "From rank {}: neutral guards are counted exactly instead of guessed at",
            guard_size::EXACT_SCOUTING
        )));
    }
    if rank > 0 {
        let b = kind.bonus(rank);
        let total = super::adventure_panel::bonus_text(b);
        if !total.is_empty() {
            lines.push(Line::tinted(format!("Now: {total}"), Tone::Good));
        }
    }
    lines.push(Line::faint("Raised by choosing it again at a new level"));
    card.section("Effect", lines);
    card
}

/// A town building's card: what it does, its price, what it needs and what it opens.
pub fn building(session: &GameSession, town: &Town, building: &BuildingDef, effects: Vec<String>) -> Card {
    let content = &session.content;
    let dweller = match building.effect {
        BuildingEffect::Dwelling { tier } => content.units_of(&town.faction).find(|u| u.tier == tier).map(|u| u.id.clone()),
        BuildingEffect::DwellingUpgrade { tier, .. } => content
            .units_of(&town.faction)
            .find(|u| u.tier == tier)
            .and_then(|u| content.upgrade_of(&u.id))
            .map(|u| u.id.clone()),
        _ => None,
    };
    let built = town.has_building(&building.id);
    let mut card = Card {
        picture: Picture::Building {
            faction: town.faction.clone(),
            key: town_scene::plot_key(&building.effect),
            dweller: dweller.clone(),
            name: building.name.clone(),
        },
        title: building.name.clone(),
        kind: if built { format!("Built in {}", town.name) } else { "Not yet built".to_string() },
        ..Card::default()
    };
    let mut does: Vec<Line> = Vec::new();
    match building.effect {
        BuildingEffect::Dwelling { .. } => {
            if let Some(unit) = dweller.as_ref().and_then(|u| content.unit(u)) {
                does.push(Line::plain(format!("Houses the {}: {} gather here each week", unit.name, unit.weekly_growth)));
                does.push(Line::faint(format!(
                    "Atk {}  Def {}  Dmg {}  HP {}  Spd {}",
                    unit.attack,
                    unit.defense,
                    damage(unit),
                    unit.hit_points,
                    unit.speed
                )));
            }
        }
        BuildingEffect::Income(income) => does.push(Line::plain(format!("Adds {} to the town's daily income", cost_text(&income)))),
        BuildingEffect::Tavern => does.push(Line::plain("Lets heroes be hired here")),
        BuildingEffect::Ledger => does.push(Line::plain("Lets the owner read the Whisper Ledger of every ruler")),
        _ => {}
    }
    does.extend(effects.into_iter().map(Line::plain));
    if does.is_empty() {
        does.push(Line::faint("Adds to the town's standing"));
    }
    card.section("What it does", does);
    card.section("Cost", vec![Line::plain(cost_text(&building.cost))]);
    let needs: Vec<Line> = building
        .requires
        .iter()
        .map(|b| {
            let name = building_name(content, b);
            if town.has_building(b) {
                Line::tinted(format!("{name} (built)"), Tone::Good)
            } else {
                Line::tinted(format!("{name} (missing)"), Tone::Bad)
            }
        })
        .collect();
    card.section("Needs", needs);
    let opens: Vec<String> = content
        .buildings
        .iter()
        .filter(|b| b.requires.contains(&building.id))
        .filter(|b| b.faction.as_ref().is_none_or(|f| f == &town.faction))
        .map(|b| b.name.clone())
        .collect();
    if !opens.is_empty() {
        card.section("Opens the way to", vec![Line::plain(opens.join(", "))]);
    }
    card
}

fn owner_word(session: &GameSession, owner: Option<PlayerId>, viewer: PlayerId) -> String {
    match owner {
        Some(o) if o == viewer => "Yours".to_string(),
        Some(o) => session.world.player(o).map_or_else(|| "Claimed".to_string(), |p| format!("Held by {}", p.name)),
        None => "Unclaimed".to_string(),
    }
}

/// A town's card. Someone else's town shows only what can be seen from outside the walls.
pub fn town(session: &GameSession, town: &Town, viewer: PlayerId) -> Card {
    let content = &session.content;
    let faction = content.faction(&town.faction).map_or_else(|| town.faction.to_string(), |f| f.name.clone());
    let own = town.owner == Some(viewer);
    let mut card = Card {
        picture: Picture::Town(town.faction.clone()),
        title: town.name.split(" (").next().unwrap_or(&town.name).to_string(),
        kind: format!("{faction} town  -  {}", owner_word(session, town.owner, viewer)),
        ..Card::default()
    };
    let fort = town.built.iter().filter_map(|b| content.building(b)).find_map(|b| match b.effect {
        BuildingEffect::Fort { defense_bonus } => Some(defense_bonus),
        _ => None,
    });
    let walls = match fort {
        Some(bonus) => Line::plain(format!("Walled: defenders gain +{bonus} defense")),
        None => Line::faint("No walls"),
    };
    let garrison: Vec<Line> = town.garrison.stacks().map(|s| Line::plain(stack_line(content, &s.unit, s.count, own))).collect();
    let garrison = if garrison.is_empty() { vec![Line::faint("Nobody holds the walls")] } else { garrison };
    if !own {
        card.note = "Seen from outside the walls: what lies within stays hidden.".to_string();
        card.section("Defences", vec![walls]);
        card.section("Garrison", garrison);
        if town.owner.is_none() {
            card.section("For the taking", vec![Line::plain("Defeat the garrison and the town is yours")]);
        }
        return card;
    }
    card.note = format!("{} buildings stand. {}", town.built.len(), if town.built_today { "Built today already." } else { "One more can be built today." });
    card.section("Defences", vec![walls]);
    card.section("Garrison", garrison);
    let income = realm_town::daily_income(town, &session.rules());
    card.section("Income", vec![Line::plain(format!("{} a day", cost_text(&income)))]);
    let waiting: Vec<Line> = town
        .available
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(u, n)| Line::plain(stack_line(content, &session.recruit_choice(town.id, u), *n, true)))
        .collect();
    card.section("Ready to recruit", waiting);
    card
}

/// A guard's card: the creature, how many by the look of it, and the odds.
pub fn guard(session: &GameSession, unit: &realm_core::UnitId, count: u32, selected: Option<&Hero>) -> Option<Card> {
    let stats = session.content.unit(unit)?;
    let me = session.world.current_player;
    let exact = guard_size::viewer_counts(&session.world.heroes, me);
    let mut card = self::unit(&session.content, stats, if exact { Count::Exact(count) } else { Count::Vague(count) });
    card.kind = format!("Neutral {}, tier {}", faction_name(&session.content, stats), stats.tier);
    if exact {
        card.note = format!("{count} of them, counted by your scouts");
    }
    let mut lines = Vec::new();
    if let Some(hero) = selected {
        let odds = Odds::of(army_power(&session.content, &hero.army), stack_power(&session.content, unit, count));
        let name = session.hero_name(hero.id);
        let first = name.split_whitespace().next().unwrap_or_default();
        let tone = match odds {
            Odds::Weak => Tone::Good,
            Odds::Even => Tone::Gold,
            Odds::Deadly => Tone::Bad,
        };
        lines.push(Line::tinted(format!("To {first} it {}", odds.words()), tone));
    }
    lines.push(Line::plain("Holds its ground and the tiles around it: passing near means a fight"));
    if !exact {
        lines.push(Line::faint(format!("A hero with {} {} counts them exactly", SkillKind::Scouting.name(), numeral(guard_size::EXACT_SCOUTING))));
    }
    card.sections.insert(0, super::inspect::Section { heading: "On guard".into(), lines });
    card.sections.retain(|s| s.heading != "Recruiting");
    Some(card)
}

pub(super) fn site(picture: &str, title: &str, kind: String, lines: Vec<Line>) -> Card {
    let mut card = Card { picture: Picture::Object(picture.to_string()), title: title.to_string(), kind, ..Card::default() };
    card.section("What it gives", lines);
    card
}

/// The card for whatever stands on an explored tile.
pub fn map_tile(session: &GameSession, tile: Tile, selected: Option<&Hero>) -> Option<Card> {
    let world = &session.world;
    let me = world.current_player;
    if let Some(hero) = world.hero_at(tile) {
        return Some(self::hero(session, hero, me));
    }
    let object = world.objects.get(&tile)?;
    let seen_by = |owner| owner_word(session, owner, me);
    Some(match object {
        MapObject::Town(id) => self::town(session, session.town(*id)?, me),
        MapObject::Mine { kind, owner } => {
            let name = resource_name(*kind);
            let mut card = site(
                &format!("mine.{}", paint::resource_key(*kind)),
                &format!("{name} mine"),
                seen_by(*owner),
                vec![
                    Line::plain(format!("+{} {} a day to whoever flags it", daily_income(*kind), name.to_lowercase())),
                    Line::faint("A hero walking onto it raises their banner"),
                ],
            );
            card.picture = Picture::Object(format!("mine.{}", paint::resource_key(*kind)));
            card
        }
        MapObject::Pile { kind, amount } => {
            let mut card = site(
                "",
                &format!("{} {}", amount, resource_name(*kind)),
                "Resources lying in the open".into(),
                vec![Line::plain("Picked up by the first hero to walk over them")],
            );
            card.picture = Picture::Resource(*kind);
            card
        }
        MapObject::Chest { gold } => site(
            "chest",
            "Treasure chest",
            "Left behind by someone".into(),
            vec![
                Line::plain(format!("{gold} gold for the treasury")),
                Line::plain(format!("or {} experience for the hero who opens it", GameSession::chest_experience(*gold))),
            ],
        ),
        MapObject::Shrine { attribute, amount } => site(
            "shrine",
            &format!("Shrine of {attribute:?}"),
            "Shrine".into(),
            vec![Line::plain(format!("+{amount} {attribute:?} for good")), Line::faint("Each hero may pray here once")],
        ),
        MapObject::Boat => site(
            "boat",
            "Boat",
            "Moored and empty".into(),
            vec![
                Line::plain("A hero beside it boards it by walking onto it, then sails the open water"),
                Line::faint("Boarding and landing each take the rest of the day; the boat stays where it is left"),
            ],
        ),
        MapObject::Deepway { to } => {
            let down = session.world.map.layer_of(*to) == realm_adventure::UNDERGROUND;
            site(
                "deepway",
                "Deepway",
                if down { "A stair into the dark" } else { "A stair up to the daylight" }.into(),
                vec![
                    Line::plain(if down { "Walk onto it to go below" } else { "Walk onto it to climb to the surface" }),
                    Line::faint("Coming through costs nothing beyond the step; a hero waiting at the far end bars a friend and meets a foe"),
                ],
            )
        }
        MapObject::Portal { .. } => site(
            "portal",
            "Portal",
            "A shimmering gate".into(),
            vec![Line::plain("Steps a hero across to a far part of the realm")],
        ),
        MapObject::Lair { unit, available, owner } => {
            let stats = session.content.unit(unit)?;
            let mut card = self::unit(&session.content, stats, Count::Kind);
            card.picture = Picture::Unit(unit.clone());
            card.title = format!("Lair of the {}", stats.name);
            card.kind = format!("Creature lair  -  {}", seen_by(*owner));
            card.note = format!("{available} waiting to be recruited");
            card.badge = Some(available.to_string());
            card.sections.retain(|s| s.heading != "Recruiting");
            card.sections.insert(
                0,
                super::inspect::Section {
                    heading: "What it gives".into(),
                    lines: vec![
                        Line::plain(format!("{} each, recruited by a hero who visits", cost_text(&stats.cost))),
                        Line::plain(format!("{} more gather each week", stats.weekly_growth)),
                    ],
                },
            );
            card
        }
        MapObject::TradingPost => site(
            "trading_post",
            "Trading post",
            "Open to every passing hero".into(),
            vec![Line::plain("Trades one resource for another"), Line::faint("At poorer rates than a town's market")],
        ),
        MapObject::Observatory { seen_by } => site(
            "observatory",
            "Observatory",
            if seen_by.contains(&me) { "You have looked out from here".into() } else { "Not yet visited".into() },
            vec![Line::plain(format!("Reveals the land up to {} tiles around", realm_adventure::OBSERVATORY_SIGHT))],
        ),
        MapObject::Wellspring { drawn } => {
            let dry = selected.is_some_and(|h| drawn.contains(&h.id));
            site(
                "wellspring",
                "Wellspring",
                if dry { "Drunk from this week".into() } else { "Clear and full".into() },
                vec![Line::plain("Refills a hero's focus"), Line::faint("Once a week for each hero")],
            )
        }
        MapObject::Relic { artifact } => {
            let def = session.content.artifact(artifact)?;
            let mut card = self::artifact(&session.content, artifact, def.bonus);
            card.kind = format!("{}, lying in the open", card.kind);
            card.section("For the taking", vec![Line::plain("The first hero to reach it carries it off")]);
            card
        }
        MapObject::Guard { unit, count } => return guard(session, unit, *count, selected),
        MapObject::Watermill { .. }
        | MapObject::Windmill { .. }
        | MapObject::Cave { .. }
        | MapObject::Hermit { .. }
        | MapObject::CharmFont { .. }
        | MapObject::Signpost { .. } => return super::landmarks::card(session, object, selected),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_core::Controller;
    use realm_game::{MapSize, NewGame, PlayerSetup};

    fn session() -> GameSession {
        let content = Content::load_embedded().unwrap();
        let f: Vec<_> = content.factions.iter().map(|f| f.id.clone()).collect();
        let players = [("A", 0, Controller::Human), ("B", 1, Controller::Human)]
            .map(|(name, i, controller)| PlayerSetup { name: name.into(), faction: f[i].clone(), controller })
            .to_vec();
        GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap()
    }

    fn all_text(card: &Card) -> String {
        let mut text = format!("{} {} {} {:?}", card.title, card.kind, card.note, card.badge);
        for s in &card.sections {
            text.push_str(&s.heading);
            for l in &s.lines {
                text.push(' ');
                text.push_str(&l.text);
            }
        }
        text
    }

    #[test]
    fn a_guard_shows_a_size_word_until_a_scout_counts_it() {
        let mut s = session();
        let unit = s.content.units[0].id.clone();
        let vague = guard(&s, &unit, 37, None).unwrap();
        assert_eq!(vague.badge.as_deref(), Some("Company"));
        assert!(!all_text(&vague).contains("37"), "{}", all_text(&vague));
        let me = s.world.current_player;
        let hero = s.world.heroes.iter_mut().find(|h| h.owner == me).unwrap();
        hero.learn(SkillKind::Scouting);
        hero.learn(SkillKind::Scouting);
        let exact = guard(&s, &unit, 37, None).unwrap();
        assert_eq!(exact.badge.as_deref(), Some("37"));
    }

    #[test]
    fn a_rivals_hero_keeps_its_secrets() {
        let mut s = session();
        let rival = s.world.heroes.iter().find(|h| h.owner != s.world.current_player).unwrap().id;
        let art = s.content.artifacts[0].clone();
        let item = s.content.make_artifact(&art);
        s.world.hero_mut(rival).unwrap().gear.receive(item).unwrap();
        let hero = s.world.hero(rival).unwrap();
        let theirs = self::hero(&s, hero, s.world.current_player);
        assert!(!all_text(&theirs).contains(&art.name));
        assert!(theirs.sections.iter().all(|sec| sec.heading != "Treasures"));
        let mine = self::hero(&s, hero, hero.owner);
        assert!(all_text(&mine).contains(&art.name));
    }

    #[test]
    fn a_creature_card_lists_every_figure() {
        let s = session();
        let ranged = s.content.units.iter().find(|u| u.shots > 0).unwrap();
        let card = unit(&s.content, ranged, Count::Exact(5));
        let labels: Vec<_> = card.stats.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(labels, ["Attack", "Defense", "Damage", "Health", "Speed", "Shots"]);
        assert_eq!(card.stats[5].1, ranged.shots.to_string());
        assert!(all_text(&card).contains("Ranged"));
    }
}
