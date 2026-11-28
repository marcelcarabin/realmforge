//! Which ground a battle is fought on, and how big painted things stand on it.

use macroquad::color::Color;
use macroquad::math::{vec2, Vec2};
use realm_adventure::Terrain;
use realm_core::{FactionId, Hex};

/// The look of a battlefield.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Grass,
    Volcanic,
    Shore,
    Forest,
    Snow,
}

impl Theme {
    /// From the ground the fight started on; if that is unknown, from the defender's faction.
    pub fn choose(terrain: Option<Terrain>, defender: Option<&FactionId>) -> Theme {
        match terrain {
            Some(Terrain::Grass | Terrain::Hills) => Theme::Grass,
            Some(Terrain::Forest | Terrain::Swamp) => Theme::Forest,
            Some(Terrain::Sand | Terrain::Water) => Theme::Shore,
            Some(Terrain::Snow) => Theme::Snow,
            // Underground fights borrow the dark ash ground.
            Some(Terrain::Mountain | Terrain::CaveFloor | Terrain::Fungus | Terrain::Rock) => Theme::Volcanic,
            None => match defender.map(|f| f.0.as_str()) {
                Some("emberkin") => Theme::Volcanic,
                Some("tidewardens") => Theme::Shore,
                Some("thornfolk") => Theme::Forest,
                _ => Theme::Grass,
            },
        }
    }

    /// The [`crate::art::Art::backdrop`] key.
    pub fn backdrop_key(self) -> &'static str {
        match self {
            Theme::Grass => "battle.grass",
            Theme::Volcanic => "battle.volcanic",
            Theme::Shore => "battle.shore",
            Theme::Forest => "battle.forest",
            Theme::Snow => "battle.snow",
        }
    }

    /// Ground so light that markings on it must be darker to show.
    pub fn pale(self) -> bool {
        matches!(self, Theme::Shore | Theme::Snow)
    }

    /// The wash laid over the backdrop so that creatures and markings stand out from it.
    pub fn dim(self) -> Color {
        match self {
            Theme::Grass => Color::new(0.03, 0.06, 0.03, 0.22),
            Theme::Forest => Color::new(0.02, 0.05, 0.04, 0.20),
            Theme::Shore => Color::new(0.08, 0.05, 0.04, 0.10),
            Theme::Snow => Color::new(0.05, 0.08, 0.16, 0.09),
            Theme::Volcanic => Color::new(0.05, 0.02, 0.02, 0.03),
        }
    }

    /// The painted object standing on a blocked hex, picked by where it lies.
    pub fn obstacle_key(self, hex: Hex) -> &'static str {
        let choices: &[&str] = match self {
            Theme::Grass => &["rock.1", "tree.oak", "rock.1", "tree.dead"],
            Theme::Volcanic => &["mountain.2"],
            Theme::Shore => &["rock.1", "tree.palm", "rock.1"],
            Theme::Forest => &["rock.1", "tree.pine", "tree.oak", "tree.dead"],
            Theme::Snow => &["mountain.1", "tree.snowpine"],
        };
        let mixed = hex.q.wrapping_mul(7).wrapping_add(hex.r.wrapping_mul(3));
        choices[mixed.rem_euclid(choices.len() as i32) as usize]
    }
}

/// The height to draw a picture of `size` so that it is `tall` high but never wider than
/// `wide`.
pub fn boxed_height(size: Vec2, tall: f32, wide: f32) -> f32 {
    tall.min(wide * size.y / size.x.max(1.0))
}

/// Distance between hex rows, as a share of a hex's width.
const ROW: f32 = 0.866;

/// How tall a creature is drawn on hexes `hex_width` wide: within 1.25 hex rows, or 1.9 for
/// two-hex creatures, so that it stays clear of the stack two rows up in the same column.
pub fn creature_height(size: Vec2, hex_width: f32, large: bool) -> f32 {
    let (rows, wide) = if large { (1.9, 2.8) } else { (1.25, 1.75) };
    boxed_height(size, rows * ROW * hex_width, wide * hex_width)
}

/// How much further a creature's picture is raised in a round window, as a share of the
/// window's diameter, for the few whose pose hides the head from [`head_crop`].
pub fn bust_raise(unit: &str) -> f32 {
    match unit {
        // Diving under raised wings: its head is two thirds of the way down.
        "thornfolk.canopy_hawk" => 0.13,
        _ => 0.0,
    }
}

