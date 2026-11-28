//! The adventure-map camera and the mouse gestures that steer it. Pure math.

use macroquad::math::{vec2, Rect, Vec2};
use realm_core::Tile;
use std::ops::Range;

/// Zoom is the side of a tile in design units.
pub const MIN_ZOOM: f32 = 24.0;
pub const MAX_ZOOM: f32 = 120.0;
/// Games open zoomed all the way out.
const DEFAULT_ZOOM: f32 = MIN_ZOOM;
/// How much one notch of the wheel changes the zoom.
/// Each zoom notch scales the map by this much: even steps at every size.
const ZOOM_STEP: f32 = 1.2;
/// Pointer travel, in pixels, beyond which a press is a drag rather than a click.
const DRAG_SLOP: f32 = 6.0;
/// Tiles the map may be scrolled down past its top edge, so that heroes and other tall
/// sprites on the first row are not cut off.
const TOP_HEADROOM: f32 = 1.0;
/// Tiles the view may scroll past each edge of the map.
const EDGE_ROOM: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Map point, in tiles, shown at the centre of the viewport.
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, zoom: DEFAULT_ZOOM }
    }
}

impl Camera {
    pub fn center_on(&mut self, tile: Tile) {
        self.x = tile.x as f32 + 0.5;
        self.y = tile.y as f32 + 0.5;
    }

    /// Screen pixels per tile at the layout scale `scale`: a whole number, so that
    /// neighbouring tiles share their edges exactly.
    pub fn tile_px(&self, scale: f32) -> f32 {
        // The map keeps its size however small the interface is drawn.
        (self.zoom * scale / super::widgets::UI_SHRINK).round().max(8.0)
    }

    /// Where the map's first tile starts on screen, on a whole pixel.
    pub fn origin(&self, view: Rect, px: f32) -> Vec2 {
        (view.point() + view.size() * 0.5 - vec2(self.x, self.y) * px).round()
    }

    /// Screen rectangle of `tile`, with tiles `px` pixels wide.
    pub fn tile_rect(&self, tile: Tile, view: Rect, px: f32) -> Rect {
        let at = self.origin(view, px) + vec2(tile.x as f32, tile.y as f32) * px;
        Rect::new(at.x, at.y, px, px)
    }

    /// The tile under screen point `at` (possibly off the map).
    pub fn tile_at(&self, at: Vec2, view: Rect, px: f32) -> Tile {
        let on_map = (at - self.origin(view, px)) / px;
        Tile::new(on_map.x.floor() as i32, on_map.y.floor() as i32)
    }

    /// Moves the camera by a distance in screen pixels.
    pub fn pan(&mut self, by: Vec2, px: f32) {
        self.x += by.x / px;
        self.y += by.y / px;
    }

    /// Keeps the viewport on the map; an axis smaller than the viewport is centred.
    /// `covered` pixels along the bottom of the view are hidden, so the map may be
    /// scrolled that much further up. The top edge has `TOP_HEADROOM` tiles of slack.
    /// Keeps the camera over the map, with `EDGE_ROOM` tiles of slack past every edge so
    /// things on the outermost tiles are seen whole, not cut by the window.
    pub fn clamp_over(&mut self, view: Rect, px: f32, width: u32, height: u32, covered: f32) {
        let axis = |value: f32, shown: f32, size: f32, before: f32, beyond: f32| {
            let (low, high) = (shown / 2.0 - before, size - shown / 2.0 + beyond);
            if high <= low {
                size / 2.0
            } else {
                value.clamp(low, high)
            }
        };
        self.x = axis(self.x, view.w / px, width as f32, EDGE_ROOM, EDGE_ROOM);
        self.y = axis(self.y, view.h / px, height as f32, TOP_HEADROOM + EDGE_ROOM, covered / px + EDGE_ROOM);
    }

    /// [`Camera::clamp_over`] for one layer of a map, whose tiles lie in the grid's `rows`.
    pub fn clamp_over_rows(&mut self, view: Rect, px: f32, width: u32, rows: Range<i32>, covered: f32) {
        let top = rows.start as f32;
        self.y -= top;
        self.clamp_over(view, px, width, rows.len() as u32, covered);
        self.y += top;
    }

    /// Columns and rows at least partly inside the viewport.
    pub fn visible_tiles(&self, view: Rect, px: f32, width: u32, height: u32) -> (Range<i32>, Range<i32>) {
        let axis = |centre: f32, shown: f32, size: u32| {
            let first = (centre - shown / 2.0).floor() as i32;
            let end = (centre + shown / 2.0).ceil() as i32;
            first.clamp(0, size as i32)..end.clamp(0, size as i32)
        };
        (axis(self.x, view.w / px, width), axis(self.y, view.h / px, height))
    }

