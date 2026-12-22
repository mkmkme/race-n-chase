use glam::Mat4;
use miniquad::{
    Backend, BufferId, BufferLayout, BufferSource, BufferType, BufferUsage, Comparison, CullFace,
    FilterMode, MipmapFilterMode, Pipeline, PipelineParams, RenderingBackend, ShaderId, ShaderMeta,
    ShaderSource, TextureId, UniformBlockLayout, UniformDesc, UniformType, UniformsSource,
    VertexAttribute, VertexFormat,
};
use race_n_chase::tiles::TILE_SIDE;

use super::{
    city_mesh::{Piece, CORNERS_PER_FACE},
    tile_atlas::TileAtlas,
};

const GLSL_VERTEX: &str = include_str!("shaders/city.vert");
const GLSL_FRAGMENT: &str = include_str!("shaders/city.frag");
const MSL: &str = include_str!("shaders/city.metal");
/// The two triangles of a face.
const FACE_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

#[repr(C)]
struct Uniforms {
    view_projection: [f32; 16],
    atlas_tiles: [f32; 2],
    piece_origin: [f32; 2],
}

struct PieceBuffers {
    origin: [f32; 2],
    vertices: BufferId,
    index_count: i32,
}

/// Draws the blocks of a city.
pub struct City {
    shader: ShaderId,
    pipeline: Pipeline,
    atlas: TextureId,
    atlas_tiles: [f32; 2],
    /// Shared by the pieces, since their faces are all split the same way.
    indices: BufferId,
    pieces: Vec<PieceBuffers>,
}

impl City {
    pub fn new(graphics: &mut dyn RenderingBackend, atlas: &TileAtlas, pieces: &[Piece]) -> Self {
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
                    images: vec!["atlas".to_owned()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("view_projection", UniformType::Mat4),
                            UniformDesc::new("atlas_tiles", UniformType::Float2),
                            UniformDesc::new("piece_origin", UniformType::Float2),
                        ],
                    },
                },
            )
            .expect("Failed to compile the city shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("in_position_see_through", VertexFormat::Short4),
                VertexAttribute::new("in_uv_tile", VertexFormat::Byte4),
            ],
            shader,
            PipelineParams {
                // Miniquad ignores this on Metal, so that shader does it.
                cull_face: CullFace::Back,
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..PipelineParams::default()
            },
        );

        let [width, height] = atlas.size();
        let texture = graphics.new_texture_from_rgba8(width as u16, height as u16, atlas.pixels());
        graphics.texture_set_filter(texture, FilterMode::Nearest, MipmapFilterMode::None);

        let most_vertices = pieces
            .iter()
            .map(|piece| piece.vertices.len())
            .max()
            .unwrap_or(0);
        let indices: Vec<u16> = (0..most_vertices)
            .step_by(CORNERS_PER_FACE)
            .flat_map(|first| FACE_INDICES.map(|corner| first as u16 + corner))
            .collect();
        let indices = graphics.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );
        let pieces = pieces
            .iter()
            .map(|piece| PieceBuffers {
                origin: piece.origin,
                vertices: graphics.new_buffer(
                    BufferType::VertexBuffer,
                    BufferUsage::Immutable,
                    BufferSource::slice(&piece.vertices),
                ),
                index_count: (piece.vertices.len() / CORNERS_PER_FACE * FACE_INDICES.len()) as i32,
            })
            .collect();
        Self {
            shader,
            pipeline,
            atlas: texture,
            atlas_tiles: atlas.tiles().map(|tiles| tiles as f32),
            indices,
            pieces,
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        graphics.apply_pipeline(&self.pipeline);
        for piece in &self.pieces {
            let uniforms = Uniforms {
                view_projection: view_projection.to_cols_array(),
                atlas_tiles: self.atlas_tiles,
                piece_origin: piece.origin,
            };
            graphics.apply_uniforms(UniformsSource::table(&uniforms));
            graphics.apply_bindings_from_slice(&[piece.vertices], self.indices, &[self.atlas]);
            graphics.draw(0, piece.index_count, 1);
        }
    }

    /// Change the RGBA pixels of the tile at a column and row of the atlas.
    pub fn replace_tile(
        &self,
        graphics: &mut dyn RenderingBackend,
        position: [usize; 2],
        pixels: &[u8],
    ) {
        let [x, y] = position.map(|tiles| (tiles * TILE_SIDE) as i32);
        let side = TILE_SIDE as i32;
        graphics.texture_update_part(self.atlas, x, y, side, side, pixels);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for piece in &self.pieces {
            graphics.delete_buffer(piece.vertices);
        }
        graphics.delete_buffer(self.indices);
        graphics.delete_texture(self.atlas);
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}
