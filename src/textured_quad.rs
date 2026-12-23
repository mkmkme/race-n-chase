use crate::{
    geometry::{Rect, Size},
    quad_buffers::{QuadIndices, QuadVertices},
    shader_pipeline::{alpha_blending, Shader, ShaderPipeline, Uniforms},
};
use miniquad::{
    PipelineParams, RenderingBackend, TextureId, UniformType, VertexAttribute, VertexFormat,
};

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
    /// The left and top edge, the width and the height.
    part: [f32; 4],
}

impl Uniforms for TexturedQuadUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] =
        &[("rect", UniformType::Float4), ("part", UniformType::Float4)];
}

pub struct TexturedQuad {
    pipeline: ShaderPipeline<TexturedQuadUniforms>,
    vertices: QuadVertices,
    indices: QuadIndices,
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
                color_blend: Some(alpha_blending()),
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
        let vertices = QuadVertices::new(graphics, &quad);
        let indices = QuadIndices::new(graphics, 1);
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
        let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
        self.draw_part(graphics, texture, viewport, rect, whole);
    }

    /// Draw a part of a texture. `part` is measured from its top-left corner, and the
    /// whole texture is 1 wide and high.
    pub fn draw_part(
        &self,
        graphics: &mut dyn RenderingBackend,
        texture: TextureId,
        viewport: Size,
        rect: Rect,
        part: Rect,
    ) {
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &TexturedQuadUniforms {
                rect: rect.to_clip_space(viewport),
                part: [part.x, part.y, part.width, part.height],
            },
        );
        self.vertices.draw(graphics, &self.indices, &[texture]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.vertices.delete(graphics);
        self.indices.delete(graphics);
        self.pipeline.delete(graphics);
    }
}
