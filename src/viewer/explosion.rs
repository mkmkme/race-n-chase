use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::effect_sprites::{EffectPainter, EffectSprites};

/// How many pictures an explosion goes through.
const FRAMES: u16 = 12;
/// How many of them are shown per second, as in OpenGTA.
const SPEED: f32 = 12.0;
/// Each picture is made of four sprites. This is where their middles are, in blocks.
/// The sprites are in this order, with all frames of one before the next.
const QUARTERS: [Vec3; 4] = [
    Vec3::new(-0.5, 0.0, -0.5),
    Vec3::new(0.5, 0.0, -0.5),
    Vec3::new(-0.5, 0.0, 0.5),
    Vec3::new(0.5, 0.0, 0.5),
];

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

/// The sprites of [`ExplosionPainter`].
pub fn load_sprites(style: &Style) -> Result<EffectSprites, StyleError> {
    EffectSprites::new(style, SpriteType::Ex, 0..FRAMES * QUARTERS.len() as u16)
}

pub struct ExplosionPainter(EffectPainter);

impl ExplosionPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: EffectSprites) -> Self {
        Self(EffectPainter::new(graphics, sprites))
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        explosion: &Explosion,
    ) {
        let sprites = (explosion.frame()..).step_by(FRAMES.into());
        for (sprite, offset) in sprites.zip(QUARTERS) {
            let position = explosion.position + offset;
            self.0
                .draw(graphics, view_projection, sprite, position, Quat::IDENTITY);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
