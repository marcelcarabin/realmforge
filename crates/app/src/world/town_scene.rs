//! The picture of a town: each standing building drawn on its own plot.
//!
//! Coordinates are in a 520 x 340 picture that is scaled into the given rectangle.

use crate::style::{self, CREAM, GOLD, INK};
use super::theme::{faction_color, player_color};
use super::widgets::Ui;
use macroquad::prelude::*;
use realm_content::{BuildingDef, BuildingEffect, Content};
use realm_town::Town;

const SHADE: Color = style::OUTLINE;
const MASONRY: Color = Color::new(0.76, 0.70, 0.60, 1.0);
const TIMBERWORK: Color = Color::new(0.50, 0.33, 0.20, 1.0);

/// Where each dwelling tier stands: the centre of its foot.
const DWELLING_PLOTS: [(f32, f32); 7] =
    [(55.0, 262.0), (140.0, 232.0), (188.0, 292.0), (330.0, 292.0), (382.0, 232.0), (62.0, 178.0), (160.0, 163.0)];

#[derive(Clone, Copy)]
struct Canvas {
    origin: Vec2,
    unit: f32,
}

impl Canvas {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.origin + vec2(x, y) * self.unit
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let p = self.at(x, y);
        draw_rectangle(p.x, p.y, w * self.unit, h * self.unit, color);
    }

    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
        draw_triangle(self.at(a.0, a.1), self.at(b.0, b.1), self.at(c.0, c.1), color);
    }

    fn dot(&self, x: f32, y: f32, radius: f32, color: Color) {
        let p = self.at(x, y);
        draw_circle(p.x, p.y, radius * self.unit, color);
    }

    /// A walled block standing on (x, y), with a door.
    fn block(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        // A building on the bottom edge would cast outside the picture.
        if y < 330.0 {
            style::ground_shadow(self.at(x + 5.0, y), (w * 0.62) * self.unit);
        }
        self.rect(x - w / 2.0 - 2.0, y - h - 2.0, w + 4.0, h + 4.0, SHADE);
        self.rect(x - w / 2.0, y - h, w, h, color);
        self.rect(x - 4.0, y - 13.0, 8.0, 13.0, SHADE);
    }

    fn gable(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.tri((x - w / 2.0, y), (x + w / 2.0, y), (x, y - h), color);
    }

    fn flag(&self, x: f32, y: f32, color: Color) {
        self.rect(x - 1.0, y - 22.0, 2.0, 22.0, SHADE);
        let top = self.at(x + 1.0, y - 22.0);
        style::pennant(top, 22.0 * self.unit, 12.0 * self.unit, color, get_time() as f32, x * 0.05);
    }
}

fn ground(c: Canvas, faction: Color) {
    c.rect(0.0, 0.0, 520.0, 190.0, Color::new(0.36, 0.52, 0.70, 1.0));
    c.dot(448.0, 48.0, 24.0, Color::new(0.98, 0.92, 0.70, 1.0));
    for (x, y, w, h) in [(110.0, 190.0, 220.0, 90.0), (290.0, 190.0, 300.0, 70.0), (430.0, 190.0, 180.0, 100.0)] {
        let hill = Color::new(0.20 + faction.r * 0.12, 0.30 + faction.g * 0.12, 0.28 + faction.b * 0.12, 1.0);
        c.gable(x, y, w, h, hill);
    }
    c.rect(0.0, 190.0, 520.0, 150.0, Color::new(0.34, 0.45, 0.25, 1.0));
    c.tri((230.0, 340.0), (290.0, 340.0), (260.0, 200.0), Color::new(0.64, 0.53, 0.36, 1.0));
}

fn hall(c: Canvas, level: usize, color: Color) {
    let (x, y) = (265.0, 205.0);
    let height = 38.0 + level as f32 * 20.0;
    c.block(x, y, 70.0 + level as f32 * 10.0, height, MASONRY);
    c.gable(x, y - height, 84.0 + level as f32 * 10.0, 30.0, color);
    for i in 1..level {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        c.block(x + side * 52.0, y, 24.0, height + 12.0, MASONRY);
        c.gable(x + side * 52.0, y - height - 12.0, 34.0, 28.0, color);
    }
    c.flag(x, y - height - 28.0, color);
}