    pub fn zoom_by(&mut self, notches: i32) {
        self.zoom = (self.zoom * ZOOM_STEP.powi(notches)).clamp(MIN_ZOOM, MAX_ZOOM);
    }
}

/// Scroll direction (-1, 0 or 1 per axis) for a pointer resting within `edge` pixels of the
/// window border.
pub fn edge_scroll(mouse: Vec2, width: f32, height: f32, edge: f32) -> Vec2 {
    let outside = mouse.x < 0.0 || mouse.y < 0.0 || mouse.x > width || mouse.y > height;
    if outside || mouse == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let axis = |at: f32, size: f32| {
        if at <= edge {
            -1.0
        } else if at >= size - edge {
            1.0
        } else {
            0.0
        }
    };
    vec2(axis(mouse.x, width), axis(mouse.y, height))
}

/// How long a key must be down before it counts as held rather than tapped, in seconds.
const TAP_LIMIT: f32 = 0.25;

/// A key with two jobs: a quick tap is a command, holding it scrolls.
#[derive(Clone, Copy, Debug, Default)]
pub struct TapOrHold {
    held_for: Option<f32>,
}

impl TapOrHold {
    /// Call once a frame with the key's state; returns (holding, tapped).
    pub fn update(&mut self, down: bool, dt: f32) -> (bool, bool) {
        // The first frame down counts as zero time, so one slow frame cannot swallow a tap.
        if down {
            let held = self.held_for.map_or(0.0, |t| t + dt);
            self.held_for = Some(held);
            (held >= TAP_LIMIT, false)
        } else {
            (false, self.held_for.take().is_some_and(|t| t < TAP_LIMIT))
        }
    }
}

/// Tells map drags apart from map clicks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drag {
    held: Option<Held>,
}

#[derive(Clone, Copy, Debug)]
struct Held {
    start: Vec2,
    last: Vec2,
    dragging: bool,
}

impl Drag {
    pub fn press(&mut self, at: Vec2) {
        self.held = Some(Held { start: at, last: at, dragging: false });
    }

    /// While held: how far to drag the map since the previous call.
    pub fn update(&mut self, at: Vec2) -> Vec2 {
        let Some(held) = &mut self.held else { return Vec2::ZERO };
        held.dragging |= held.start.distance(at) > DRAG_SLOP;
        if !held.dragging {
            return Vec2::ZERO;
        }
        let moved = at - held.last;
        held.last = at;
        moved
    }

    /// Ends the gesture; true when it was a click.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some_and(|held| !held.dragging)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 };

    fn at(x: f32, y: f32) -> Camera {
        Camera { x, y, zoom: DEFAULT_ZOOM }
    }

    #[test]
    fn centred_tile_sits_in_the_middle_of_the_viewport() {
        let mut c = at(0.0, 0.0);
        c.center_on(Tile::new(10, 20));
        let r = c.tile_rect(Tile::new(10, 20), VIEW, 40.0);
        assert_eq!((r.x, r.y, r.w, r.h), (180.0, 80.0, 40.0, 40.0));
    }

    #[test]
    fn tile_at_inverts_tile_rect_with_an_offset_viewport() {
        let c = at(7.25, 3.75);
        let view = Rect::new(13.0, 29.0, 400.0, 200.0);
        let tile = Tile::new(5, 2);
        let r = c.tile_rect(tile, view, 32.0);
        assert_eq!(c.tile_at(vec2(r.x + 1.0, r.y + 1.0), view, 32.0), tile);
        assert_eq!(c.tile_at(vec2(r.x + 31.0, r.y + 31.0), view, 32.0), tile);
        assert_eq!(c.tile_at(vec2(r.x - 1.0, r.y + 1.0), view, 32.0), Tile::new(4, 2));
    }

    #[test]
    fn pan_converts_pixels_to_tiles() {
        let mut c = at(5.0, 5.0);
        c.pan(vec2(80.0, -40.0), 40.0);
        assert_eq!((c.x, c.y), (7.0, 4.0));
    }

    #[test]
    fn clamp_keeps_the_viewport_on_the_map() {
        let mut c = at(-100.0, 100.0);
        c.clamp_over(VIEW, 40.0, 36, 36, 0.0);
        assert_eq!((c.x, c.y), (5.0 - EDGE_ROOM, 33.5 + EDGE_ROOM));
    }

    #[test]
    fn clamp_centres_a_map_smaller_than_the_viewport() {
        let mut c = at(0.0, 99.0);
        c.clamp_over(VIEW, 40.0, 4, 2, 0.0);
        assert_eq!((c.x, c.y), (2.0, 1.0));
    }

