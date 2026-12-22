use miniquad::{
    Backend, BlendFactor, BlendState, BlendValue, BufferId, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, Pipeline, PipelineParams, RenderingBackend, ShaderId, ShaderMeta,
    ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
};

const GLSL_VERTEX: &str = include_str!("shaders/line.vert");
const GLSL_FRAGMENT: &str = include_str!("shaders/line.frag");
const MSL: &str = include_str!("shaders/line.metal");

/// Miniquad's Metal backend always draws triangles, so lines are thin quads.
const QUAD: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

#[repr(C)]
struct Uniforms {
    rect: [f32; 4],
    color: [f32; 4],
}

pub struct Lines {
    shader: ShaderId,
    pipeline: Pipeline,
    vertices: BufferId,
    indices: BufferId,
}

impl Lines {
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
                    images: vec![],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("rect", UniformType::Float4),
                            UniformDesc::new("color", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("Failed to compile the line shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &[VertexAttribute::new("in_position", VertexFormat::Float2)],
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
            shader,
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
        graphics.apply_pipeline(&self.pipeline);
        graphics.apply_bindings_from_slice(&[self.vertices], self.indices, &[]);
        let uniforms = Uniforms {
            rect: rect.to_clip_space(viewport),
            color: color.to_array(),
        };
        graphics.apply_uniforms(UniformsSource::table(&uniforms));
        graphics.draw(0, QUAD_INDICES.len() as i32, 1);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.vertices);
        graphics.delete_buffer(self.indices);
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}
