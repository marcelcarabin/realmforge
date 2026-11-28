//! The mood of the adventure map: the light of the day of the week laid over the land, and
//! the smoke rising from the chimneys of owned towns. Both are drawn over the map only, never
//! over the panels, and both are pure functions of the date and the clock.

use macroquad::prelude::*;
use realm_core::Date;
use std::f32::consts::PI;

/// The tint laid over the map on each day of the week, Monday first: a colour and how strongly
/// it lies over the land. Mondays are cool and morning-blue, midweek is untinted, and Sunday
/// is a warm golden evening.
const DAYS: [(Color, f32); 7] = [
    (Color::new(0.52, 0.70, 1.00, 1.0), 0.10),
    (Color::new(0.58, 0.72, 1.00, 1.0), 0.06),
    (Color::new(0.80, 0.80, 0.80, 1.0), 0.0),
    (Color::new(0.80, 0.80, 0.80, 1.0), 0.0),
    (Color::new(1.00, 0.88, 0.66, 1.0), 0.03),
    (Color::new(1.00, 0.80, 0.50, 1.0), 0.07),
    (Color::new(1.00, 0.72, 0.34, 1.0), 0.13),
];

/// The tint of the map on `date`, with its strength as alpha. Weekdays wrap every seven days.
pub fn light_of_day(date: Date) -> Color {
    let (colour, strength) = DAYS[(date.day_of_week() as usize).clamp(1, 7) - 1];
    Color { a: strength, ..colour }
}

/// Lays the day's light over the map area `view`. Nothing is drawn on an untinted day.
pub fn tint_map(view: Rect, date: Date) {
    let light = light_of_day(date);
    if light.a > 0.0 {
        draw_rectangle(view.x, view.y, view.w, view.h, light);
    }
}

/// Seconds a puff takes to rise from its chimney and fade.
const PUFF_LIFE: f32 = 4.0;
/// Puffs rising from one chimney at once.
const PUFFS: u32 = 3;
/// The colour of the smoke, a warm grey.
const SMOKE: Color = Color::new(0.80, 0.78, 0.74, 1.0);

/// Where a puff is in its life, 0..1, and how opaque it is then (0 at both ends).
fn puff_state(time: f32, phase: f32, index: u32) -> (f32, f32) {
    let life = ((time + phase) / PUFF_LIFE + index as f32 / PUFFS as f32).rem_euclid(1.0);
    (life, (life * PI).sin().max(0.0))
}

/// Smoke rising from a chimney whose foot is at `at`, in a town `px` wide. `phase` keeps
/// neighbouring towns out of step.
pub fn chimney_smoke(at: Vec2, px: f32, time: f32, phase: f32) {
    for index in 0..PUFFS {
        let (life, opacity) = puff_state(time, phase, index);
        // The puff climbs, spreads and drifts a little to one side.
        let drift = (life * 2.0 + index as f32).sin() * 0.10 * px;
        let centre = at + vec2(drift + life * 0.12 * px, -life * 1.1 * px);
        let grown = (0.10 + 0.24 * life) * px;
        let colour = Color { a: 0.42 * opacity, ..SMOKE };
        crate::style::soft_ellipse(centre, grown, grown * 0.8, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mondays_are_cool_sundays_warm_and_midweek_untinted() {
        let day = |d| light_of_day(Date { day: d });
        let monday = day(1);
        assert!(monday.b > monday.r && monday.a > 0.0);
        let sunday = day(7);
        assert!(sunday.r > sunday.b && sunday.a > 0.0);
        assert_eq!(day(4).a, 0.0);
        assert_eq!(day(3).a, 0.0);
    }

    #[test]
    fn the_week_repeats_every_seven_days() {
        for d in 1..=7 {
            assert_eq!(light_of_day(Date { day: d }), light_of_day(Date { day: d + 7 }));
        }
    }

    #[test]
    fn neighbouring_days_differ_only_a_little() {
        for d in 1..7 {
            let (a, b) = (light_of_day(Date { day: d }), light_of_day(Date { day: d + 1 }));
            assert!((a.r - b.r).abs() < 0.35 && (a.b - b.b).abs() < 0.35 && (a.a - b.a).abs() < 0.08);
        }
    }

    #[test]
    fn puffs_fade_in_and_out_over_their_life() {
        let (_, open) = puff_state(0.0, 0.0, 0);
        assert!(open < 1e-6);
        let (mid, lit) = puff_state(PUFF_LIFE / 2.0, 0.0, 0);
        assert!((mid - 0.5).abs() < 1e-4 && lit > 0.99);
        for step in 0..100 {
            let (_, opacity) = puff_state(step as f32 * 0.07, 1.3, 2);
            assert!((0.0..=1.0).contains(&opacity));
        }
    }
}
