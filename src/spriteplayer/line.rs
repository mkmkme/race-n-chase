use miniquad::{
    BlendFactor, BlendState, BlendValue, BufferId, BufferSource, BufferType, BufferUsage, Equation,
    PipelineParams, RenderingBackend, UniformType, VertexAttribute, VertexFormat,
};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
};

const SHADER: Shader = Shader {
    name: "line",
    glsl_vertex: include_str!("shaders/line.vert"),
    glsl_fragment: include_str!("shaders/line.frag"),
    metal: include_str!("shaders/line.metal"),
    textures: &[],
};

/// Miniquad's Metal backend always draws triangles, so lines are thin quads.
const QUAD: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

#[repr(C)]
struct LineUniforms {
    rect: [f32; 4],
    color: [f32; 4],
}

impl Uniforms for LineUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("rect", UniformType::Float4),
        ("color", UniformType::Float4),
    ];
}

pub struct Lines {
    pipeline: ShaderPipeline<LineUniforms>,
    vertices: BufferId,
    indices: BufferId,
}

impl Lines {
    pub fn new(graphics: &mut dyn RenderingBackend) -> Self {
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &[VertexAttribute::new("in_position", VertexFormat::Float2)],
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..PipelineParams::default()
            },
        );
        let vertices = graphics.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&QUAD),
        );
        let indices = graphics.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&QUAD_INDICES),
        );
        Self {
            pipeline,
            vertices,
            indices,
        }
    }

    /// Outlines `rect` with a line one point wide, centered on its edges.
    pub fn draw_rect(
        &self,
        graphics: &mut dyn RenderingBackend,
        viewport: Size,
        Rect {
            x,
            y,
            width,
            height,
        }: Rect,
        color: Color,
    ) {
        for edge in [
            Rect::new(x - 0.5, y - 0.5, width + 1.0, 1.0),
            Rect::new(x - 0.5, y + height - 0.5, width + 1.0, 1.0),
            Rect::new(x - 0.5, y - 0.5, 1.0, height + 1.0),
            Rect::new(x + width - 0.5, y - 0.5, 1.0, height + 1.0),
        ] {
            self.fill_rect(graphics, viewport, edge, color);
        }
    }

    /// Draws a point one point wide, as `GL_POINTS` does at its default size.
    pub fn draw_point(
        &self,
        graphics: &mut dyn RenderingBackend,
        viewport: Size,
        Point { x, y }: Point,
        color: Color,
    ) {
        self.fill_rect(
            graphics,
            viewport,
            Rect::new(x - 0.5, y - 0.5, 1.0, 1.0),
            color,
        );
    }

    pub fn fill_rect(
        &self,
        graphics: &mut dyn RenderingBackend,
        viewport: Size,
        rect: Rect,
        color: Color,
    ) {
        self.pipeline.apply(graphics);
        graphics.apply_bindings_from_slice(&[self.vertices], self.indices, &[]);
        let uniforms = LineUniforms {
            rect: rect.to_clip_space(viewport),
            color: color.to_array(),
        };
        self.pipeline.set_uniforms(graphics, &uniforms);
        graphics.draw(0, QUAD_INDICES.len() as i32, 1);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.vertices);
        graphics.delete_buffer(self.indices);
        self.pipeline.delete(graphics);
    }
}