/// Where to stand a creature's picture so that a round window `diameter` across at `centre`
/// shows its head and shoulders: the foot point and drawn height for `draw_anchored`.
pub fn head_crop(size: Vec2, anchor: Vec2, centre: Vec2, diameter: f32) -> (Vec2, f32) {
    // Tall figures are zoomed to the upper body. A wide creature faces right with its head
    // well forward of its middle and often low under raised wings, so it keeps more of itself
    // and sits higher in the window, clear of the count badge. `lift` is how far above the
    // centre the picture's top goes, as a share of the diameter.
    let (zoom, focus, lift) = if size.x > size.y * 0.9 {
        (1.3, 0.70, 0.55)
    } else {
        (1.6, 0.5, 0.46)
    };
    let scale = (diameter * zoom / size.y.max(1.0)).max(diameter * 1.12 / size.x.max(1.0));
    let top = centre.y - diameter * lift;
    let left = centre.x - size.x * scale * focus;
    (
        vec2(left + anchor.x * scale, top + anchor.y * scale),
        size.y * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_combat::field::all_hexes;

    fn faction(name: &str) -> FactionId {
        FactionId::new(name)
    }

    #[test]
    fn the_terrain_decides_before_the_defender() {
        let ember = faction("emberkin");
        assert_eq!(
            Theme::choose(Some(Terrain::Snow), Some(&ember)),
            Theme::Snow
        );
        assert_eq!(Theme::choose(Some(Terrain::Sand), None), Theme::Shore);
        assert_eq!(Theme::choose(Some(Terrain::Swamp), None), Theme::Forest);
        assert_eq!(Theme::choose(Some(Terrain::Hills), None), Theme::Grass);
    }

    #[test]
    fn without_terrain_the_defenders_home_ground_is_used() {
        for (name, theme) in [
            ("emberkin", Theme::Volcanic),
            ("tidewardens", Theme::Shore),
            ("thornfolk", Theme::Forest),
            ("strangers", Theme::Grass),
        ] {
            assert_eq!(Theme::choose(None, Some(&faction(name))), theme);
        }
        assert_eq!(Theme::choose(None, None), Theme::Grass);
    }

    #[test]
    fn nothing_green_blocks_the_snow_or_the_ash() {
        for hex in all_hexes() {
            let snow = Theme::Snow.obstacle_key(hex);
            assert!(["mountain.1", "tree.snowpine"].contains(&snow), "{snow}");
            assert_eq!(Theme::Volcanic.obstacle_key(hex), "mountain.2");
        }
    }

    #[test]
    fn busy_bright_ground_is_calmed_more_than_dark_ground() {
        let dim = |t: Theme| t.dim().a;
        assert!(dim(Theme::Grass) > dim(Theme::Shore));
        assert!(dim(Theme::Forest) > dim(Theme::Snow));
        assert!(dim(Theme::Snow) > dim(Theme::Volcanic));
    }

    #[test]
    fn only_sand_and_snow_count_as_pale_ground() {
        let pale = [
            Theme::Grass,
            Theme::Volcanic,
            Theme::Shore,
            Theme::Forest,
            Theme::Snow,
        ]
        .map(Theme::pale);
        assert_eq!(pale, [false, false, true, false, true]);
    }

    #[test]
    fn every_hex_gets_an_obstacle_that_stays_put() {
        for theme in [Theme::Grass, Theme::Volcanic, Theme::Shore, Theme::Snow] {
            for hex in all_hexes() {
                assert_eq!(theme.obstacle_key(hex), theme.obstacle_key(hex));
            }
        }
        assert!(all_hexes().any(|h| Theme::Snow.obstacle_key(h) == "tree.snowpine"));
    }

    /// Distance between two rows of hexes `hex_width` wide.
    fn row(hex_width: f32) -> f32 {
        hex_width / 3.0_f32.sqrt() * 1.5
    }

    #[test]
    fn creatures_fit_within_their_share_of_the_rows() {
        let slim = vec2(300.0, 500.0);
        assert!((creature_height(slim, 50.0, false) - 1.25 * row(50.0)).abs() < 0.01);
        assert!((creature_height(slim, 50.0, true) - 1.9 * row(50.0)).abs() < 0.01);
    }

    /// Two rows apart is the same screen column: the lower creature's head must stay below
    /// the upper one's count plaque, which ends about 1.17 radii under its hex centre.
    #[test]
    fn a_creature_stays_clear_of_the_plaque_two_rows_up() {
        let radius = 31.0;
        let height = creature_height(vec2(300.0, 500.0), radius * 3.0_f32.sqrt(), false);
        let head = 3.0 * radius + 0.4 * radius - height;
        assert!(head > 1.17 * radius, "{head}");
    }

    #[test]
    fn wide_creatures_are_held_to_their_hexes() {
        let wide = vec2(1000.0, 250.0);
        let height = creature_height(wide, 50.0, false);
        assert!((height * 4.0 - 87.5).abs() < 0.001);
    }

    /// Where the left and top of the cropped picture land.
    fn corner(size: Vec2) -> (f32, f32, f32) {
        let anchor = vec2(size.x * 0.3, size.y);
        let (foot, height) = head_crop(size, anchor, vec2(100.0, 100.0), 50.0);
        let scale = height / size.y;
        (foot.x - anchor.x * scale, foot.y - anchor.y * scale, scale)
    }

    #[test]
    fn a_head_crop_fills_the_window_from_near_its_top() {
        for (size, expected_top) in [(vec2(300.0, 512.0), 77.0), (vec2(512.0, 300.0), 72.5)] {
            let (_, top, scale) = corner(size);
            assert!((top - expected_top).abs() < 0.001, "{top}");
            // Wide or tall, the picture reaches past the bottom of the window.
            assert!(top + size.y * scale >= 125.0);
            assert!(size.x * scale >= 50.0);
        }
    }

    #[test]
    fn tall_creatures_are_cropped_about_their_middle_and_wide_ones_towards_the_head() {
        let (left, _, scale) = corner(vec2(300.0, 512.0));
        assert!((left + 150.0 * scale - 100.0).abs() < 0.001);
        let (left, _, scale) = corner(vec2(512.0, 300.0));
        assert!((left + 0.70 * 512.0 * scale - 100.0).abs() < 0.001);
    }
}
