//! The weekly round of the map's sites: lairs and caves fill up; wellsprings, mills and
//! charm fonts may be visited anew.

use crate::object::MapObject;
use crate::world::World;
use realm_core::UnitId;

impl World {
    /// Starts a new week at the sites: every lair gains `growth(unit)` creatures, every
    /// cleared cave renews its offer of that many, and wellsprings, mills and charm fonts
    /// may be visited again.
    pub fn refresh_sites(&mut self, growth: impl Fn(&UnitId) -> u32) {
        for object in self.objects.values_mut() {
            match object {
                MapObject::Lair {
                    unit, available, ..
                } => *available = available.saturating_add(growth(unit)),
                MapObject::Cave {
                    unit,
                    guards: 0,
                    available,
                    ..
                } => *available = growth(unit),
                MapObject::Wellspring { drawn } => drawn.clear(),
                MapObject::CharmFont { drunk } => drunk.clear(),
                MapObject::Watermill { visited } | MapObject::Windmill { visited, .. } => {
                    visited.clear()
                }
                _ => {}
            }
        }
    }
}
