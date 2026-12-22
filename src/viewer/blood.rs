use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    effect_sprites::{EffectPainter, EffectSprites},
    pedestrian::Pedestrian,
};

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

/// The sprites of [`BloodPainter`]: the spark first, then the drops, then the stain.
pub fn load_sprites(style: &Style) -> Result<EffectSprites, StyleError> {
    let numbers = SPARK.into_iter().chain([DROPS, STAIN]);
    EffectSprites::new(style, SpriteType::Object, numbers)
}

/// Draws the blood of pedestrians who were shot.
pub struct BloodPainter(EffectPainter);

impl BloodPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: EffectSprites) -> Self {
        Self(EffectPainter::new(graphics, sprites))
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
            let position = pedestrian.position + offset;
            self.0
                .draw(graphics, view_projection, sprite, position, rotation);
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
        self.0.delete(graphics);
    }
}
