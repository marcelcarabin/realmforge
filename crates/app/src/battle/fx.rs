//! One small shader laid over the art draw helpers, which cannot tint, fade, stretch or clip
//! on their own. Pictures are still drawn through `crate::art`.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;

const VERTEX: &str = r"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
varying highp vec2 at;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec2 Stretch;
void main() {
    vec3 p = position;
    p.y = Stretch.x + (p.y - Stretch.x) * Stretch.y;
    at = p.xy;
    gl_Position = Projection * Model * vec4(p, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}";

const FRAGMENT: &str = r"#version 100
precision highp float;
varying lowp vec2 uv;
varying lowp vec4 color;
varying highp vec2 at;
uniform sampler2D Texture;
uniform vec4 Wash;
uniform float Fade;
uniform vec3 Disc;
void main() {
    vec4 c = color * texture2D(Texture, uv);
    c.rgb = mix(c.rgb, Wash.rgb, Wash.a);
    c.a *= Fade;
    if (Disc.z > 0.0) {
        c.a *= clamp(Disc.z - distance(at, Disc.xy) + 0.5, 0.0, 1.0);
    }
    gl_FragColor = c;
}";

/// What to do to a picture while it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    /// Colour mixed over the picture; alpha is how far.
    pub wash: Color,
    /// Opacity of the whole picture.
    pub fade: f32,
    /// Stretches the picture upwards from the screen line `0` by the factor `1`.
    pub stretch: (f32, f32),
    /// Shows only what falls inside this circle: centre and radius.
    pub disc: Option<(Vec2, f32)>,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            wash: BLANK,
            fade: 1.0,
            stretch: (0.0, 1.0),
            disc: None,
        }
    }
}

impl Effect {
    /// The picture's shape in one flat colour.
    pub fn silhouette(color: Color) -> Self {
        Self {
            wash: Color::new(color.r, color.g, color.b, 1.0),
            fade: color.a,
            ..Self::default()
        }
    }

    pub fn clipped(centre: Vec2, radius: f32) -> Self {
        Self {
            disc: Some((centre, radius)),
            ..Self::default()
        }
    }
}

fn load() -> Option<Material> {
    let blend = BlendState::new(
        Equation::Add,
        BlendFactor::Value(BlendValue::SourceAlpha),
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    );
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            color_blend: Some(blend),
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("Stretch", UniformType::Float2),
            UniformDesc::new("Wash", UniformType::Float4),
            UniformDesc::new("Fade", UniformType::Float1),
            UniformDesc::new("Disc", UniformType::Float3),
        ],
        textures: Vec::new(),
    };
    let source = ShaderSource::Glsl {
        vertex: VERTEX,
        fragment: FRAGMENT,
    };
    load_material(source, params)
        .map_err(|e| eprintln!("battle: effects are off: {e}"))
        .ok()
}

thread_local! {
    static MATERIAL: std::cell::OnceCell<Option<Material>> = const { std::cell::OnceCell::new() };
}

/// Draws whatever `draw` draws with `effect` applied. Without the shader it is drawn plain.
pub fn with(effect: Effect, draw: impl FnOnce()) {
    let material = MATERIAL.with(|cell| cell.get_or_init(load).clone());
    let Some(material) = material else {
        draw();
        return;
    };
    let (centre, radius) = effect.disc.unwrap_or((Vec2::ZERO, 0.0));
    let wash = effect.wash;
    material.set_uniform("Stretch", vec2(effect.stretch.0, effect.stretch.1));
    material.set_uniform("Wash", vec4(wash.r, wash.g, wash.b, wash.a));
    material.set_uniform("Fade", effect.fade);
    material.set_uniform("Disc", vec3(centre.x, centre.y, radius));
    gl_use_material(&material);
    draw();
    gl_use_default_material();
}
