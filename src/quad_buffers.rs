use miniquad::{BufferId, BufferSource, BufferType, BufferUsage, RenderingBackend, TextureId};

pub const CORNERS_PER_QUAD: usize = 4;
/// The two triangles of a quad.
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

/// A buffer that stays as it is. Miniquad's Metal backend keeps 30 copies of every
/// buffer. It fills all of them if it gets the contents right away, but only one if
/// they come later, and those that are never written take no memory.
fn new_static_buffer<T>(
    graphics: &mut dyn RenderingBackend,
    buffer_type: BufferType,
    contents: &[T],
) -> BufferId {
    let buffer = graphics.new_buffer(
        buffer_type,
        BufferUsage::Immutable,
        BufferSource::empty::<T>(contents.len()),
    );
    graphics.buffer_update(buffer, BufferSource::slice(contents));
    buffer
}

/// How quads are split into triangles. This is the same for all of them, so
/// several [`QuadVertices`] can share it.
pub struct QuadIndices(BufferId);

impl QuadIndices {
    /// How many quads 16-bit indices can reach. Miniquad's Metal backend has no
    /// larger ones.
    pub const MOST_QUADS: usize = (u16::MAX as usize + 1) / CORNERS_PER_QUAD;

    /// Indices for up to `quads` quads, at most [`Self::MOST_QUADS`].
    pub fn new(graphics: &mut dyn RenderingBackend, quads: usize) -> Self {
        let indices: Vec<u16> = (0..quads)
            .flat_map(|quad| QUAD_INDICES.map(|corner| (quad * CORNERS_PER_QUAD) as u16 + corner))
            .collect();
        Self(new_static_buffer(
            graphics,
            BufferType::IndexBuffer,
            &indices,
        ))
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.0);
    }
}

/// The corners of quads on the graphics card.
pub struct QuadVertices {
    buffer: BufferId,
    index_count: i32,
}

impl QuadVertices {
    /// Takes the corners of each quad in turn, going around it.
    pub fn new<V>(graphics: &mut dyn RenderingBackend, corners: &[V]) -> Self {
        Self {
            buffer: new_static_buffer(graphics, BufferType::VertexBuffer, corners),
            index_count: (corners.len() / CORNERS_PER_QUAD * QUAD_INDICES.len()) as i32,
        }
    }

    /// Draw the quads with the pipeline and uniforms that are applied.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        indices: &QuadIndices,
        textures: &[TextureId],
    ) {
        graphics.apply_bindings_from_slice(&[self.buffer], indices.0, textures);
        graphics.draw(0, self.index_count, 1);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_buffer(self.buffer);
    }
}
