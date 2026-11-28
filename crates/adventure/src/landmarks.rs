//! Mills, creature caves, hermits, charm fonts and signposts: what a visit to each does.

use crate::movement::AdventureEvent;
use crate::object::MapObject;
use crate::world::World;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use realm_core::{Attribute, HeroId, PlayerId, ResourceKind, Resources, SkillKind, Tile};
use serde::{Deserialize, Serialize};

/// What a watermill hands each player once a week.
pub const WATERMILL_GOLD: i64 = 600;
pub const WATERMILL_TIMBER: i64 = 3;
/// The fewest and most of its rare resource a windmill hands out.
pub const WINDMILL_AMOUNTS: std::ops::RangeInclusive<i64> = 2..=4;
/// What a hermit raises an attribute by when a hero has no room for another skill.
pub const HERMIT_ATTRIBUTE_GAIN: i32 = 2;
/// The luck a charm font gives for the next battle.
pub const FONT_LUCK: i32 = 1;

const SIGNPOSTS: [&str; 12] = [
    "Short way to the next village. Long way back.",
    "Beware of the goose. The goose has been told about you.",
    "Lost: one left boot. Reward: the right one.",
    "This road was paved with good intentions, then ran out of them.",
    "North: weather. South: more weather.",
    "Whoever keeps moving this post, please stop.",
    "Free advice at the next tree. The tree is not accepting questions.",
    "Here the mapmaker sat down for lunch and never finished this part.",
    "Toll bridge ahead. No bridge yet. Please pay in advance.",
    "Turn back! (Only joking. Carry on.)",
    "Fresh pies two leagues on, or so said the last traveller.",
    "If you can read this, your horse is standing on the flowers.",
];

/// How many different lines signposts carry.
pub const SIGNPOST_LINES: u8 = SIGNPOSTS.len() as u8;

/// The words on a signpost carrying `line`.
pub fn signpost_text(line: u8) -> &'static str {
    SIGNPOSTS[usize::from(line % SIGNPOST_LINES)]
}

/// The rare resource, and how much of it, a windmill grown from `seed` hands out in `week`.
pub fn windmill_yield(seed: u32, week: u32) -> (ResourceKind, i64) {
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed) | u64::from(week) << 32);
    let rare = [
        ResourceKind::Aether,
        ResourceKind::Glimmer,
        ResourceKind::Brimsalt,
    ];
    (
        rare[rng.gen_range(0..rare.len())],
        rng.gen_range(WINDMILL_AMOUNTS),
    )
}

/// What a hermit taught.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lesson {
    /// A skill new to the hero, at its first rank.
    Skill(SkillKind),
    /// [`HERMIT_ATTRIBUTE_GAIN`] points of one attribute.
    Attribute(Attribute),
}

/// The generator a hermit at `at` picks `hero`'s lesson with: the same pair, the same lesson.
fn lesson_rng(at: Tile, hero: HeroId) -> ChaCha8Rng {
    let place = (at.x as u32 as u64) << 32 | at.y as u32 as u64;
    ChaCha8Rng::seed_from_u64(place.rotate_left(17) ^ u64::from(hero.0))
}

impl World {
    /// The luck `hero` carries into its next battle from a charm font.
    pub fn fortune(&self, hero: HeroId) -> i32 {
        if self.fortunate.contains(&hero) {
            FONT_LUCK
        } else {
            0
        }
    }

    /// A battle has been fought: `hero`'s luck from a charm font is gone.
    pub fn spend_fortune(&mut self, hero: HeroId) {
        self.fortunate.remove(&hero);
    }

    /// Clears the beaten keepers of the cave on `at`: it takes `owner`'s flag and offers
    /// `stock` creatures. False if no guarded cave is there.
    pub fn clear_cave(&mut self, at: Tile, owner: PlayerId, stock: u32) -> bool {
        match self.objects.get_mut(&at) {
            Some(MapObject::Cave {
                guards,
                available,
                owner: held,
                ..
            }) if *guards > 0 => {
                (*guards, *available, *held) = (0, stock, Some(owner));
                true
            }
            _ => false,
        }
    }

    /// Calls at the watermill or windmill on `tile`.
    pub(crate) fn call_at_mill(
        &mut self,
        id: HeroId,
        player: PlayerId,
        tile: Tile,
    ) -> AdventureEvent {
        let week = self.date.week();
        let yielded = match self.objects.get_mut(&tile) {
            Some(MapObject::Watermill { visited }) if !visited.contains(&player) => {
                visited.push(player);
                Some(Resources {
                    gold: WATERMILL_GOLD,
                    timber: WATERMILL_TIMBER,
                    ..Resources::default()
                })
            }
            Some(MapObject::Windmill { seed, visited }) if !visited.contains(&player) => {
                visited.push(player);
                let (kind, amount) = windmill_yield(*seed, week);
                let mut sacks = Resources::default();
                *sacks.get_mut(kind) = amount;
                Some(sacks)
            }
            _ => None,
        };
        let Some(yielded) = yielded else {
            return AdventureEvent::MillIdle { hero: id, tile };
        };
        if let Some(p) = self.player_mut(player) {
            p.resources += yielded;
        }
        AdventureEvent::MillCollected {
            hero: id,
            tile,
            yielded,
        }
    }

    pub(crate) fn study_with_hermit(&mut self, id: HeroId, tile: Tile) -> AdventureEvent {
        let already = AdventureEvent::HermitAlreadyTaught { hero: id, tile };
        if let Some(MapObject::Hermit { taught }) = self.objects.get_mut(&tile) {
            if taught.contains(&id) {
                return already;
            }
            taught.push(id);
        }
        let mut rng = lesson_rng(tile, id);
        let Some(hero) = self.hero_mut(id) else {
            return already;
        };
        let fresh: Vec<SkillKind> = hero
            .learnable()
            .into_iter()
            .filter(|&k| hero.skill_rank(k) == 0)
            .collect();
        let lesson = match fresh.choose(&mut rng) {
            Some(&kind) => {
                hero.learn(kind);
                Lesson::Skill(kind)
            }
            None => {
                let attribute = Attribute::ALL[rng.gen_range(0..Attribute::ALL.len())];
                for _ in 0..HERMIT_ATTRIBUTE_GAIN {
                    attribute.raise(&mut hero.attributes);
                }
                Lesson::Attribute(attribute)
            }
        };
        // A new skill may widen the hero's sight.
        let (owner, at, sight) = (hero.owner, hero.position, crate::fog::hero_sight(hero));
        self.reveal(owner, at, sight);
        AdventureEvent::HermitLesson {
            hero: id,
            tile,
            lesson,
        }
    }

    pub(crate) fn drink_from_font(&mut self, id: HeroId, tile: Tile) -> AdventureEvent {
        if let Some(MapObject::CharmFont { drunk }) = self.objects.get_mut(&tile) {
            if drunk.contains(&id) {
                return AdventureEvent::FontStill { hero: id, tile };
            }
            drunk.push(id);
        }
        self.fortunate.insert(id);
        AdventureEvent::FontDrunk { hero: id, tile }
    }
}
