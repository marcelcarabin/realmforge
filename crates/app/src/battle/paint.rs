//! Smooth shapes the painted look is built from: gradients, rounded plates, soft ovals and
//! rings, all as small vertex-coloured meshes.

use macroquad::prelude::*;

/// A colour with its alpha scaled.
pub fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

/// `a` mixed a share `t` of the way to `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// An opaque colour from bytes.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub fn shrink(r: Rect, by: f32) -> Rect {
    Rect::new(
        r.x + by,
        r.y + by,
        (r.w - 2.0 * by).max(0.0),
        (r.h - 2.0 * by).max(0.0),
    )
}

fn vertex(at: Vec2, color: Color) -> Vertex {
    Vertex::new(at.x, at.y, 0.0, 0.0, 0.0, color)
}

fn mesh(vertices: Vec<Vertex>, indices: Vec<u16>) {
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// A quad with a colour at each corner, clockwise from the top left.
pub fn quad(corners: [Vec2; 4], colors: [Color; 4]) {
    let vertices = corners
        .iter()
        .zip(colors)
        .map(|(&p, c)| vertex(p, c))
        .collect();
    mesh(vertices, vec![0, 1, 2, 0, 2, 3]);
}

fn corners_of(r: Rect) -> [Vec2; 4] {
    [
        vec2(r.x, r.y),
        vec2(r.right(), r.y),
        vec2(r.right(), r.bottom()),
        vec2(r.x, r.bottom()),
    ]
}

/// A rectangle shading from `top` to `bottom`.
pub fn gradient_v(r: Rect, top: Color, bottom: Color) {
    quad(corners_of(r), [top, top, bottom, bottom]);
}

/// A rectangle shading from `left` to `right`.
pub fn gradient_h(r: Rect, left: Color, right: Color) {
    quad(corners_of(r), [left, right, right, left]);
}

/// A convex outline filled from `middle` colour at `centre` to each point's colour.
pub fn fan(centre: Vec2, middle: Color, edge: &[(Vec2, Color)]) {
    if edge.len() < 3 {
        return;
    }
    let mut vertices = vec![vertex(centre, middle)];
    vertices.extend(edge.iter().map(|&(p, c)| vertex(p, c)));
    let count = edge.len() as u16;
    let indices = (0..count)
        .flat_map(|i| [0, i + 1, (i + 1) % count + 1])
        .collect();
    mesh(vertices, indices);
}

/// The band between two matching closed outlines.
pub fn band(outer: &[(Vec2, Color)], inner: &[(Vec2, Color)]) {
    let count = outer.len().min(inner.len()) as u16;
    let vertices = outer
        .iter()
        .take(usize::from(count))
        .chain(inner.iter().take(usize::from(count)))
        .map(|&(p, c)| vertex(p, c))
        .collect();
    let indices = (0..count)
        .flat_map(|i| {
            let j = (i + 1) % count;
            [i, j, i + count, j, j + count, i + count]
        })
        .collect();
    mesh(vertices, indices);
}

const ARC_STEPS: usize = 6;

/// Points round a rounded rectangle, clockwise.
fn outline(r: Rect, radius: f32) -> Vec<Vec2> {
    let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
    let turn = std::f32::consts::FRAC_PI_2;
    [
        (vec2(r.right() - radius, r.y + radius), -turn),
        (vec2(r.right() - radius, r.bottom() - radius), 0.0),
        (vec2(r.x + radius, r.bottom() - radius), turn),
        (vec2(r.x + radius, r.y + radius), 2.0 * turn),
    ]
    .into_iter()
    .flat_map(|(centre, from)| {
        (0..=ARC_STEPS).map(move |i| {
            let angle = from + turn * i as f32 / ARC_STEPS as f32;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
    })
    .collect()
}

/// A rounded rectangle shading from `top` to `bottom`.
pub fn rounded(r: Rect, radius: f32, top: Color, bottom: Color) {
    let shade = |p: Vec2| mix(top, bottom, (p.y - r.y) / r.h.max(1.0));
    let edge: Vec<_> = outline(r, radius)
        .into_iter()
        .map(|p| (p, shade(p)))
        .collect();
    let centre = r.center();
    fan(centre, shade(centre), &edge);
}

/// The outline of a rounded rectangle, `thickness` wide just inside `r`, shading from `top`
/// to `bottom`.
pub fn rounded_ring(r: Rect, radius: f32, thickness: f32, top: Color, bottom: Color) {
    let shade = |p: Vec2| (p, mix(top, bottom, (p.y - r.y) / r.h.max(1.0)));
    let outer: Vec<_> = outline(r, radius).into_iter().map(shade).collect();
    let inner: Vec<_> = outline(shrink(r, thickness), radius - thickness)
        .into_iter()
        .map(shade)
        .collect();
    band(&outer, &inner);
}

/// A soft halo spreading `spread` pixels outside a rounded rectangle.
pub fn rounded_glow(r: Rect, radius: f32, spread: f32, color: Color) {
    let inner: Vec<_> = outline(r, radius).into_iter().map(|p| (p, color)).collect();
    let outer: Vec<_> = outline(shrink(r, -spread), radius + spread)
        .into_iter()
        .map(|p| (p, faded(color, 0.0)))
        .collect();
    band(&outer, &inner);
}

fn ellipse_points(centre: Vec2, radius: Vec2, color: Color) -> Vec<(Vec2, Color)> {
    const STEPS: usize = 40;
    (0..STEPS)
        .map(|i| {
            let angle = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            (centre + vec2(angle.cos(), angle.sin()) * radius, color)
        })
        .collect()
}

/// An oval of solid colour out to `core` of its size, fading to nothing at its edge.
pub fn soft_ellipse(centre: Vec2, radius: Vec2, core: f32, color: Color) {
    let inner = ellipse_points(centre, radius * core, color);
    fan(centre, color, &inner);
    band(&ellipse_points(centre, radius, faded(color, 0.0)), &inner);
}

/// An oval ring from `inner` to `outer` radius, with a colour at each rim.
pub fn ellipse_ring(centre: Vec2, outer: Vec2, inner: Vec2, rim: Color, heart: Color) {
    band(
        &ellipse_points(centre, outer, rim),
        &ellipse_points(centre, inner, heart),
    );
}

/// A round ring whose colour runs from `lit` at the top left to `dim` at the bottom right,
/// like turned metal.
pub fn metal_ring(centre: Vec2, outer: f32, inner: f32, lit: Color, dim: Color) {
    let light = vec2(-0.6, -0.8);
    let shade = |radius: f32| -> Vec<(Vec2, Color)> {
        ellipse_points(centre, Vec2::splat(radius), WHITE)
            .into_iter()
            .map(|(p, _)| {
                let facing = (p - centre).normalize_or_zero().dot(light);
                (p, mix(dim, lit, 0.5 + 0.5 * facing))
            })
            .collect()
    };
    band(&shade(outer), &shade(inner));
}

pub fn disc(centre: Vec2, radius: f32, middle: Color, rim: Color) {
    fan(
        centre,
        middle,
        &ellipse_points(centre, Vec2::splat(radius), rim),
    );
}

/// A small lozenge, for studs and dividers.
pub fn diamond(centre: Vec2, half: Vec2, top: Color, bottom: Color) {
    quad(
        [
            centre - vec2(0.0, half.y),
            centre + vec2(half.x, 0.0),
            centre + vec2(0.0, half.y),
            centre - vec2(half.x, 0.0),
        ],
        [top, mix(top, bottom, 0.5), bottom, mix(top, bottom, 0.5)],
    );
}

/// Shades the inside of `area`: `color` at the edges fading to nothing `depth` pixels in.
pub fn edge_shade(area: Rect, depth: f32, color: Color) {
    let outer = corners_of(area).map(|p| (p, color));
    let inner = corners_of(shrink(area, depth)).map(|p| (p, faded(color, 0.0)));
    band(&outer, &inner);
}

/// A line through every point.
pub fn polyline(points: &[Vec2], thickness: f32, color: Color) {
    for pair in points.windows(2) {
        draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, thickness, color);
    }
}
