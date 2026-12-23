use std::ops::Range;

use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::sprite_painter::{SpritePainter, SpriteSet};

/// The object sprites of a fire: one round of burning, then going out.
const SPRITES: Range<u16> = 151..167;
const SPRITES_PER_ROUND: usize = 8;
/// How often the first round is shown before the fire goes out. This is the depth of
/// object type 18, which these sprites belong to.
const ROUNDS: usize = 16;
/// How many sprites are shown per second. Each stays for three of the 25 game cycles in
/// a second, which is the height of the object type.
const SPEED: f32 = 25.0 / 3.0;

#[derive(Default)]
pub struct Fire {
    /// In seconds.
    age: f32,
}

impl Fire {
    /// Burn on for some seconds. Returns whether the fire is still there.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.age += seconds;
        self.sprite() < SPRITES.len()
    }

    /// Which of the sprites shows the fire now.
    fn sprite(&self) -> usize {
        let shown = (self.age * SPEED) as usize;
        let burning = ROUNDS * SPRITES_PER_ROUND;
        if shown < burning {
            shown % SPRITES_PER_ROUND
        } else {
            SPRITES_PER_ROUND + shown - burning
        }
    }
}

/// The sprites of [`FirePainter`].
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    SpriteSet::numbered(style, SpriteType::Object, SPRITES)
}

pub struct FirePainter(SpritePainter);

impl FirePainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    /// Draw a fire around `position`.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        fire: &Fire,
        position: Vec3,
    ) {
        self.0.draw(
            graphics,
            view_projection,
            fire.sprite(),
            position,
            Quat::IDENTITY,
        );
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
