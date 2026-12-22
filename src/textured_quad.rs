use crate::{
    geometry::{Rect, Size},
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
};
use miniquad::{
    BlendFactor, BlendState, BlendValue, BufferId, BufferSource, BufferType, BufferUsage, Equation,
    PipelineParams, RenderingBackend, TextureId, UniformType, VertexAttribute, VertexFormat,
};

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];
const SHADER: Shader = Shader {
    name: "textured quad",
    glsl_vertex: include_str!("shaders/textured_quad.vert"),
    glsl_fragment: include_str!("shaders/textured_quad.frag"),
    metal: include_str!("shaders/textured_quad.metal"),
    textures: &["quad_texture"],
};

#[repr(C)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
}

#[repr(C)]
struct TexturedQuadUniforms {
    rect: [f32; 4],
}

impl Uniforms for TexturedQuadUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[("rect", UniformType::Float4)];
}

pub struct TexturedQuad {
    pipeline: ShaderPipeline<TexturedQuadUniforms>,
    vertices: BufferId,
    indices: BufferId,
}

impl TexturedQuad {
    pub fn new(graphics: &mut dyn RenderingBackend) -> Self {
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &[
                VertexAttribute::new("in_position", VertexFormat::Float2),
                VertexAttribute::new("in_uv", VertexFormat::Float2),
            ],
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..PipelineParams::default()
            },
        );
        let quad = [
            Vertex {
                position: [0.0, 1.0],
                uv: [0.0, 0.0],
            },
            Vertex {
                position: [0.0, 0.0],
                uv: [0.0, 1.0],
            },
            Vertex {
                position: [1.0, 0.0],
                uv: [1.0, 1.0],
            },
            Vertex {
                position: [1.0, 1.0],
                uv: [1.0, 0.0],
            },
        ];
        let vertices = graphics.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&quad),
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

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        texture: TextureId,
        viewport: Size,
        rect: Rect,
    ) {
        let rect = rect.to_clip_space(viewport);
        self.pipeline.apply(graphics);
        graphics.apply_bindings_from_slice(&[self.vertices], self.indices, &[texture]);
        self.pipeline
            .set_uniforms(graphics, &TexturedQuadUniforms { rect });
        graphics.draw(0, QUAD_INDICES.len() as i32, 1);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.vertices);
        graphics.delete_buffer(self.indices);
        self.pipeline.delete(graphics);
    }
}
