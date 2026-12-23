use std::{f32::consts::PI, ops::Range};

use glam::{Mat4, Quat};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    bullet::Bullet,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// The object sprites of a flame that gets larger. OpenGTA does not use them.
const GROWTH: Range<u16> = 393..404;
/// How long a flame burns, in seconds. A guess, like its speed.
pub const LIFETIME: f32 = 0.5;
/// In blocks per second.
pub const SPEED: f32 = 4.0;

/// The sprites of [`FlamePainter`].
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    SpriteSet::numbered(style, SpriteType::Object, GROWTH)
}

pub struct FlamePainter(SpritePainter);

impl FlamePainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4, flame: &Bullet) {
        let sprite = (flame.age() / LIFETIME * GROWTH.len() as f32) as usize;
        // The sprites point north, but rotations count from south.
        let rotation = Quat::from_rotation_y(flame.rotation + PI);
        self.0
            .draw(graphics, view_projection, sprite, flame.position, rotation);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