    #[test]
    fn the_map_can_be_scrolled_up_past_whatever_covers_the_bottom() {
        let mut c = at(10.0, 100.0);
        c.clamp_over(VIEW, 40.0, 36, 36, 80.0);
        assert_eq!(c.y, 33.5 + 2.0 + EDGE_ROOM);
        // Elsewhere it behaves as before, with a tile of headroom above the first row.
        let mut c = at(-100.0, -100.0);
        c.clamp_over(VIEW, 40.0, 36, 36, 80.0);
        assert_eq!((c.x, c.y), (5.0 - EDGE_ROOM, 2.5 - TOP_HEADROOM - EDGE_ROOM));
    }

    #[test]
    fn visible_tiles_cover_partial_tiles_and_stay_on_the_map() {
        let (xs, ys) = at(5.0, 2.5).visible_tiles(VIEW, 40.0, 36, 36);
        assert_eq!((xs, ys), (0..10, 0..5));
        let (xs, ys) = at(10.5, 10.0).visible_tiles(VIEW, 40.0, 36, 36);
        assert_eq!((xs, ys), (5..16, 7..13));
        let (xs, _) = at(35.0, 10.0).visible_tiles(VIEW, 40.0, 36, 36);
        assert_eq!(xs, 30..36);
    }

    #[test]
    fn tiles_land_on_whole_pixels_at_every_zoom_and_scale() {
        let mut c = Camera { zoom: MIN_ZOOM, ..at(7.3, 3.9) };
        for _ in 0..8 {
            let px = c.tile_px(1.111);
            let r = c.tile_rect(Tile::new(3, 2), VIEW, px);
            assert_eq!((px.fract(), r.x.fract(), r.y.fract()), (0.0, 0.0, 0.0));
            c.zoom_by(1);
        }
    }

    #[test]
    fn the_view_starts_zoomed_all_the_way_out() {
        assert_eq!(Camera::default().zoom, MIN_ZOOM);
    }

    #[test]
    fn zoom_is_limited() {
        let mut c = at(0.0, 0.0);
        c.zoom_by(1000);
        assert_eq!(c.zoom, MAX_ZOOM);
        c.zoom_by(-1000);
        assert_eq!(c.zoom, MIN_ZOOM);
    }

    #[test]
    fn edge_scroll_only_at_the_border() {
        assert_eq!(edge_scroll(vec2(500.0, 400.0), 1000.0, 800.0, 6.0), vec2(0.0, 0.0));
        assert_eq!(edge_scroll(vec2(2.0, 400.0), 1000.0, 800.0, 6.0), vec2(-1.0, 0.0));
        assert_eq!(edge_scroll(vec2(999.0, 798.0), 1000.0, 800.0, 6.0), vec2(1.0, 1.0));
        // (0, 0) is what the window reports before the pointer has ever moved.
        assert_eq!(edge_scroll(vec2(0.0, 0.0), 1000.0, 800.0, 6.0), vec2(0.0, 0.0));
        assert_eq!(edge_scroll(vec2(1200.0, 400.0), 1000.0, 800.0, 6.0), vec2(0.0, 0.0));
        assert_eq!(edge_scroll(vec2(20.0, 400.0), 1000.0, 800.0, 24.0), vec2(-1.0, 0.0));
    }

    #[test]
    fn quick_release_is_a_tap() {
        let mut key = TapOrHold::default();
        assert_eq!(key.update(true, 0.016), (false, false));
        assert_eq!(key.update(false, 0.016), (false, true));
        assert_eq!(key.update(false, 0.016), (false, false));
    }

    #[test]
    fn long_press_holds_and_never_taps() {
        let mut key = TapOrHold::default();
        key.update(true, 0.016);
        assert_eq!(key.update(true, 0.3), (true, false));
        assert_eq!(key.update(false, 0.016), (false, false));
    }

    #[test]
    fn small_wobble_is_a_click() {
        let mut d = Drag::default();
        d.press(vec2(10.0, 10.0));
        assert_eq!(d.update(vec2(13.0, 10.0)), Vec2::ZERO);
        assert!(d.release());
    }

    #[test]
    fn long_travel_drags_and_is_not_a_click() {
        let mut d = Drag::default();
        d.press(vec2(10.0, 10.0));
        assert_eq!(d.update(vec2(30.0, 10.0)), vec2(20.0, 0.0));
        assert_eq!(d.update(vec2(12.0, 10.0)), vec2(-18.0, 0.0));
        assert!(!d.release());
    }

    #[test]
    fn release_without_a_press_is_not_a_click() {
        assert!(!Drag::default().release());
    }
}
