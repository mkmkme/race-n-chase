use glam::{Mat4, Quat, Vec3};
use miniquad::{Comparison, CullFace, PipelineParams, RenderingBackend, TextureId, UniformType};
use race_n_chase::style::COLORS_PER_PALETTE;

use super::{
    pedestrian::{Pedestrian, PedestrianSprites},
    quad_mesh::{flat_quad, QuadMesh},
    sprite_atlas::AtlasSprite,
};
use crate::{
    geometry::{Rect, Size},
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    texture::new_sharp_texture,
};

const SHADER: Shader = Shader {
    name: "pedestrian",
    glsl_vertex: include_str!("shaders/objects.vert"),
    glsl_fragment: include_str!("shaders/pedestrians.frag"),
    metal: include_str!("shaders/pedestrians.metal"),
    textures: &["atlas", "palettes"],
};

#[repr(C)]
struct PedestrianUniforms {
    view_projection: [f32; 16],
    /// The left and top edge, the width and the height.
    atlas_area: [f32; 4],
    palette_row: f32,
}

impl Uniforms for PedestrianUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("atlas_area", UniformType::Float4),
        ("palette_row", UniformType::Float1),
    ];
}

/// Draws pedestrians. Their atlas has colour indices, and a second texture the
/// palette of each outfit in a row of its own.
pub struct PedestrianPainter {
    pipeline: ShaderPipeline<PedestrianUniforms>,
    atlas: TextureId,
    palettes: TextureId,
    outfit_count: usize,
    /// What [`Pedestrian::sprite`] chooses from.
    sprites: Vec<AtlasSprite>,
    /// A quad of one pixel around the origin.
    pixel: QuadMesh,
}

impl PedestrianPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: PedestrianSprites) -> Self {
        let PedestrianSprites {
            atlas,
            sprites,
            outfits,
        } = sprites;
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &QuadMesh::vertex_attributes(),
            PipelineParams {
                // Miniquad ignores this on Metal, so that shader does it.
                cull_face: CullFace::Back,
                depth_test: Comparison::Less,
                depth_write: true,
                ..PipelineParams::default()
            },
        );
        let size = Size {
            width: 1.0,
            height: 1.0,
        };
        let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
        let pixel = flat_quad(Vec3::ZERO, Quat::IDENTITY, size, uv);
        Self {
            pipeline,
            atlas: new_sharp_texture(graphics, atlas.size(), atlas.pixels()),
            palettes: new_sharp_texture(
                graphics,
                [COLORS_PER_PALETTE, outfits.len()],
                outfits.as_flattened().as_flattened(),
            ),
            outfit_count: outfits.len(),
            sprites,
            pixel: QuadMesh::new(graphics, &[pixel]),
        }
    }

    pub fn outfit_count(&self) -> usize {
        self.outfit_count
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        pedestrian: &Pedestrian,
    ) {
        let Some(sprite) = self.sprites.get(pedestrian.sprite()) else {
            return;
        };
        let transform = pedestrian.transform(sprite.size);
        let Rect {
            x,
            y,
            width,
            height,
        } = sprite.area;
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &PedestrianUniforms {
                view_projection: (view_projection * transform).to_cols_array(),
                atlas_area: [x, y, width, height],
                palette_row: (pedestrian.outfit as f32 + 0.5) / self.outfit_count as f32,
            },
        );
        self.pixel.draw(graphics, &[self.atlas, self.palettes]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pixel.delete(graphics);
        graphics.delete_texture(self.atlas);
        graphics.delete_texture(self.palettes);
        self.pipeline.delete(graphics);
    }
}
