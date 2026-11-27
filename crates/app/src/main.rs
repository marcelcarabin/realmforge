//! Realmforge: macOS app entry point. UI lands in phase 2.

mod rules;

use realm_town::TownRules;

fn main() {
    let content = realm_content::Content::load_embedded().expect("embedded content is valid");
    let rules = rules::Rules::new(&content);
    let dwellings = content.buildings.iter().filter(|b| rules.dwelling_unit(&b.id).is_some()).count();
    println!("Realmforge: {} factions, {} dwellings", content.factions.len(), dwellings);
}
