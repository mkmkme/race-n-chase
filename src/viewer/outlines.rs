use glam::Mat4;
use miniquad::{
    Backend, BufferLayout, Comparison, Pipeline, PipelineParams, RenderingBackend, ShaderId,
    ShaderMeta, ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource,
};

use super::quad_mesh::{Quad, QuadMesh};
use crate::color::Color;

const GLSL_VERTEX: &str = include_str!("shaders/outlines.vert");
const GLSL_FRAGMENT: &str = include_str!("shaders/outlines.frag");
const MSL: &str = include_str!("shaders/outlines.metal");

#[repr(C)]
struct Uniforms {
    view_projection: [f32; 16],
    color: [f32; 4],
}

/// Draws lines one pixel wide along the inner edges of quads. The texture
/// coordinates of a quad have to go from 0 to 1.
pub struct OutlinePainter {
    shader: ShaderId,
    pipeline: Pipeline,
}

impl OutlinePainter {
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
                            UniformDesc::new("view_projection", UniformType::Mat4),
                            UniformDesc::new("color", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("Failed to compile the outline shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &QuadMesh::vertex_attributes(),
            shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..PipelineParams::default()
            },
        );
        Self { shader, pipeline }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        outlines: &Outlines,
    ) {
        let Some(mesh) = &outlines.mesh else {
            return;
        };
        graphics.apply_pipeline(&self.pipeline);
        graphics.apply_uniforms(UniformsSource::table(&Uniforms {
            view_projection: view_projection.to_cols_array(),
            color: outlines.color.to_array(),
        }));
        mesh.draw(graphics, &[]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}

/// Outlines that can be switched on and off. Miniquad stores every buffer 30
/// times, so they are only on the graphics card while they show.
pub struct Outlines {
    quads: Vec<Quad>,
    color: Color,
    mesh: Option<QuadMesh>,
}

impl Outlines {
    pub fn hidden(quads: Vec<Quad>, color: Color) -> Self {
        Self {
            quads,
            color,
            mesh: None,
        }
    }

    pub fn toggle(&mut self, graphics: &mut dyn RenderingBackend) {
        match self.mesh.take() {
            Some(mesh) => mesh.delete(graphics),
            None => self.mesh = Some(QuadMesh::new(graphics, &self.quads)),
        }
    }

    pub fn delete(&mut self, graphics: &mut dyn RenderingBackend) {
        if let Some(mesh) = self.mesh.take() {
            mesh.delete(graphics);
        }
    }
}
