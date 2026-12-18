use miniquad::{
    Backend, BlendFactor, BlendState, BlendValue, BufferId, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, Pipeline, PipelineParams, RenderingBackend, ShaderId, ShaderMeta,
    ShaderSource, TextureId, UniformBlockLayout, UniformDesc, UniformType, UniformsSource,
    VertexAttribute, VertexFormat,
};

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];
const GLSL_VERTEX: &str = include_str!("../shaders/font.vert");
const GLSL_FRAGMENT: &str = include_str!("../shaders/font.frag");
const MSL: &str = include_str!("../shaders/font.metal");

#[repr(C)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
}

pub struct TexturedQuad {
    shader: ShaderId,
    pipeline: Pipeline,
    vertices: BufferId,
    indices: BufferId,
}

impl TexturedQuad {
    pub fn new(graphics: &mut dyn RenderingBackend) -> Self {
        let source = match graphics.info().backend {
            Backend::OpenGl => ShaderSource::Glsl {
                vertex: GLSL_VERTEX,
                fragment: GLSL_FRAGMENT,
            },
            Backend::Metal => ShaderSource::Msl { program: MSL },
        };
        let shader = graphics
            .new_shader(
                source,
                ShaderMeta {
                    images: vec!["glyph".to_owned()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("rect", UniformType::Float4)],
                    },
                },
            )
            .expect("Failed to compile the textured quad shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("in_position", VertexFormat::Float2),
                VertexAttribute::new("in_uv", VertexFormat::Float2),
            ],
            shader,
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
            shader,
            pipeline,
            vertices,
            indices,
        }
    }

    pub fn apply_pipeline(&self, graphics: &mut dyn RenderingBackend) {
        graphics.apply_pipeline(&self.pipeline);
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        texture: TextureId,
        [viewport_width, viewport_height]: [f32; 2],
        [x, y, width, height]: [f32; 4],
    ) {
        let rect = [
            2.0 * x / viewport_width - 1.0,
            2.0 * y / viewport_height - 1.0,
            2.0 * width / viewport_width,
            2.0 * height / viewport_height,
        ];
        graphics.apply_bindings_from_slice(&[self.vertices], self.indices, &[texture]);
        graphics.apply_uniforms(UniformsSource::table(&rect));
        graphics.draw(0, QUAD_INDICES.len() as i32, 1);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.vertices);
        graphics.delete_buffer(self.indices);
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}
