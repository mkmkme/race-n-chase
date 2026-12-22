use glam::Mat4;
use miniquad::{Comparison, PipelineParams, RenderingBackend, UniformType};

use super::quad_mesh::{Quad, QuadMesh};
use crate::{
    color::Color,
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
};

/// Lines one pixel wide along the inner edges of quads. The texture coordinates
/// of a quad have to go from 0 to 1, as for arrows.
pub const OUTLINES: Shader = Shader {
    name: "outline",
    glsl_vertex: QuadMesh::GLSL_VERTEX,
    glsl_fragment: include_str!("shaders/outlines.frag"),
    metal: include_str!("shaders/outlines.metal"),
    textures: &[],
};

/// An arrow in each quad, which points to the top of it.
pub const ARROWS: Shader = Shader {
    name: "arrow",
    glsl_vertex: QuadMesh::GLSL_VERTEX,
    glsl_fragment: include_str!("shaders/road_arrows.frag"),
    metal: include_str!("shaders/road_arrows.metal"),
    textures: &[],
};

/// Quads in a single colour.
pub const FILLS: Shader = Shader {
    name: "fill",
    glsl_vertex: QuadMesh::GLSL_VERTEX,
    glsl_fragment: include_str!("shaders/fills.frag"),
    metal: include_str!("shaders/fills.metal"),
    textures: &[],
};

#[repr(C)]
struct OverlayUniforms {
    view_projection: [f32; 16],
    color: [f32; 4],
}

impl Uniforms for OverlayUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("color", UniformType::Float4),
    ];
}

/// Draws overlays with one of the shaders above.
pub struct OverlayPainter {
    pipeline: ShaderPipeline<OverlayUniforms>,
}

impl OverlayPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, shader: &Shader) -> Self {
        let pipeline = ShaderPipeline::new(
            graphics,
            shader,
            &QuadMesh::vertex_attributes(),
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..PipelineParams::default()
            },
        );
        Self { pipeline }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        overlay: &Overlay,
    ) {
        let Some(mesh) = &overlay.mesh else {
            return;
        };
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &OverlayUniforms {
                view_projection: view_projection.to_cols_array(),
                color: overlay.color.to_array(),
            },
        );
        mesh.draw(graphics, &[]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pipeline.delete(graphics);
    }
}

/// Shapes over the city that can be switched on and off. Miniquad stores every
/// buffer 30 times, so they are only on the graphics card while they show.
pub struct Overlay {
    quads: Vec<Quad>,
    color: Color,
    mesh: Option<QuadMesh>,
}

impl Overlay {
    pub fn hidden(quads: Vec<Quad>, color: Color) -> Self {
        Self {
            quads,
            color,
            mesh: None,
        }
    }

    pub fn shown(graphics: &mut dyn RenderingBackend, quads: Vec<Quad>, color: Color) -> Self {
        let mut overlay = Self::hidden(quads, color);
        overlay.toggle(graphics);
        overlay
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
