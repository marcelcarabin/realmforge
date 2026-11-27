//! Screen regions and hex <-> pixel math for the battlefield.

use macroquad::math::{vec2, Rect, Vec2};
use realm_combat::field::{in_bounds, HEIGHT, WIDTH};
use realm_core::Hex;

const SQRT_3: f32 = 1.732_050_8;

/// Placement of the 15x11 pointy-top field on screen.
#[derive(Clone, Copy, Debug)]
pub struct HexLayout {
    /// Top-left corner of the field's bounding box.
    pub origin: Vec2,
    /// Centre-to-corner distance of one hex.
    pub radius: f32,
}

impl HexLayout {
    /// The largest field that fits in `area`, centred.
    pub fn fit(area: Rect) -> Self {
        let unit = Self {
            origin: Vec2::ZERO,
            radius: 1.0,
        }
        .size();
        let radius = (area.w / unit.x).min(area.h / unit.y).max(1.0);
        let spare = vec2(area.w, area.h) - unit * radius;
        Self {
            origin: vec2(area.x, area.y) + spare * 0.5,
            radius,
        }
    }

    /// Width of one hex, flat side to flat side.
    pub fn hex_width(&self) -> f32 {
        SQRT_3 * self.radius
    }

    /// Size of the field's bounding box. Odd rows stick out half a hex to the right.
    pub fn size(&self) -> Vec2 {
        vec2(
            self.hex_width() * (WIDTH as f32 + 0.5),
            self.radius * (1.5 * (HEIGHT - 1) as f32 + 2.0),
        )
    }

    /// Centre of the hex at axial (0, 0).
    fn first_center(&self) -> Vec2 {
        self.origin + vec2(self.hex_width() * 0.5, self.radius)
    }

    /// Pixel centre of a hex.
    pub fn center(&self, hex: Hex) -> Vec2 {
        let (q, r) = (hex.q as f32, hex.r as f32);
        self.first_center() + vec2(self.hex_width() * (q + r * 0.5), self.radius * 1.5 * r)
    }

    /// The on-field hex under a pixel.
    pub fn hex_at(&self, point: Vec2) -> Option<Hex> {
        let local = (point - self.first_center()) / self.radius;
        let r = local.y / 1.5;
        let q = local.x / SQRT_3 - r * 0.5;
        Some(round_axial(q, r)).filter(|&hex| in_bounds(hex))
    }

    /// The six corners of a hex, clockwise from the lower right.
    pub fn corners(&self, hex: Hex) -> [Vec2; 6] {
        let center = self.center(hex);
        std::array::from_fn(|i| {
            let angle = (30.0 + 60.0 * i as f32).to_radians();
            center + vec2(angle.cos(), angle.sin()) * self.radius
        })
    }
}

/// Nearest hex to fractional axial coordinates (cube rounding).
fn round_axial(q: f32, r: f32) -> Hex {
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    Hex::new(rq as i32, rr as i32)
}

/// Where each part of the battle screen goes.
#[derive(Clone, Copy, Debug)]
pub struct ScreenLayout {
    /// Scale for text and widgets: 1.0 at 1440x900.
    pub unit: f32,
    /// The whole window.
    pub size: Vec2,
    /// Thickness of the frame around the window.
    pub edge: f32,
    pub header: Rect,
    /// The painted battleground: scenery, hero platforms and the field.
    pub ground: Rect,
    pub hex: HexLayout,
    /// Where each side's hero stands, attacker first.
    pub platforms: [Rect; 2],
    /// The turn-order strip.
    pub turns: Rect,
    pub actions: Rect,
    pub log: Rect,
}

impl ScreenLayout {
    /// The same screen with the battleground filling the whole frame, for the report.
    pub fn full_ground(mut self) -> Self {
        let edge = self.edge;
        self.ground = Rect::new(
            edge,
            edge,
            self.size.x - 2.0 * edge,
            self.size.y - 2.0 * edge,
        );
        self
    }