/// Each faction roofs its dwellings differently; higher tiers are larger.
fn dwelling(c: Canvas, faction: &str, tier: u8, x: f32, y: f32, color: Color) {
    let grown = f32::from(tier);
    let (w, h) = (34.0 + grown * 4.0, 22.0 + grown * 4.0);
    match faction {
        "emberkin" => {
            c.block(x, y, w, h, Color::new(0.30, 0.25, 0.26, 1.0));
            c.rect(x + w * 0.2, y - h - 18.0, 9.0, 18.0, SHADE);
            c.dot(x + w * 0.2 + 4.5, y - h - 22.0, 5.0, GOLD);
            c.rect(x - w / 2.0, y - h, w, 7.0, color);
        }
        "tidewardens" => {
            c.dot(x, y - h, w / 2.0, color);
            c.block(x, y, w, h, MASONRY);
            c.rect(x - w / 2.0 - 3.0, y - h - 3.0, w + 6.0, 5.0, color);
        }
        _ => {
            c.block(x, y, w * 0.75, h, TIMBERWORK);
            c.gable(x, y - h + 6.0, w + 12.0, 24.0, color);
            c.gable(x, y - h - 8.0, w * 0.75, 20.0, color);
        }
    }
    // One stud per tier.
    for i in 0..tier {
        c.dot(x - w / 2.0 + 4.0 + f32::from(i) * 5.5, y + 6.0, 2.2, CREAM);
    }
}

fn tavern(c: Canvas) {
    c.block(100.0, 322.0, 62.0, 36.0, TIMBERWORK);
    c.gable(100.0, 286.0, 78.0, 28.0, Color::new(0.45, 0.16, 0.14, 1.0));
    c.rect(133.0, 292.0, 20.0, 3.0, SHADE);
    c.dot(148.0, 304.0, 8.0, GOLD);
}

fn market(c: Canvas) {
    for (stall, x) in [405.0, 456.0].into_iter().enumerate() {
        c.rect(x - 20.0, 296.0, 4.0, 30.0, SHADE);
        c.rect(x + 16.0, 296.0, 4.0, 30.0, SHADE);
        c.rect(x - 18.0, 310.0, 36.0, 16.0, TIMBERWORK);
        for i in 0..6 {
            let color = if (i + stall) % 2 == 0 { Color::new(0.80, 0.24, 0.22, 1.0) } else { CREAM };
            c.rect(x - 24.0 + i as f32 * 8.0, 288.0, 8.0, 13.0, color);
        }
    }
}

fn spell_spire(c: Canvas, level: u8) {
    let height = 55.0 + f32::from(level) * 18.0;
    c.block(462.0, 235.0, 28.0, height, Color::new(0.55, 0.52, 0.70, 1.0));
    c.gable(462.0, 235.0 - height, 40.0, 26.0, Color::new(0.30, 0.20, 0.50, 1.0));
    c.dot(462.0, 235.0 - height - 34.0, 8.0, Color::new(0.65, 0.88, 1.0, 1.0));
    for i in 0..level {
        c.rect(459.0, 235.0 - 28.0 - f32::from(i) * 18.0, 6.0, 9.0, GOLD);
    }
}

fn palisade(c: Canvas, color: Color) {
    for i in 0..26 {
        let x = i as f32 * 20.0 + 2.0;
        if (220.0..296.0).contains(&x) {
            continue;
        }
        c.rect(x, 326.0, 15.0, 14.0, MASONRY);
        c.rect(x, 322.0, 6.0, 5.0, MASONRY);
    }
    for x in [212.0, 308.0] {
        c.block(x, 340.0, 24.0, 42.0, MASONRY);
        c.gable(x, 298.0, 34.0, 20.0, color);
    }
}

