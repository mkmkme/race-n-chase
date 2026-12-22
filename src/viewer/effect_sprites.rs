use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    objects::Objects,
    quad_mesh::pixel_quad,
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::sprite_cache::SpriteIdentifier;

/// The sprites of something that comes and goes, such as an explosion.
pub struct EffectSprites {
    atlas: SpriteAtlas,
    sprites: Vec<AtlasSprite>,
}

impl EffectSprites {
    /// `numbers` are those of the sprites among the ones of their type.
    pub fn new(
        style: &Style,
        sprite_type: SpriteType,
        numbers: impl Iterator<Item = u16> + Clone,
    ) -> Result<Self, StyleError> {
        let ids = numbers.map(|number| {
            SpriteIdentifier::base(style.sprite_numbers.reindex(number, sprite_type))
        });
        let atlas = SpriteAtlas::new(style, ids.clone())?;
        let sprites = ids.filter_map(|id| atlas.get(id)).collect();
        Ok(Self { atlas, sprites })
    }
}

/// Draws [`EffectSprites`] one by one, anywhere.
pub struct EffectPainter {
    /// One pixel around the origin, to stretch over what a sprite covers.
    pixel: Objects,
    sprites: Vec<AtlasSprite>,
}

impl EffectPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: EffectSprites) -> Self {
        let EffectSprites { atlas, sprites } = sprites;
        Self {
            pixel: Objects::new(graphics, &atlas, &[pixel_quad()]),
            sprites,
        }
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
        let Some(sprite) = self.sprites.get(index) else {
            return;
        };
        let size = Vec3::new(sprite.size.width, 1.0, sprite.size.height);
        let transform = Mat4::from_scale_rotation_translation(size, rotation, position);
        self.pixel
            .draw(graphics, view_projection * transform, sprite.area);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pixel.delete(graphics);
    }
}
