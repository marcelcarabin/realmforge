//! War machines: their painted pictures, or failing those, plain shapes.

use crate::art::Art;
use macroquad::prelude::*;
use realm_core::MachineKind;

const WOOD: Color = Color::new(0.50, 0.33, 0.18, 1.0);
const WOOD_DARK: Color = Color::new(0.24, 0.15, 0.08, 1.0);
const IRON: Color = Color::new(0.60, 0.61, 0.66, 1.0);
const IRON_DARK: Color = Color::new(0.22, 0.23, 0.27, 1.0);
const CANVAS: Color = Color::new(0.89, 0.84, 0.70, 1.0);
const CANVAS_DARK: Color = Color::new(0.55, 0.48, 0.36, 1.0);
const CORD: Color = Color::new(0.92, 0.88, 0.76, 1.0);
const LEAF: Color = Color::new(0.30, 0.62, 0.30, 1.0);
const FLETCH: Color = Color::new(0.80, 0.26, 0.20, 1.0);

/// Maps the machine's own coordinates (x forward, y up from the ground, both in heights)
/// onto the screen.
struct Frame {
    foot: Vec2,
    height: f32,
    facing: f32,
}

impl Frame {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.foot + vec2(x * self.facing, -y) * self.height
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), thick: f32, color: Color) {
        let (p, q) = (self.at(a.0, a.1), self.at(b.0, b.1));
        draw_line(p.x, p.y, q.x, q.y, thick * self.height, color);
    }

    /// A line with a dark edge round it.
    fn beam(&self, a: (f32, f32), b: (f32, f32), thick: f32, color: Color, edge: Color) {
        self.line(a, b, thick + 0.03, edge);
        self.line(a, b, thick, color);
    }

    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
        draw_triangle(self.at(a.0, a.1), self.at(b.0, b.1), self.at(c.0, c.1), color);
    }

    fn quad(&self, corners: [(f32, f32); 4], color: Color) {
        self.tri(corners[0], corners[1], corners[2], color);
        self.tri(corners[0], corners[2], corners[3], color);
    }

    fn wheel(&self, x: f32, y: f32, r: f32) {
        let c = self.at(x, y);
        let r = r * self.height;
        draw_circle(c.x, c.y, r * 1.12, WOOD_DARK);
        draw_circle(c.x, c.y, r, WOOD);
        draw_circle_lines(c.x, c.y, r * 0.98, r * 0.18, IRON_DARK);
        for i in 0..4 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let d = vec2(a.cos(), a.sin()) * r * 0.9;
            draw_line(c.x - d.x, c.y - d.y, c.x + d.x, c.y + d.y, r * 0.14, WOOD_DARK);
        }
        draw_circle(c.x, c.y, r * 0.24, IRON);
    }
}

/// Widest a painted machine may be, in shape-art heights: wider pictures are drawn smaller.
const PAINTED_WIDTH: f32 = 1.7;
/// Tallest a painted machine may be, in shape-art heights: the pictures leave air round
/// the frame.
const PAINTED_HEIGHT: f32 = 1.15;

/// Draws `kind` standing on `foot`, about `height` tall, facing right unless `mirrored`:
/// its painted picture when the art has one (`unit/machine.<kind>`), the shapes otherwise.
pub fn draw_with(art: &Art, kind: MachineKind, foot: Vec2, height: f32, mirrored: bool) {
    match art.unit(&realm_combat::machine_stats(kind).id) {
        Some(sprite) => {
            let size = sprite.size();
            let tall = (height * PAINTED_WIDTH * size.y / size.x.max(1.0)).min(height * PAINTED_HEIGHT);
            crate::art::draw_anchored(sprite, foot, tall, mirrored);
        }
        None => draw(kind, foot, height, mirrored),
    }
}

/// Draws `kind` from shapes standing on `foot`, about `height` tall, facing right unless
/// `mirrored`.
pub fn draw(kind: MachineKind, foot: Vec2, height: f32, mirrored: bool) {
    let f = Frame {
        foot,
        height,
        facing: if mirrored { -1.0 } else { 1.0 },
    };
    match kind {
        MachineKind::Thornbow => thornbow(&f),
        MachineKind::MendersTent => tent(&f),
        MachineKind::QuiverWagon => wagon(&f),
    }
}

