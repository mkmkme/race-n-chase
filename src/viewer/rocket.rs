use std::{f32::consts::PI, ops::Range};

use glam::{Mat4, Quat};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::{
    bullet::Bullet,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// The object sprites of a rocket that spins around its length. OpenGTA does not use
/// them.
const SPIN: Range<u16> = 178..182;
/// How many of them are shown per second.
const SPIN_SPEED: f32 = 12.0;

/// The sprites of [`RocketPainter`].
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    SpriteSet::numbered(style, SpriteType::Object, SPIN)
}

pub struct RocketPainter(SpritePainter);

impl RocketPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        rocket: &Bullet,
    ) {
        let sprite = (rocket.age() * SPIN_SPEED) as usize % SPIN.len();
        // The sprites point north, but rotations count from south.
        let rotation = Quat::from_rotation_y(rocket.rotation + PI);
        self.0
            .draw(graphics, view_projection, sprite, rocket.position, rotation);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
