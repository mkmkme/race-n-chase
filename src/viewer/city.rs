use glam::{Mat4, Vec3};
use miniquad::{
    Comparison, CullFace, PipelineParams, RenderingBackend, TextureId, UniformType,
    VertexAttribute, VertexFormat,
};
use race_n_chase::style::{TileBitmap, COLORS_PER_PALETTE};

use super::{
    camera::Sight,
    city_mesh::Piece,
    tile_atlas::{palette_index, TileAtlas, TEXELS_PER_TILE},
};
use crate::{
    quad_buffers::{QuadIndices, QuadVertices, CORNERS_PER_QUAD},
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    texture::new_sharp_texture,
};

const SHADER: Shader = Shader {
    name: "city",
    glsl_vertex: include_str!("shaders/city.vert"),
    glsl_fragment: include_str!("shaders/city.frag"),
    metal: include_str!("shaders/city.metal"),
    textures: &["atlas", "palettes"],
};
const EDGE_SHADER: Shader = Shader {
    name: "city edge",
    glsl_vertex: include_str!("shaders/city_edges.vert"),
    glsl_fragment: include_str!("shaders/city_edges.frag"),
    metal: include_str!("shaders/city_edges.metal"),
    textures: &[],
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

#[repr(C)]
struct EdgeUniforms {
    view_projection: [f32; 16],
    piece_origin: [f32; 2],
}

impl Uniforms for EdgeUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("piece_origin", UniformType::Float2),
    ];
}

struct PieceBuffers {
    origin: [f32; 2],
    faces: QuadVertices,
}

impl PieceBuffers {
    fn is_visible(&self, sight: &Sight) -> bool {
        let [x, z] = self.origin;
        sight.reaches(Vec3::new(x, 0.0, z) + Piece::HALF_SIZE, Piece::HALF_SIZE)
    }
}

/// Draws the blocks of a city.
pub struct City {
    pub shows_tiles: bool,
    pub shows_edges: bool,
    pipeline: ShaderPipeline<CityUniforms>,
    edge_pipeline: ShaderPipeline<EdgeUniforms>,
    atlas: TextureId,
    palettes: TextureId,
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
                VertexAttribute::new("in_position_flags", VertexFormat::Short4),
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

        let edge_pipeline = ShaderPipeline::new(
            graphics,
            &EDGE_SHADER,
            &[
                VertexAttribute::new("in_position_flags", VertexFormat::Short4),
                VertexAttribute::new("in_uv_tile", VertexFormat::Byte4),
            ],
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..PipelineParams::default()
            },
        );

        let texture = new_sharp_texture(graphics, atlas.size(), atlas.pixels());
        let palettes = new_sharp_texture(
            graphics,
            [COLORS_PER_PALETTE, atlas.palettes().len()],
            atlas.palettes().as_flattened().as_flattened(),
        );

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
            shows_tiles: true,
            shows_edges: false,
            pipeline,
            edge_pipeline,
            atlas: texture,
            palettes,
            atlas_tiles: atlas.tiles().map(|tiles| tiles as f32),
            indices,
            pieces,
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        if self.shows_tiles {
            self.draw_tiles(graphics, view_projection);
        }
        if self.shows_edges {
            self.draw_edges(graphics, view_projection);
        }
    }

    fn visible_pieces(&self, view_projection: Mat4) -> impl Iterator<Item = &PieceBuffers> {
        let sight = Sight::new(view_projection);
        self.pieces
            .iter()
            .filter(move |piece| piece.is_visible(&sight))
    }

    fn draw_tiles(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        self.pipeline.apply(graphics);
        for piece in self.visible_pieces(view_projection) {
            let uniforms = CityUniforms {
                view_projection: view_projection.to_cols_array(),
                atlas_tiles: self.atlas_tiles,
                piece_origin: piece.origin,
            };
            self.pipeline.set_uniforms(graphics, &uniforms);
            piece
                .faces
                .draw(graphics, &self.indices, &[self.atlas, self.palettes]);
        }
    }

    fn draw_edges(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        self.edge_pipeline.apply(graphics);
        for piece in self.visible_pieces(view_projection) {
            let uniforms = EdgeUniforms {
                view_projection: view_projection.to_cols_array(),
                piece_origin: piece.origin,
            };
            self.edge_pipeline.set_uniforms(graphics, &uniforms);
            piece.faces.draw(graphics, &self.indices, &[]);
        }
    }

    /// Change the tile at a column and row of the atlas.
    pub fn replace_tile(
        &self,
        graphics: &mut dyn RenderingBackend,
        position: [usize; 2],
        bitmap: &TileBitmap,
    ) {
        let [width, height] = TEXELS_PER_TILE.map(|texels| texels as i32);
        let [column, row] = position.map(|tiles| tiles as i32);
        graphics.texture_update_part(
            self.atlas,
            column * width,
            row * height,
            width,
            height,
            &bitmap.pixels,
        );
        graphics.texture_update_part(
            self.palettes,
            0,
            palette_index(position) as i32,
            COLORS_PER_PALETTE as i32,
            1,
            bitmap.palette.as_flattened(),
        );
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for piece in &self.pieces {
            piece.faces.delete(graphics);
        }
        self.indices.delete(graphics);
        graphics.delete_texture(self.palettes);
        graphics.delete_texture(self.atlas);
        self.edge_pipeline.delete(graphics);
        self.pipeline.delete(graphics);
    }
}
