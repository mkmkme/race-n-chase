use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};
use miniquad::{Comparison, CullFace, PipelineParams, RenderingBackend, TextureId, UniformType};
use race_n_chase::style::{Palette, SpriteType, Style, StyleError, COLORS_PER_PALETTE};

use super::{
    quad_mesh::{pixel_quad, QuadMesh},
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::{
    geometry::Rect,
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    sprite_cache::SpriteIdentifier,
    texture::new_sharp_texture,
};

const SHADER: Shader = Shader {
    name: "sprite",
    glsl_vertex: include_str!("shaders/objects.vert"),
    glsl_fragment: include_str!("shaders/pedestrians.frag"),
    metal: include_str!("shaders/pedestrians.metal"),
    textures: &["atlas", "palettes"],
};

#[repr(C)]
struct SpriteUniforms {
    view_projection: [f32; 16],
    /// The left and top edge, the width and the height.
    atlas_area: [f32; 4],
    palette_row: f32,
}

impl Uniforms for SpriteUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("atlas_area", UniformType::Float4),
        ("palette_row", UniformType::Float1),
    ];
}

/// Sprites to draw one by one, unlike those that lie in the same place forever.
pub struct SpriteSet {
    /// The colour indices of the sprites.
    atlas: SpriteAtlas,
    sprites: Vec<PaintedSprite>,
    palettes: Vec<Palette>,
}

#[derive(Clone, Copy)]
struct PaintedSprite {
    sprite: AtlasSprite,
    /// Which of the palettes it has.
    palette: usize,
}

impl SpriteSet {
    pub fn new(
        style: &Style,
        ids: impl Iterator<Item = SpriteIdentifier> + Clone,
    ) -> Result<Self, StyleError> {
        // Sprites that only differ in their colours share a picture.
        let pictures = ids.clone().map(SpriteIdentifier::without_remap);
        let atlas = SpriteAtlas::of_indices(style, pictures)?;
        let mut palettes = Vec::new();
        let mut numbers = HashMap::new();
        let mut sprites = Vec::new();
        for id in ids {
            let palette = style.sprite_palette(usize::from(id.index), id.remap)?;
            let palette = *numbers.entry(palette).or_insert_with(|| {
                palettes.push(palette);
                palettes.len() - 1
            });
            if let Some(sprite) = atlas.get(id.without_remap()) {
                sprites.push(PaintedSprite { sprite, palette });
            }
        }
        // A texture cannot be empty, even if there are no sprites.
        if palettes.is_empty() {
            palettes.push([[0; 4]; COLORS_PER_PALETTE]);
        }
        Ok(Self {
            atlas,
            sprites,
            palettes,
        })
    }

    /// `numbers` are those of the sprites among the ones of their type.
    pub fn numbered(
        style: &Style,
        sprite_type: SpriteType,
        numbers: impl Iterator<Item = u16> + Clone,
    ) -> Result<Self, StyleError> {
        let ids = numbers.map(|number| {
            SpriteIdentifier::base(style.sprite_numbers.reindex(number, sprite_type))
        });
        Self::new(style, ids)
    }

    /// The same sprites with other palettes. They have the first one unless they are
    /// drawn with another.
    pub fn with_palettes(mut self, palettes: Vec<Palette>) -> Self {
        for painted in &mut self.sprites {
            painted.palette = 0;
        }
        Self { palettes, ..self }
    }

    pub fn sprites(&self) -> impl Iterator<Item = AtlasSprite> + '_ {
        self.sprites.iter().map(|painted| painted.sprite)
    }
}

/// Draws the sprites of a [`SpriteSet`] anywhere. A second texture has a row for each
/// palette.
pub struct SpritePainter {
    pipeline: ShaderPipeline<SpriteUniforms>,
    atlas: TextureId,
    palettes: TextureId,
    palette_count: usize,
    sprites: Vec<PaintedSprite>,
    /// One pixel around the origin, to stretch over what a sprite covers.
    pixel: QuadMesh,
}

impl SpritePainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        let SpriteSet {
            atlas,
            sprites,
            palettes,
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
        Self {
            pipeline,
            atlas: new_sharp_texture(graphics, atlas.size(), atlas.pixels()),
            palettes: new_sharp_texture(
                graphics,
                [COLORS_PER_PALETTE, palettes.len()],
                palettes.as_flattened().as_flattened(),
            ),
            palette_count: palettes.len(),
            sprites,
            pixel: QuadMesh::new(graphics, &[pixel_quad()]),
        }
    }

    pub fn palette_count(&self) -> usize {
        self.palette_count
    }

    /// Draw a sprite flat around `position`. `index` counts the sprites in the
    /// order that they were loaded in.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        index: usize,
        position: Vec3,
        rotation: Quat,
    ) {
        if let Some(&painted) = self.sprites.get(index) {
            self.draw_painted(graphics, view_projection, painted, position, rotation);
        }
    }

    /// Draw a sprite like [`Self::draw`], but with another of the palettes.
    pub fn draw_with_palette(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        index: usize,
        palette: usize,
        position: Vec3,
        rotation: Quat,
    ) {
        if let Some(&painted) = self.sprites.get(index) {
            let painted = PaintedSprite { palette, ..painted };
            self.draw_painted(graphics, view_projection, painted, position, rotation);
        }
    }

    fn draw_painted(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        painted: PaintedSprite,
        position: Vec3,
        rotation: Quat,
    ) {
        let PaintedSprite { sprite, palette } = painted;
        let size = Vec3::new(sprite.size.width, 1.0, sprite.size.height);
        let transform = Mat4::from_scale_rotation_translation(size, rotation, position);
        let Rect {
            x,
            y,
            width,
            height,
        } = sprite.area;
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &SpriteUniforms {
                view_projection: (view_projection * transform).to_cols_array(),
                atlas_area: [x, y, width, height],
                palette_row: (palette as f32 + 0.5) / self.palette_count as f32,
            },
        );
        self.pixel.draw(graphics, &[self.atlas, self.palettes]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pixel.delete(graphics);
        graphics.delete_texture(self.palettes);
        graphics.delete_texture(self.atlas);
        self.pipeline.delete(graphics);
    }
}
