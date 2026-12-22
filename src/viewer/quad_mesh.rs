use miniquad::{
    BufferId, BufferSource, BufferType, BufferUsage, RenderingBackend, TextureId, VertexAttribute,
    VertexFormat,
};

/// The two triangles of a quad.
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];
const CORNERS_PER_QUAD: usize = 4;
/// How many quads 16-bit indices can reach.
const QUADS_PER_BATCH: usize = (u16::MAX as usize + 1) / CORNERS_PER_QUAD;

#[repr(C)]
pub struct Vertex {
    /// In blocks: x goes east, y up and z south.
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// The corners of a quad, counterclockwise as seen from its front.
pub type Quad = [Vertex; CORNERS_PER_QUAD];

struct Batch {
    vertices: BufferId,
    index_count: i32,
}

/// Quads on the graphics card. They are plain vertices because Miniquad cannot
/// draw instances on Apple silicon: it passes Metal's `baseInstance` in 32 bits
/// where 64 are read, so that the instances start anywhere.
pub struct QuadMesh {
    /// Shared by the batches, since quads are all split the same way.
    indices: BufferId,
    batches: Vec<Batch>,
}

impl QuadMesh {
    pub fn new(graphics: &mut dyn RenderingBackend, quads: &[Quad]) -> Self {
        let most_vertices = quads.len().min(QUADS_PER_BATCH) * CORNERS_PER_QUAD;
        let indices: Vec<u16> = (0..most_vertices)
            .step_by(CORNERS_PER_QUAD)
            .flat_map(|first| QUAD_INDICES.map(|corner| first as u16 + corner))
            .collect();
        let indices = graphics.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );
        let batches = quads
            .chunks(QUADS_PER_BATCH)
            .map(|quads| Batch {
                vertices: graphics.new_buffer(
                    BufferType::VertexBuffer,
                    BufferUsage::Immutable,
                    BufferSource::slice(quads.as_flattened()),
                ),
                index_count: (quads.len() * QUAD_INDICES.len()) as i32,
            })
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
            graphics.apply_bindings_from_slice(&[batch.vertices], self.indices, textures);
            graphics.draw(0, batch.index_count, 1);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for batch in &self.batches {
            graphics.delete_buffer(batch.vertices);
        }
        graphics.delete_buffer(self.indices);
    }
}
