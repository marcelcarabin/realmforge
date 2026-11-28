//! Hero specialties: the skill a hero joins with and the perk it keeps for good.

use crate::session::GameSession;
use realm_combat::{CreatureBonus, HeroSetup};
use realm_core::{FactionId, Hero, HeroDef, HeroDefId, Perk, SpellDef, SpellEffect, TownId};

/// Gives a newly joined hero what its definition's specialty promises: the starting skill at
/// rank 1 and the perk.
pub(crate) fn grant(hero: &mut Hero, def: &HeroDef) {
    if let Some(s) = &def.specialty {
        hero.learn(s.skill);
        hero.perk = Some(s.perk.clone());
    }
}

/// `value` raised by `percent`, rounding up so even small effects gain something.
fn raised(value: i32, percent: i32) -> i32 {
    if value <= 0 || percent <= 0 {
        return value;
    }
    value + (value * percent + 99) / 100
}

/// The spell as a hero with `percent` more strength in it casts it.
pub fn strengthened(spell: &SpellDef, percent: i32) -> SpellDef {
    let mut spell = spell.clone();
    let up = |v| raised(v, percent);
    spell.effect = match spell.effect {
        SpellEffect::Damage { base, per_arcana } => SpellEffect::Damage { base: up(base), per_arcana: up(per_arcana) },
        SpellEffect::Heal { base, per_arcana } => SpellEffect::Heal { base: up(base), per_arcana: up(per_arcana) },
        SpellEffect::BuffAttack { amount, rounds } => SpellEffect::BuffAttack { amount: up(amount), rounds },
        SpellEffect::BuffDefense { amount, rounds } => SpellEffect::BuffDefense { amount: up(amount), rounds },
        SpellEffect::BuffSpeed { amount, rounds } => SpellEffect::BuffSpeed { amount: up(amount), rounds },
        SpellEffect::Stun => SpellEffect::Stun,
        SpellEffect::Map(effect) => SpellEffect::Map(effect),
    };
    spell
}

impl GameSession {
    /// The hero as it leads a battle: attributes with every bonus, its battle spells (its
    /// special spell strengthened; map spells stay behind) and its favoured creatures' extra
    /// stats.
    pub(crate) fn hero_setup(&self, hero: &Hero) -> HeroSetup {
        let mut creature_bonus = Vec::new();
        let mut spells: Vec<SpellDef> = hero
            .spells
            .iter()
            .filter_map(|s| self.content.spell(s))
            .filter(|s| !s.on_map())
            .cloned()
            .collect();
        match &hero.perk {
            Some(Perk::Creature { unit, attack, defense, speed }) => {
                let upgraded = self.content.upgrade_of(unit).map(|u| u.id.clone());
                for unit in std::iter::once(unit.clone()).chain(upgraded) {
                    creature_bonus.push(CreatureBonus { unit, attack: *attack, defense: *defense, speed: *speed });
                }
            }
            Some(Perk::Spell { spell, percent }) => {
                for s in spells.iter_mut().filter(|s| &s.id == spell) {
                    *s = strengthened(s, *percent);
                }
            }
            _ => {}
        }
        HeroSetup { attributes: hero.effective_attributes(), focus: hero.focus, spells, creature_bonus, skills: hero.skills.clone() }
    }

    /// What a perk does, in words.
    pub fn perk_text(&self, perk: &Perk) -> String {
        match perk {
            Perk::Creature { unit, attack, defense, speed } => {
                let name = |id| self.content.unit(id).map_or_else(|| id.to_string(), |u| u.name.clone());
                let mut whom = name(unit);
                if let Some(up) = self.content.upgrade_of(unit) {
                    whom = format!("{whom} and {}", up.name);
                }
                let parts: Vec<String> = [(*attack, "attack"), (*defense, "defense"), (*speed, "speed")]
                    .into_iter()
                    .filter(|(n, _)| *n != 0)
                    .map(|(n, what)| format!("{n:+} {what}"))
                    .collect();
                format!("{} for {whom}", parts.join(", "))
            }
            Perk::Gold(gold) => format!("+{gold} gold a day"),
            Perk::Movement(percent) => format!("+{percent}% movement a day"),
            Perk::Spell { spell, percent } => {
                let name = self.content.spell(spell).map_or_else(|| spell.to_string(), |s| s.name.clone());
                format!("+{percent}% strength for {name}")
            }
        }
    }

