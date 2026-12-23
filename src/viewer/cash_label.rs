use glam::{Mat4, Quat, Vec3};
use miniquad::{PipelineParams, RenderingBackend, TextureId, UniformType};
use race_n_chase::font::Font;

use super::quad_mesh::{pixel_quad, QuadMesh, PIXELS_PER_BLOCK};
use crate::{
    geometry::Size,
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    texture::new_sharp_texture,
};

/// How long a label stays as it is, in seconds. This and how it flies apart are
/// measured in a video of the original game.
const RESTING_TIME: f32 = 0.2;
/// How long its pixels fly apart after that, in seconds.
const SPREADING_TIME: f32 = 0.64;
/// How much further apart the pixels get per second, in pixels.
const SPREADING_SPEED: f32 = 6.25;

const SHADER: Shader = Shader {
    name: "cash label",
    glsl_vertex: QuadMesh::GLSL_VERTEX,
    glsl_fragment: include_str!("shaders/cash_labels.frag"),
    metal: include_str!("shaders/cash_labels.metal"),
    textures: &["digit"],
};

#[repr(C)]
struct LabelUniforms {
    view_projection: [f32; 16],
    /// Of the digit, in pixels.
    size: [f32; 2],
    /// How far apart its pixels are, in pixels.
    spread: f32,
}

impl Uniforms for LabelUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("size", UniformType::Float2),
        ("spread", UniformType::Float1),
    ];
}

/// Shows for a moment how much cash something brought.
pub struct CashLabel {
    cash: u32,
    /// Where its middle is, in blocks: x goes east, y up and z south.
    position: Vec3,
    /// In seconds.
    age: f32,
}

impl CashLabel {
    pub fn new(cash: u32, position: Vec3) -> Self {
        Self {
            cash,
            position,
            age: 0.0,
        }
    }

    /// Go on for some seconds. Returns whether the label is still there.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.age += seconds;
        self.age < RESTING_TIME + SPREADING_TIME
    }

    /// How far apart its pixels are, in pixels.
    fn spread(&self) -> f32 {
        1.0 + (self.age - RESTING_TIME).max(0.0) * SPREADING_SPEED
    }
}

struct Digit {
    texture: TextureId,
    /// In pixels.
    size: Size,
}

pub struct CashLabelPainter {
    pipeline: ShaderPipeline<LabelUniforms>,
    digits: Vec<Digit>,
    /// One pixel around the origin, to stretch over what a digit covers.
    pixel: QuadMesh,
}

impl CashLabelPainter {
    /// `font` has nothing but the digits.
    pub fn new(graphics: &mut dyn RenderingBackend, font: &Font) -> Self {
        // Without a depth test, labels are in front of everything.
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &QuadMesh::vertex_attributes(),
            PipelineParams::default(),
        );
        let height = font.character_height();
        let digits = (0..10)
            .map_while(|digit| font.character(digit))
            .map(|character| {
                let size = [character.width.into(), height.into()];
                Digit {
                    texture: new_sharp_texture(graphics, size, &font.bitmap(character)),
                    size: Size {
                        width: character.width.into(),
                        height: height.into(),
                    },
                }
            })
            .collect();
        Self {
            pipeline,
            digits,
            pixel: QuadMesh::new(graphics, &[pixel_quad()]),
        }
    }

    /// Draw a label flat around its position.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        label: &CashLabel,
    ) {
        let text = label.cash.to_string();
        let digits = text
            .bytes()
            .filter_map(|byte| self.digits.get(usize::from(byte - b'0')));
        let width: f32 = digits.clone().map(|digit| digit.size.width).sum();
        let spread = label.spread();
        let mut left = -width / 2.0;
        self.pipeline.apply(graphics);
        for Digit { texture, size } in digits {
            let middle = (left + size.width / 2.0) * spread / PIXELS_PER_BLOCK;
            let transform = Mat4::from_scale_rotation_translation(
                Vec3::new(size.width * spread, 1.0, size.height * spread),
                Quat::IDENTITY,
                label.position + Vec3::X * middle,
            );
            self.pipeline.set_uniforms(
                graphics,
                &LabelUniforms {
                    view_projection: (view_projection * transform).to_cols_array(),
                    size: [size.width, size.height],
                    spread,
                },
            );
            self.pixel.draw(graphics, &[*texture]);
            left += size.width;
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for digit in &self.digits {
            graphics.delete_texture(digit.texture);
        }
        self.pixel.delete(graphics);
        self.pipeline.delete(graphics);
    }
}
