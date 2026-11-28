//! What spell guilds, forts and markets do.

use crate::session::{GameError, GameSession};
use realm_content::BuildingEffect;
use realm_core::{HeroId, PlayerId, ResourceKind, SpellId, TownId};
use realm_town::{market, Town, Trade, TradeError};

/// Spells a guild teaches at each level, 1 to 4. Fewer if the content has fewer.
const SPELLS_PER_LEVEL: [usize; 4] = [2, 2, 2, 1];

impl GameSession {
    /// The town's spell guild level, 0 without a guild.
    pub fn guild_level(&self, town: TownId) -> u8 {
        self.best_effect(town, |effect| match effect {
            BuildingEffect::SpellGuild { level } => Some(level),
            _ => None,
        })
        .unwrap_or(0)
    }

    /// The spells this town's guild offers at `level` (1 to 4) this week, whether or not it
    /// has been built that high. Each town ranks a level's spells its own way, so the offer
    /// differs from map to map; each week the guild moves on to the next spells in its
    /// ranking, and every other week it offers one more, until it offers them all.
    pub fn guild_spells(&self, town: TownId, level: u8) -> Vec<SpellId> {
        let Some(town) = self.town(town) else {
            return Vec::new();
        };
        let wanted = usize::from(level)
            .checked_sub(1)
            .and_then(|i| SPELLS_PER_LEVEL.get(i))
            .copied()
            .unwrap_or(0);
        let mut offered: Vec<&SpellId> = self
            .content
            .spells
            .iter()
            .filter(|s| s.level == level)
            .map(|s| &s.id)
            .collect();
        // Each town ranks the spells of a level its own way.
        offered.sort_by_cached_key(|id| (rank(town, id), (*id).clone()));
        let n = offered.len();
        if n == 0 {
            return Vec::new();
        }
        let week = self.world.date.week().max(1) as usize - 1;
        let wanted = (wanted + week / 2).min(n);
        let start = week * wanted.max(1) % n;
        (0..wanted).map(|i| offered[(start + i) % n].clone()).collect()
    }

    /// Every spell the town teaches today, lowest level first.
    pub fn town_spells(&self, town: TownId) -> Vec<SpellId> {
        (1..=self.guild_level(town))
            .flat_map(|level| self.guild_spells(town, level))
            .collect()
    }

    /// A hero standing in one of its own towns learns whatever the guild there teaches.
    pub(crate) fn teach_at(&mut self, town: TownId) {
        let Some((position, owner)) = self.town(town).map(|t| (t.position, t.owner)) else {
            return;
        };
        let Some(hero) = self
            .world
            .hero_at(position)
            .filter(|h| Some(h.owner) == owner)
            .map(|h| h.id)
        else {
            return;
        };
        for spell in self.town_spells(town) {
            self.teach(hero, spell);
        }
    }

    fn teach(&mut self, hero: HeroId, spell: SpellId) {
        let Some(h) = self.world.hero_mut(hero) else {
            return;
        };
        if h.spells.contains(&spell) {
            return;
        }
        h.spells.push(spell.clone());
        let spell = self
            .content
            .spell(&spell)
            .map_or_else(|| spell.to_string(), |s| s.name.clone());
        let name = self.hero_name(hero);
        self.log(format!("{name} learns {spell}."));
    }

    /// The defense the town's fort gives whoever holds it, 0 without a fort.
    pub fn fort_bonus(&self, town: TownId) -> i32 {
        self.best_effect(town, |effect| match effect {
            BuildingEffect::Fort { defense_bonus } => Some(defense_bonus),
            _ => None,
        })
        .unwrap_or(0)
    }

    /// True if the town has a Forge Yard, where heroes buy war machines.
    pub fn has_forge_yard(&self, town: TownId) -> bool {
        self.best_effect(town, |e| (e == BuildingEffect::ForgeYard).then_some(()))
            .is_some()
    }

    /// The level of the town's stone fortifications (0 without any). Attacking a town with
    /// fortifications is a siege.
    pub fn fortification_level(&self, town: TownId) -> u8 {
        self.best_effect(town, |effect| match effect {
            BuildingEffect::Fortification { level } => Some(level),
            _ => None,
        })
        .unwrap_or(0)
    }

    /// The highest value `pick` finds among the town's buildings.
    fn best_effect<T: Ord>(
        &self,
        town: TownId,
        pick: impl Fn(BuildingEffect) -> Option<T>,
    ) -> Option<T> {
        self.town(town)?
            .built
            .iter()
            .filter_map(|b| pick(self.content.building(b)?.effect))
            .max()
    }

    /// How many of the player's towns have a market.
    pub fn markets_owned(&self, player: PlayerId) -> u32 {
        let count = self
            .towns
            .iter()
            .filter(|t| t.owner == Some(player))
            .filter(|t| {
                self.best_effect(t.id, |e| (e == BuildingEffect::Market).then_some(()))
                    .is_some()
            })
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// What offering `amount` of `give` would bring at the player's current rates. Changes
    /// nothing and does not check what the player holds.
    pub fn trade_quote(
        &self,
        player: PlayerId,
        give: ResourceKind,
        get: ResourceKind,
        amount: i64,
    ) -> Result<Trade, GameError> {
        market::quote(self.markets_owned(player), give, get, amount).map_err(GameError::Trade)
    }

    /// The least of `give` that buys `wanted` units of `get` at the player's current rates.
    pub fn trade_price(
        &self,
        player: PlayerId,
        give: ResourceKind,
        get: ResourceKind,
        wanted: i64,
    ) -> Result<i64, GameError> {
        market::price_of(self.markets_owned(player), give, get, wanted).map_err(GameError::Trade)
    }

    /// Offers `amount` of `give` for `get` on the current player's behalf. Only what buys
    /// whole units is taken; the returned [`Trade`] says how much changed hands.
    pub fn trade(
        &mut self,
        player: PlayerId,
        give: ResourceKind,
        get: ResourceKind,
        amount: i64,
    ) -> Result<Trade, GameError> {
        if self.battle.is_some() {
            return Err(GameError::BattleInProgress);
        }
        if player != self.world.current_player {
            return Err(GameError::NotYourTurn);
        }
        let trade = self.trade_quote(player, give, get, amount)?;
        let trader = self
            .world
            .player_mut(player)
            .ok_or(GameError::NotYourTurn)?;
        // The whole offer must be in hand, even if a little of it would be left over.
        if trader.resources.get(give) < amount {
            return Err(GameError::Trade(TradeError::CannotAfford));
        }
        *trader.resources.get_mut(give) -= trade.paid;
        *trader.resources.get_mut(get) += trade.received;
        self.log(format!(
            "Traded {} {give:?} for {} {get:?}.",
            trade.paid, trade.received
        ));
        Ok(trade)
    }
}

/// A scrambled number fixed by the town and the spell (FNV-1a), the same on every platform.
fn rank(town: &Town, spell: &SpellId) -> u64 {
    let place = [town.id.0 as i32, town.position.x, town.position.y];
    place
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .chain(spell.as_str().bytes())
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}
