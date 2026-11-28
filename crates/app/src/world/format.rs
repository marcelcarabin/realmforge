//! Player-facing wording and small calculations for the panels.

use realm_content::Content;
use realm_core::{BuildingId, ResourceKind, Resources};
use realm_game::GameError;
use realm_town::{BuildError, RecruitError};

pub fn resource_name(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Gold => "Gold",
        ResourceKind::Timber => "Timber",
        ResourceKind::Stone => "Stone",
        ResourceKind::Aether => "Aether",
        ResourceKind::Glimmer => "Glimmer",
        ResourceKind::Brimsalt => "Brimsalt",
    }
}

/// The non-zero parts of a cost, e.g. `1000 gold, 5 timber`.
pub fn cost_text(cost: &Resources) -> String {
    let parts: Vec<String> = ResourceKind::ALL
        .iter()
        .filter(|&&k| cost.get(k) != 0)
        .map(|&k| format!("{} {}", cost.get(k), resource_name(k).to_lowercase()))
        .collect();
    if parts.is_empty() {
        "free".into()
    } else {
        parts.join(", ")
    }
}

/// Most creatures that can be bought from a pool of `pool` with `stock`.
pub fn max_recruit(pool: u32, unit_cost: &Resources, stock: &Resources) -> u32 {
    ResourceKind::ALL
        .iter()
        .filter(|&&k| unit_cost.get(k) > 0)
        .map(|&k| (stock.get(k).max(0) / unit_cost.get(k)).min(i64::from(u32::MAX)) as u32)
        .fold(pool, u32::min)
}

pub fn building_name(content: &Content, id: &BuildingId) -> String {
    content.building(id).map_or_else(|| id.to_string(), |b| b.name.clone())
}

/// Why a command was refused, in words.
pub fn error_text(content: &Content, error: &GameError) -> String {
    match error {
        GameError::Build(e) => match e {
            BuildError::Unknown => "Unknown building.".into(),
            BuildError::AlreadyBuilt => "That already stands here.".into(),
            BuildError::AlreadyBuiltToday => "This town has already built today.".into(),
            BuildError::MissingRequirement(id) => format!("Requires {}.", building_name(content, id)),
            BuildError::CannotAfford => "Not enough resources.".into(),
        },
        GameError::Recruit(e) => match e {
            RecruitError::NotAvailable => "None are available here.".into(),
            RecruitError::NotEnoughInPool => "Not that many are waiting.".into(),
            RecruitError::CannotAfford => "Not enough resources.".into(),
            RecruitError::ArmyFull => "The army has no free slot.".into(),
        },
        GameError::Setup(why) => sentence(why),
        GameError::Transfer(why) => sentence(why),
        GameError::Machine(why) => sentence(why),
        other => sentence(&other.to_string()),
    }
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first: String = chars.next().into_iter().flat_map(char::to_uppercase).collect();
    format!("{first}{}.", chars.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_lists_only_what_is_needed() {
        let cost = Resources { gold: 1000, timber: 5, ..Default::default() };
        assert_eq!(cost_text(&cost), "1000 gold, 5 timber");
        assert_eq!(cost_text(&Resources::default()), "free");
    }

    #[test]
    fn max_recruit_is_limited_by_pool_and_every_resource() {
        let cost = Resources { gold: 100, glimmer: 1, ..Default::default() };
        let stock = Resources { gold: 1000, glimmer: 3, ..Default::default() };
        assert_eq!(max_recruit(20, &cost, &stock), 3);
        assert_eq!(max_recruit(2, &cost, &stock), 2);
        assert_eq!(max_recruit(20, &Resources::gold(100), &stock), 10);
        assert_eq!(max_recruit(20, &Resources::default(), &stock), 20);
        assert_eq!(max_recruit(20, &Resources::gold(100), &Resources::gold(-5)), 0);
    }

    #[test]
    fn errors_name_buildings_instead_of_ids() {
        let content = Content::load_embedded().unwrap();
        let missing = GameError::Build(BuildError::MissingRequirement(BuildingId::new("common.tavern")));
        assert_eq!(error_text(&content, &missing), "Requires Drover's Tavern.");
        let gate = GameError::Setup("the town gate is occupied".into());
        assert_eq!(error_text(&content, &gate), "The town gate is occupied.");
        let full = GameError::Recruit(RecruitError::ArmyFull);
        assert_eq!(error_text(&content, &full), "The army has no free slot.");
    }
}
