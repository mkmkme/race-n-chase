use glam::{Mat4, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    objects::Objects,
    quad_mesh::{pixel_quad, PIXELS_PER_BLOCK},
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::sprite_cache::SpriteIdentifier;

/// How many pictures an explosion goes through.
const FRAMES: u16 = 12;
/// How many of them are shown per second, as in OpenGTA.
const SPEED: f32 = 12.0;
/// Each picture is made of four sprites. This is where they go from the middle, to
/// the east and to the south, as a part of their size. The sprites are in this
/// order, with all frames of one before the next.
const QUARTERS: [(f32, f32); 4] = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)];

pub struct Explosion {
    /// In blocks: x goes east, y up and z south.
    position: Vec3,
    /// In seconds.
    age: f32,
}

impl Explosion {
    pub fn new(position: Vec3) -> Self {
        Self { position, age: 0.0 }
    }

    /// Go on for some seconds. Returns whether the explosion is still there.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.age += seconds;
        self.frame() < usize::from(FRAMES)
    }

    fn frame(&self) -> usize {
        (self.age * SPEED) as usize
    }
}

pub struct ExplosionSprites {
    atlas: SpriteAtlas,
    sprites: Vec<AtlasSprite>,
}

impl ExplosionSprites {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let ids = (0..FRAMES * QUARTERS.len() as u16).map(|number| {
            SpriteIdentifier::base(style.sprite_numbers.reindex(number, SpriteType::Ex))
        });
        let atlas = SpriteAtlas::new(style, ids.clone())?;
        let sprites = ids.filter_map(|id| atlas.get(id)).collect();
        Ok(Self { atlas, sprites })
    }
}

pub struct ExplosionPainter {
    /// One pixel around the origin, to stretch over what a sprite covers.
    pixel: Objects,
    sprites: Vec<AtlasSprite>,
}

impl ExplosionPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: ExplosionSprites) -> Self {
        let ExplosionSprites { atlas, sprites } = sprites;
        Self {
            pixel: Objects::new(graphics, &atlas, &[pixel_quad()]),
            sprites,
        }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        explosion: &Explosion,
    ) {
        let sprites = self
            .sprites
            .iter()
            .skip(explosion.frame())
            .step_by(FRAMES.into());
        for (sprite, (east, south)) in sprites.zip(QUARTERS) {
            let size = Vec3::new(sprite.size.width, 1.0, sprite.size.height);
            let offset = Vec3::new(east, 0.0, south) * size / PIXELS_PER_BLOCK;
            let transform =
                Mat4::from_translation(explosion.position + offset) * Mat4::from_scale(size);
            self.pixel
                .draw(graphics, view_projection * transform, sprite.area);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pixel.delete(graphics);
    }
}
