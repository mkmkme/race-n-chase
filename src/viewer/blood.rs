use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    pedestrian::Pedestrian,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// The object sprites of a bullet that hits something.
const SPARK: [u16; 5] = [136, 137, 138, 139, 140];
/// The object sprite of a few drops of blood.
const DROPS: u16 = 146;
/// The object sprites of the pool of blood that grows under a dead body and dries up.
const POOL: [u16; 11] = [355, 356, 357, 358, 359, 360, 361, 362, 363, 364, 365];
/// How long each of them is shown, in seconds, as measured in a recording of the
/// original game. The first one comes as long after they fell.
const POOL_SPRITE_TIME: f32 = 1.09;
/// For how many seconds blood comes out of somebody who fell.
pub const BLEEDING_TIME: f32 = (POOL.len() + 1) as f32 * POOL_SPRITE_TIME;
/// The object sprite of the stain around the pool, which stays.
const STAIN: u16 = 366;
/// With which sprite of the pool the stain shows up.
const STAIN_START: usize = 3;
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
/// How far the pool is below somebody, in blocks.
const POOL_DEPTH: f32 = 0.03;
/// How far the stain is below somebody, in blocks.
const STAIN_DEPTH: f32 = 0.04;

/// The sprites of [`BloodPainter`]: the spark first, then the drops, the stain and the
/// pool.
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    let numbers = SPARK.into_iter().chain([DROPS, STAIN]).chain(POOL);
    SpriteSet::numbered(style, SpriteType::Object, numbers)
}

/// Draws the blood of pedestrians who were shot.
pub struct BloodPainter(SpritePainter);

impl BloodPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        pedestrian: &Pedestrian,
    ) {
        let Some(shot) = pedestrian.shot().filter(|shot| !shot.is_flame) else {
            return;
        };
        let back = -shot.direction;
        let side = back.cross(Vec3::Y);
        let rotation = Quat::from_rotation_y(shot.direction.x.atan2(shot.direction.z));
        let mut draw_sprite = |sprite: usize, position: Vec3| {
            self.0
                .draw(graphics, view_projection, sprite, position, rotation);
        };
        let spark = (shot.ago * SPARK_SPEED) as usize;
        if spark < SPARK.len() {
            let offset = back * SPARK_DISTANCE + Vec3::Y * SPARK_ELEVATION;
            draw_sprite(spark, shot.position + offset);
        }
        for (right, behind) in LANDINGS {
            let offset = side * right + back * behind - Vec3::Y * DROPS_DEPTH;
            draw_sprite(SPARK.len(), shot.position + offset);
        }
        let time_lying = pedestrian.time_lying().unwrap_or(0.0);
        let Some(pool) = ((time_lying / POOL_SPRITE_TIME) as usize).checked_sub(1) else {
            return;
        };
        if pool >= STAIN_START {
            draw_sprite(SPARK.len() + 1, pedestrian.position - Vec3::Y * STAIN_DEPTH);
        }
        if pool < POOL.len() {
            draw_sprite(
                SPARK.len() + 2 + pool,
                pedestrian.position - Vec3::Y * POOL_DEPTH,
            );
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
