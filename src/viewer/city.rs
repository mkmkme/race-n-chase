use glam::Mat4;
use miniquad::{
    Comparison, CullFace, FilterMode, MipmapFilterMode, PipelineParams, RenderingBackend,
    TextureId, UniformType, VertexAttribute, VertexFormat,
};
use race_n_chase::tiles::TILE_SIDE;

use super::{city_mesh::Piece, tile_atlas::TileAtlas};
use crate::{
    quad_buffers::{QuadIndices, QuadVertices, CORNERS_PER_QUAD},
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
};

const SHADER: Shader = Shader {
    name: "city",
    glsl_vertex: include_str!("shaders/city.vert"),
    glsl_fragment: include_str!("shaders/city.frag"),
    metal: include_str!("shaders/city.metal"),
    textures: &["atlas"],
};

#[repr(C)]
struct CityUniforms {
    view_projection: [f32; 16],
    atlas_tiles: [f32; 2],
    piece_origin: [f32; 2],
}

impl Uniforms for CityUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("atlas_tiles", UniformType::Float2),
        ("piece_origin", UniformType::Float2),
    ];
}

struct PieceBuffers {
    origin: [f32; 2],
    faces: QuadVertices,
}

/// Draws the blocks of a city.
pub struct City {
    pipeline: ShaderPipeline<CityUniforms>,
    atlas: TextureId,
    atlas_tiles: [f32; 2],
    indices: QuadIndices,
    pieces: Vec<PieceBuffers>,
}

impl City {
    pub fn new(graphics: &mut dyn RenderingBackend, atlas: &TileAtlas, pieces: &[Piece]) -> Self {
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &[
                VertexAttribute::new("in_position_see_through", VertexFormat::Short4),
                VertexAttribute::new("in_uv_tile", VertexFormat::Byte4),
            ],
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

        let most_faces = pieces
            .iter()
            .map(|piece| piece.vertices.len() / CORNERS_PER_QUAD)
            .max()
            .unwrap_or(0);
        let indices = QuadIndices::new(graphics, most_faces);
        let pieces = pieces
            .iter()
            .map(|piece| PieceBuffers {
                origin: piece.origin,
                faces: QuadVertices::new(graphics, &piece.vertices),
            })
            .collect();
        Self {
            pipeline,
            atlas: texture,
            atlas_tiles: atlas.tiles().map(|tiles| tiles as f32),
            indices,
            pieces,
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        self.pipeline.apply(graphics);
        for piece in &self.pieces {
            let uniforms = CityUniforms {
                view_projection: view_projection.to_cols_array(),
                atlas_tiles: self.atlas_tiles,
                piece_origin: piece.origin,
            };
            self.pipeline.set_uniforms(graphics, &uniforms);
            piece.faces.draw(graphics, &self.indices, &[self.atlas]);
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
            piece.faces.delete(graphics);
        }
        self.indices.delete(graphics);
        graphics.delete_texture(self.atlas);
        self.pipeline.delete(graphics);
    }
}