/// Draws `town` into `area`; hovering a building names it.
pub fn draw(ui: &Ui, content: &Content, town: &Town, area: Rect) {
    let c = Canvas { origin: area.point(), unit: area.w / 520.0 };
    let color = faction_color(&town.faction);
    ground(c, color);

    let built: Vec<&BuildingDef> = town.built.iter().filter_map(|b| content.building(b)).collect();
    // Hit areas for the hover names, in drawing order.
    let mut plots: Vec<(Rect, &str)> = Vec::new();
    let mut plot = |x: f32, y: f32, w: f32, h: f32, name| {
        let p = c.at(x - w / 2.0, y - h);
        plots.push((Rect::new(p.x, p.y, w * c.unit, h * c.unit), name));
    };

    let halls: Vec<_> = built
        .iter()
        .filter(|b| b.faction.is_none() && matches!(b.effect, BuildingEffect::Income(_)))
        .collect();
    if let Some(best) = halls.last() {
        hall(c, halls.len(), player_color(town.owner));
        plot(265.0, 205.0, 110.0, 110.0, best.name.as_str());
    }

    let guild = built
        .iter()
        .filter_map(|b| match b.effect {
            BuildingEffect::SpellGuild { level } => Some((level, b.name.as_str())),
            _ => None,
        })
        .max_by_key(|(level, _)| *level);
    if let Some((level, name)) = guild {
        spell_spire(c, level);
        plot(462.0, 235.0, 40.0, 70.0 + f32::from(level) * 18.0, name);
    }

    // Back rows first so that nearer houses overlap them.
    let mut dwellings: Vec<(u8, &BuildingDef)> = built
        .iter()
        .filter_map(|b| match b.effect {
            BuildingEffect::Dwelling { tier } => Some((tier, *b)),
            _ => None,
        })
        .collect();
    let spot = |tier: u8| DWELLING_PLOTS[usize::from(tier.saturating_sub(1)).min(DWELLING_PLOTS.len() - 1)];
    dwellings.sort_by(|a, b| spot(a.0).1.total_cmp(&spot(b.0).1));
    for (tier, def) in dwellings {
        let (x, y) = spot(tier);
        dwelling(c, town.faction.as_str(), tier, x, y, color);
        plot(x, y, 62.0, 64.0, def.name.as_str());
    }

    // Upgrades hang a lantern beside the dwelling they improve.
    for b in &built {
        if let BuildingEffect::DwellingUpgrade { tier, .. } = b.effect {
            let (x, y) = spot(tier);
            c.rect(x + 34.0, y - 28.0, 3.0, 28.0, SHADE);
            c.dot(x + 35.5, y - 32.0, 6.0, GOLD);
            plot(x + 35.5, y, 14.0, 40.0, b.name.as_str());
        }
    }

    for b in &built {
        match b.effect {
            BuildingEffect::Tavern => {
                tavern(c);
                plot(105.0, 322.0, 90.0, 66.0, b.name.as_str());
            }
            BuildingEffect::Market => {
                market(c);
                plot(430.0, 326.0, 100.0, 40.0, b.name.as_str());
            }
            _ => {}
        }
    }
    if let Some(fort) = built.iter().find(|b| matches!(b.effect, BuildingEffect::Fort { .. })) {
        palisade(c, player_color(town.owner));
        plot(260.0, 340.0, 520.0, 18.0, fort.name.as_str());
    }

    style::frame(area, ui.scale);
    if let Some((_, name)) = plots.iter().rev().find(|(r, _)| ui.hovered(*r)) {
        let w = ui.width_of(name, 20.0) + ui.s(16.0);
        let x = (ui.mouse.x + ui.s(12.0)).min(area.x + area.w - w);
        let tip = Rect::new(x, (ui.mouse.y - ui.s(30.0)).max(area.y), w, ui.s(26.0));
        ui.panel(tip);
        ui.text_centered(name, tip, 20.0, INK);
    }
}
