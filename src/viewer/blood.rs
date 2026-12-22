use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    objects::Objects,
    pedestrian::Pedestrian,
    quad_mesh::pixel_quad,
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::sprite_cache::SpriteIdentifier;

/// The object sprites of a bullet that hits something. OpenGTA draws neither
/// these nor the blood, but the original game does.
const SPARK: [u16; 5] = [136, 137, 138, 139, 140];
/// The object sprite of a few drops of blood.
const DROPS: u16 = 146;
/// The object sprite of the blood under a dead body.
const STAIN: u16 = 366;
/// How many sprites of the spark are shown per second.
const SPARK_SPEED: f32 = 25.0;
/// Where the drops land: how far to the side, and how far towards where the bullet
/// came from, in blocks. Chosen to look like the original game.
const LANDINGS: [(f32, f32); 5] = [
    (-0.08, 0.12),
    (0.07, 0.16),
    (-0.03, 0.24),
    (0.1, 0.29),
    (-0.07, 0.34),
];
/// How far the spark is from the middle of the body, towards where the bullet came
/// from, in blocks.
const SPARK_DISTANCE: f32 = 0.25;
/// How far the spark is above somebody, in blocks.
const SPARK_ELEVATION: f32 = 0.02;
/// How far the drops are below somebody, in blocks.
const DROPS_DEPTH: f32 = 0.02;
/// How far the stain is below somebody, in blocks.
const STAIN_DEPTH: f32 = 0.04;

pub struct BloodSprites {
    atlas: SpriteAtlas,
    /// The spark first, then the drops, then the stain.
    sprites: Vec<AtlasSprite>,
}

impl BloodSprites {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let ids = SPARK.into_iter().chain([DROPS, STAIN]).map(|number| {
            SpriteIdentifier::base(style.sprite_numbers.reindex(number, SpriteType::Object))
        });
        let atlas = SpriteAtlas::new(style, ids.clone())?;
        let sprites = ids.filter_map(|id| atlas.get(id)).collect();
        Ok(Self { atlas, sprites })
    }
}

/// Draws the blood of pedestrians who were shot.
pub struct BloodPainter {
    /// One pixel around the origin, to stretch over what a sprite covers.
    pixel: Objects,
    sprites: Vec<AtlasSprite>,
}

impl BloodPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: BloodSprites) -> Self {
        let BloodSprites { atlas, sprites } = sprites;
        Self {
            pixel: Objects::new(graphics, &atlas, &[pixel_quad()]),
            sprites,
        }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        pedestrian: &Pedestrian,
    ) {
        let Some(shot) = pedestrian.shot() else {
            return;
        };
        let back = -shot.direction;
        let side = back.cross(Vec3::Y);
        let rotation = Quat::from_rotation_y(shot.direction.x.atan2(shot.direction.z));
        let mut draw_sprite = |sprite: usize, offset: Vec3| {
            let Some(sprite) = self.sprites.get(sprite) else {
                return;
            };
            let transform = Mat4::from_scale_rotation_translation(
                Vec3::new(sprite.size.width, 1.0, sprite.size.height),
                rotation,
                pedestrian.position + offset,
            );
            self.pixel
                .draw(graphics, view_projection * transform, sprite.area);
        };
        let spark = (shot.ago * SPARK_SPEED) as usize;
        if spark < SPARK.len() {
            let offset = back * SPARK_DISTANCE + Vec3::Y * SPARK_ELEVATION;
            draw_sprite(spark, offset);
        }
        for (right, behind) in LANDINGS {
            let offset = side * right + back * behind - Vec3::Y * DROPS_DEPTH;
            draw_sprite(SPARK.len(), offset);
        }
        if pedestrian.is_lying() {
            draw_sprite(SPARK.len() + 1, -Vec3::Y * STAIN_DEPTH);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.pixel.delete(graphics);
    }
}