/// A great crossbow on a wheeled trestle.
fn thornbow(f: &Frame) {
    // Trestle legs and wheels.
    f.beam((-0.36, 0.06), (0.02, 0.46), 0.07, WOOD, WOOD_DARK);
    f.beam((0.30, 0.06), (0.02, 0.46), 0.07, WOOD, WOOD_DARK);
    f.wheel(-0.30, 0.14, 0.14);
    f.wheel(0.30, 0.14, 0.14);
    // Stock, tilted up towards the enemy.
    f.beam((-0.46, 0.44), (0.48, 0.56), 0.10, WOOD, WOOD_DARK);
    f.line((-0.40, 0.47), (0.40, 0.57), 0.02, IRON);
    // Bow arms sweeping back from the nose, and the drawn cord.
    let upper = [(0.40, 0.56), (0.38, 0.72), (0.30, 0.86), (0.18, 0.94)];
    let lower = [(0.40, 0.56), (0.38, 0.40), (0.30, 0.27), (0.18, 0.20)];
    for arm in [upper, lower] {
        for w in arm.windows(2) {
            f.beam(w[0], w[1], 0.06, IRON, IRON_DARK);
        }
    }
    f.line(upper[3], (-0.12, 0.52), 0.018, CORD);
    f.line(lower[3], (-0.12, 0.52), 0.018, CORD);
    // A bolt in the groove.
    f.line((-0.10, 0.53), (0.56, 0.58), 0.025, WOOD_DARK);
    f.tri((0.62, 0.585), (0.53, 0.62), (0.54, 0.54), IRON);
    f.tri((-0.10, 0.53), (-0.18, 0.58), (-0.18, 0.49), FLETCH);
}

/// A canvas tent with a leaf pennant.
fn tent(f: &Frame) {
    f.tri((-0.52, -0.01), (0.52, -0.01), (0.0, 0.82), CANVAS_DARK);
    f.tri((-0.46, 0.02), (0.46, 0.02), (0.0, 0.76), CANVAS);
    // Seams.
    f.line((0.0, 0.76), (-0.22, 0.02), 0.02, CANVAS_DARK);
    f.line((0.0, 0.76), (0.22, 0.02), 0.02, CANVAS_DARK);
    // Open flap.
    f.tri((-0.13, 0.02), (0.13, 0.02), (0.0, 0.40), Color::new(0.20, 0.13, 0.08, 1.0));
    f.tri((0.0, 0.40), (0.13, 0.02), (0.20, 0.08), CANVAS_DARK);
    // A green band with a white leaf: the healer's sign.
    f.quad([(-0.30, 0.30), (0.30, 0.30), (0.25, 0.40), (-0.25, 0.40)], LEAF);
    let c = f.at(-0.20, 0.35);
    draw_ellipse(c.x, c.y, f.height * 0.05, f.height * 0.025, 20.0, CORD);
    // Pole and pennant.
    f.beam((0.0, 0.76), (0.0, 1.02), 0.03, WOOD, WOOD_DARK);
    f.tri((0.0, 1.02), (0.0, 0.90), (0.20, 0.96), LEAF);
    // Guy ropes and pegs.
    f.line((-0.40, 0.12), (-0.62, 0.0), 0.012, CORD);
    f.line((0.40, 0.12), (0.62, 0.0), 0.012, CORD);
}

/// A cart heaped with sheaves of arrows.
fn wagon(f: &Frame) {
    // Arrows behind the side boards.
    for (i, x) in [-0.32f32, -0.20, -0.08, 0.04, 0.16, 0.28].into_iter().enumerate() {
        let lean = if i % 2 == 0 { 0.05 } else { -0.04 };
        let top = 0.86 - 0.04 * (i % 3) as f32;
        f.line((x, 0.40), (x + lean, top), 0.02, WOOD);
        f.tri((x + lean, top), (x + lean - 0.04, top - 0.08), (x + lean + 0.04, top - 0.08), FLETCH);
    }
    // Bed and side boards.
    f.quad([(-0.48, 0.24), (0.44, 0.24), (0.48, 0.58), (-0.50, 0.58)], WOOD_DARK);
    f.quad([(-0.45, 0.27), (0.41, 0.27), (0.44, 0.55), (-0.47, 0.55)], WOOD);
    for y in [0.36, 0.46] {
        f.line((-0.46, y), (0.43, y), 0.015, WOOD_DARK);
    }
    f.line((-0.46, 0.55), (0.44, 0.55), 0.03, IRON);
    // Shaft forward.
    f.beam((0.44, 0.30), (0.70, 0.18), 0.04, WOOD, WOOD_DARK);
    f.wheel(-0.28, 0.16, 0.16);
    f.wheel(0.26, 0.16, 0.16);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_flips_only_the_forward_direction() {
        let right = Frame { foot: vec2(100.0, 200.0), height: 50.0, facing: 1.0 };
        let left = Frame { facing: -1.0, ..right };
        assert_eq!(right.at(0.5, 1.0), vec2(125.0, 150.0));
        assert_eq!(left.at(0.5, 1.0), vec2(75.0, 150.0));
    }
}