    /// Divides a `width` x `height` screen inside its frame: header on top, then the
    /// battleground with a hero platform at each side, the turn order, and at the bottom the
    /// buttons (left) and the log (right).
    pub fn new(width: f32, height: f32) -> Self {
        let unit = (width / 1440.0).min(height / 900.0).max(0.5);
        let edge = (11.0 * unit).round();
        let inner = width - 2.0 * edge;
        let header = Rect::new(edge, edge, inner, (54.0 * unit).round());
        let panel_height = (150.0 * unit).round();
        let panel_top = height - edge - panel_height;
        let split = (inner * 0.6).round();
        let actions = Rect::new(edge, panel_top, split, panel_height);
        let log = Rect::new(edge + split, panel_top, inner - split, panel_height);
        let strip = (62.0 * unit).round();
        let turns = Rect::new(edge, panel_top - strip, inner, strip);
        let ground = Rect::new(edge, header.bottom(), inner, turns.y - header.bottom());
        // Room above the field for the far edge of the backdrop and for the heads of the
        // back row, and beside it for the commanders.
        let scenery = 78.0 * unit;
        let wing = 150.0 * unit;
        let hex = HexLayout::fit(Rect::new(
            ground.x + wing,
            ground.y + scenery,
            ground.w - 2.0 * wing,
            ground.h - scenery - 6.0 * unit,
        ));
        let platform = vec2(148.0 * unit, 260.0 * unit);
        let top = hex.origin.y + hex.size().y * 0.32 - platform.y * 0.5;
        let left_margin = hex.origin.x - ground.x;
        let right_start = hex.origin.x + hex.size().x;
        let right_margin = ground.right() - right_start;
        let stand = |x: f32| Rect::new(x, top.max(ground.y + scenery), platform.x, platform.y);
        let platforms = [
            stand(ground.x + (left_margin - platform.x) * 0.5),
            stand(right_start + (right_margin - platform.x) * 0.5),
        ];
        Self {
            unit,
            size: vec2(width, height),
            edge,
            header,
            ground,
            hex,
            platforms,
            turns,
            actions,
            log,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_combat::field::{all_hexes, from_offset};

    fn layouts() -> Vec<HexLayout> {
        [
            (1440.0, 900.0),
            (800.0, 600.0),
            (2560.0, 1000.0),
            (900.0, 1400.0),
        ]
        .iter()
        .map(|&(w, h)| ScreenLayout::new(w, h).hex)
        .collect()
    }

    #[test]
    fn every_hex_round_trips_through_its_centre() {
        for layout in layouts() {
            for hex in all_hexes() {
                assert_eq!(layout.hex_at(layout.center(hex)), Some(hex));
            }
        }
    }

    #[test]
    fn points_well_inside_a_hex_round_trip() {
        for layout in layouts() {
            // 0.9 of the inradius, in twelve directions.
            let reach = layout.radius * 0.866 * 0.9;
            for hex in all_hexes() {
                for step in 0..12 {
                    let angle = step as f32 * std::f32::consts::TAU / 12.0;
                    let point = layout.center(hex) + vec2(angle.cos(), angle.sin()) * reach;
                    assert_eq!(layout.hex_at(point), Some(hex), "{hex:?} step {step}");
                }
            }
        }
    }

    #[test]
    fn points_off_the_field_hit_nothing() {
        let layout = layouts()[0];
        let left = layout.center(from_offset(0, 0)) - vec2(layout.radius * 2.0, 0.0);
        let right = layout.center(from_offset(WIDTH - 1, 1)) + vec2(layout.radius * 2.0, 0.0);
        let below = layout.center(from_offset(3, HEIGHT - 1)) + vec2(0.0, layout.radius * 2.0);
        for point in [left, right, below, layout.origin - vec2(1.0, 1.0)] {
            assert_eq!(layout.hex_at(point), None, "{point:?}");
        }
    }

    #[test]
    fn field_stays_inside_its_area_and_clear_of_the_panels() {
        for (w, h) in [
            (1440.0, 900.0),
            (800.0, 600.0),
            (2560.0, 1000.0),
            (900.0, 1400.0),
        ] {
            let screen = ScreenLayout::new(w, h);
            let end = screen.hex.origin + screen.hex.size();
            assert!(screen.hex.origin.x >= 0.0 && end.x <= w + 0.5);
            assert!(screen.hex.origin.y >= screen.header.bottom() - 0.5);
            assert!(end.y <= screen.log.y + 0.5 && end.y <= screen.actions.y + 0.5);
            assert!(screen.actions.right() <= screen.log.x + 0.5);
        }
    }

    #[test]
    fn the_field_turn_strip_and_hero_platforms_do_not_collide() {
        for (w, h) in [
            (1440.0, 900.0),
            (1210.0, 756.0),
            (800.0, 600.0),
            (2560.0, 1000.0),
            (900.0, 1400.0),
        ] {
            let s = ScreenLayout::new(w, h);
            let field = Rect::new(
                s.hex.origin.x,
                s.hex.origin.y,
                s.hex.size().x,
                s.hex.size().y,
            );
            assert!(s.header.bottom() <= s.ground.y + 0.5);
            assert!(s.ground.bottom() <= s.turns.y + 0.5);
            assert!(s.turns.bottom() <= s.actions.y + 0.5);
            assert!(field.y >= s.ground.y && field.bottom() <= s.turns.y + 0.5);
            for (i, platform) in s.platforms.iter().enumerate() {
                assert!(platform.x >= s.ground.x && platform.right() <= s.ground.right() + 0.5);
                assert!(platform.y >= s.ground.y && platform.bottom() <= s.ground.bottom() + 0.5);
                let clear = if i == 0 {
                    platform.right() <= field.x + 0.5
                } else {
                    platform.x >= field.right() - 0.5
                };
                assert!(clear, "platform {i} covers the field at {w}x{h}");
            }
            // Everything sits inside the outer frame.
            assert!(s.header.x >= s.edge && s.header.y >= s.edge);
            assert!(s.log.right() <= w - s.edge + 0.5 && s.log.bottom() <= h - s.edge + 0.5);
        }
    }
}
