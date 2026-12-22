use glam::{Quat, Vec3};
use miniquad::{RenderingBackend, TextureId, VertexAttribute, VertexFormat};
use race_n_chase::map::MapObject;

use crate::{
    geometry::{Rect, Size},
    quad_buffers::{QuadIndices, QuadVertices, CORNERS_PER_QUAD},
};

pub const PIXELS_PER_BLOCK: f32 = MapObject::PIXELS_PER_BLOCK as f32;

#[repr(C)]
pub struct Vertex {
    /// In blocks: x goes east, y up and z south.
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// The corners of a quad, counterclockwise as seen from its front.
pub type Quad = [Vertex; CORNERS_PER_QUAD];

/// A quad that lies flat around `center`, turned by `rotation`. `size` is in
/// pixels; `uv` is what the texture coordinates of the quad cover.
pub fn flat_quad(center: Vec3, rotation: Quat, size: Size, uv: Rect) -> Quad {
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|[right, down]| {
        let from_center = Vec3::new((right - 0.5) * size.width, 0.0, (down - 0.5) * size.height)
            / PIXELS_PER_BLOCK;
        Vertex {
            position: (center + rotation * from_center).to_array(),
            uv: [uv.x + right * uv.width, uv.y + down * uv.height],
        }
    })
}

/// A flat quad of one pixel around the origin, for a matrix to put anywhere in any
/// size. Its texture coordinates go from 0 to 1.
pub fn pixel_quad() -> Quad {
    let size = Size {
        width: 1.0,
        height: 1.0,
    };
    let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
    flat_quad(Vec3::ZERO, Quat::IDENTITY, size, uv)
}

/// Quads on the graphics card. They are plain vertices because Miniquad cannot
/// draw instances on Apple silicon: it passes Metal's `baseInstance` in 32 bits
/// where 64 are read, so that the instances start anywhere.
pub struct QuadMesh {
    indices: QuadIndices,
    /// As many quads in each as the indices can reach.
    batches: Vec<QuadVertices>,
}

impl QuadMesh {
    /// The vertex shader of a pipeline that draws quads. It passes on `uv` and
    /// needs `view_projection`.
    pub const GLSL_VERTEX: &'static str = include_str!("shaders/quad_mesh.vert");

    pub fn new(graphics: &mut dyn RenderingBackend, quads: &[Quad]) -> Self {
        let indices = QuadIndices::new(graphics, quads.len().min(QuadIndices::MOST_QUADS));
        let batches = quads
            .chunks(QuadIndices::MOST_QUADS)
            .map(|quads| QuadVertices::new(graphics, quads.as_flattened()))
            .collect();
        Self { indices, batches }
    }

    /// The attributes of a pipeline that draws quads.
    pub fn vertex_attributes() -> [VertexAttribute; 2] {
        [
            VertexAttribute::new("in_position", VertexFormat::Float3),
            VertexAttribute::new("in_uv", VertexFormat::Float2),
        ]
    }

    /// Draw the quads with the pipeline and uniforms that are applied.
    pub fn draw(&self, graphics: &mut dyn RenderingBackend, textures: &[TextureId]) {
        for batch in &self.batches {
            batch.draw(graphics, &self.indices, textures);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for batch in &self.batches {
            batch.delete(graphics);
        }
        self.indices.delete(graphics);
    }
}