    /// A hero's specialty for the UI: its title, the starting skill, and what the perk does.
    pub fn specialty_lines(&self, def: &HeroDefId) -> Option<[String; 3]> {
        let s = self.content.hero(def)?.specialty.as_ref()?;
        Some([s.title.clone(), format!("Starts with {}", s.skill.name()), self.perk_text(&s.perk)])
    }

    /// The hero who would join next for `faction`: the first not yet on the map, else the first.
    pub(crate) fn next_hero_def(&self, faction: &FactionId) -> Option<&HeroDef> {
        let taken: Vec<_> = self.world.heroes.iter().map(|h| &h.def).collect();
        let mut of_faction = self.content.heroes.iter().filter(|h| &h.faction == faction);
        of_faction.clone().find(|h| !taken.contains(&&h.id)).or_else(|| of_faction.next())
    }

    /// Who the town's tavern would hire now.
    pub fn next_hire(&self, town: TownId) -> Option<HeroDefId> {
        let faction = &self.town(town)?.faction;
        self.next_hero_def(faction).map(|d| d.id.clone())
    }

    /// Heroes from saves made before specialties keep no perk; they get it back on loading.
    pub(crate) fn restore_perks(&mut self) {
        for hero in &mut self.world.heroes {
            if hero.perk.is_none() {
                hero.perk = self.content.hero(&hero.def).and_then(|d| d.specialty.as_ref()).map(|s| s.perk.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{MapSize, NewGame, Opponent, PlayerSetup};
    use realm_adventure::{daily_movement, MapObject};
    use realm_content::Content;
    use realm_core::{Controller, PlayerId, SkillKind, SpellId, UnitId};

    fn game(factions: [&str; 2]) -> GameSession {
        let content = Content::load_embedded().unwrap();
        let players = factions
            .iter()
            .enumerate()
            .map(|(i, f)| PlayerSetup { name: format!("P{i}"), faction: FactionId::new(*f), controller: Controller::Human })
            .collect();
        GameSession::new_game(content, &NewGame { water: Default::default(), underground: None, players, size: MapSize::Small, seed: 7, difficulty: Default::default(), goal: Default::default() }).unwrap()
    }

    fn hero_of(s: &GameSession, player: u8) -> &Hero {
        s.world.heroes.iter().find(|h| h.owner == PlayerId(player)).unwrap()
    }

    #[test]
    fn heroes_join_with_their_skill_and_perk() {
        let s = game(["emberkin", "tidewardens"]);
        let kestra = hero_of(&s, 0);
        assert_eq!(kestra.def.as_str(), "kestra_vael");
        assert_eq!(kestra.skill_rank(SkillKind::Swordcraft), 1);
        assert!(matches!(&kestra.perk, Some(Perk::Creature { unit, .. }) if unit.as_str() == "emberkin.cinderling"));
        let [title, skill, perk] = s.specialty_lines(&kestra.def).unwrap();
        assert_eq!(title, "Foundry Drillmaster");
        assert_eq!(skill, "Starts with Swordcraft");
        assert_eq!(perk, "+2 attack, +1 defense, +1 speed for Cinderling and Cinder Warden");
    }

    #[test]
    fn a_gold_perk_pays_each_morning() {
        let mut with = game(["emberkin", "tidewardens"]);
        let maren = hero_of(&with, 1);
        assert_eq!(maren.def.as_str(), "maren_tidewell");
        // Estates (250) from the starting skill and the perk's 350.
        assert_eq!(maren.bonus().gold, 600);
        let id = maren.id;
        let mut plain = game(["emberkin", "tidewardens"]);
        plain.world.hero_mut(id).unwrap().perk = None;
        plain.world.hero_mut(id).unwrap().skills.clear();
        for s in [&mut with, &mut plain] {
            s.end_turn().unwrap();
            s.end_turn().unwrap();
        }
        let gold = |s: &GameSession| s.world.player(PlayerId(1)).unwrap().resources.gold;
        assert_eq!(gold(&with) - gold(&plain), 600);
    }

    #[test]
    fn a_movement_perk_lengthens_the_day() {
        let s = game(["thornfolk", "emberkin"]);
        let brinn = hero_of(&s, 0);
        assert_eq!(brinn.def.as_str(), "brinn_wickhollow");
        let mut plain = brinn.clone();
        plain.perk = None;
        assert_eq!(daily_movement(brinn), daily_movement(&plain) * 110 / 100);
        assert_eq!(brinn.movement, daily_movement(brinn));
    }

    #[test]
    fn favoured_creatures_fight_harder_and_special_spells_hit_harder() {
        let mut s = game(["emberkin", "tidewardens"]);
        let kestra = hero_of(&s, 0).id;
        let guard = *s.world.objects.iter().find(|(_, o)| matches!(o, MapObject::Guard { .. })).unwrap().0;
        s.start_battle(kestra, Opponent::Guard(guard)).unwrap();
        let battle = &s.battle.as_ref().unwrap().battle;
        let base = s.content.unit(&UnitId::new("emberkin.cinderling")).unwrap();
        let attacker = |id: &UnitId| battle.stacks().iter().find(|st| st.side == realm_combat::Side::Attacker && &st.stats.id == id).unwrap();
        let ours = attacker(&base.id);
        assert_eq!((ours.stats.attack, ours.stats.defense, ours.stats.speed), (base.attack + 2, base.defense + 1, base.speed + 1));
        let thrower = s.content.unit(&UnitId::new("emberkin.forge_thrower")).unwrap();
        assert_eq!(attacker(&thrower.id).stats.attack, thrower.attack, "other creatures fight as usual");

        // The upgraded form is favoured too.
        let mut hero = hero_of(&s, 0).clone();
        let setup = s.hero_setup(&hero);
        assert!(setup.creature_bonus.iter().any(|b| b.unit.as_str() == "emberkin.cinder_warden"));

        hero.perk = Some(Perk::Spell { spell: SpellId::new("ember_spark"), percent: 30 });
        hero.spells = vec![SpellId::new("ember_spark"), SpellId::new("cinder_surge")];
        let setup = s.hero_setup(&hero);
        assert_eq!(setup.spells[0].effect, SpellEffect::Damage { base: 11, per_arcana: 3 });
        assert_eq!(&setup.spells[1], s.content.spell(&SpellId::new("cinder_surge")).unwrap(), "only the special spell");

        // Map spells stay behind on the adventure map.
        hero.spells.push(SpellId::new("tailwind_stride"));
        assert_eq!(s.hero_setup(&hero).spells.len(), 2);
    }

    #[test]
    fn old_saves_get_their_perks_back() {
        let s = game(["emberkin", "tidewardens"]);
        let json = s.save_json().unwrap();
        let stripped = json.replace(",\"perk\":", ",\"old_perk\":");
        assert!(!stripped.contains("\"perk\""));
        let loaded = GameSession::load_json(Content::load_embedded().unwrap(), &stripped).unwrap();
        assert_eq!(loaded.world.heroes, s.world.heroes);
    }

    #[test]
    fn the_tavern_names_who_would_join() {
        let mut s = game(["emberkin", "tidewardens"]);
        let town = s.towns.iter().find(|t| t.owner == Some(PlayerId(0))).unwrap().id;
        assert_eq!(s.next_hire(town).unwrap().as_str(), "ignis_morrow");
        let at = s.town(town).unwrap().position;
        let id = s.spawn_hero(PlayerId(0), &FactionId::new("emberkin"), at, false).unwrap();
        assert_eq!(s.world.hero(id).unwrap().def.as_str(), "ignis_morrow");
        assert_eq!(s.world.hero(id).unwrap().skill_rank(SkillKind::Sorcery), 1);
        assert_eq!(s.next_hire(town).unwrap().as_str(), "dorran_slagwell");
    }

    #[test]
    fn strength_rounds_up_and_leaves_nothing_weaker() {
        assert_eq!(raised(8, 30), 11);
        assert_eq!(raised(3, 10), 4);
        assert_eq!(raised(0, 50), 0);
        assert_eq!(raised(5, 0), 5);
    }
}
