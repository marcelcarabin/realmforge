//! The shipyard on the town screen: which towns list it, what its card says and the button
//! that builds a boat.

use super::format::cost_text;
use super::paint;
use super::widgets::{snap, Ui};
use macroquad::prelude::*;
use realm_content::{BuildingDef, BuildingEffect};
use realm_game::{GameSession, BOAT_COST};
use realm_town::Town;

/// Whether the town's build list shows `building`: a shipyard only to a town by the water.
pub fn offered(session: &GameSession, town: &Town, building: &BuildingDef) -> bool {
    building.effect != BuildingEffect::Shipyard || session.near_water(town.id)
}

/// Pictures a shipyard on its card with a boat. False for any other building.
pub fn thumbnail(ui: &Ui, building: &BuildingDef, r: Rect) -> bool {
    let shipyard = building.effect == BuildingEffect::Shipyard;
    if shipyard {
        paint::fit(ui, ui.art.object("boat"), &building.name, r);
    }
    shipyard
}

/// What the shipyard does, for its tooltip and card.
pub fn words() -> Vec<String> {
    vec![
        format!("Builds boats on the water by the town: {} each", cost_text(&BOAT_COST)),
        "A hero beside a boat boards it by walking onto it".to_string(),
    ]
}

/// On the built shipyard's card at `card`, the button that builds a boat. True when it was
/// pressed.
pub fn boat_button(ui: &mut Ui, session: &GameSession, town: &Town, building: &BuildingDef, card: Rect) -> bool {
    if building.effect != BuildingEffect::Shipyard || !town.has_building(&building.id) {
        return false;
    }
    let (w, h) = (ui.s(92.0), ui.s(24.0));
    let button = snap(Rect::new(card.right() - w - ui.s(6.0), card.bottom() - h - ui.s(4.0), w, h));
    ui.soft_button(button, "Build boat", session.boat_refusal(town.id).is_none())
}
