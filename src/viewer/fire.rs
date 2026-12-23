use std::ops::Range;

use glam::{Mat4, Quat, Vec3};
use miniquad::RenderingBackend;
use race_n_chase::style::{SpriteType, Style, StyleError};

use super::sprite_painter::{SpritePainter, SpriteSet};

/// The object sprites of a fire on a car: one round of burning, then going out.
const ON_CAR: Range<u16> = 151..167;
/// The object sprites of a fire on somebody: one round of burning.
const ON_PERSON: Range<u16> = 258..266;
const SPRITES_PER_ROUND: usize = 8;
/// How often the round of burning is shown. This is the depth of object types 18 and
/// 46, which these sprites belong to.
const ROUNDS: usize = 16;
/// How many sprites are shown per second. Each stays for three of the 25 game cycles in
/// a second, which is the height of the object types.
const SPEED: f32 = 25.0 / 3.0;

enum Place {
    Car,
    Person,
}

pub struct Fire {
    place: Place,
    /// In seconds.
    age: f32,
}

impl Fire {
    pub fn on_car() -> Self {
        Self {
            place: Place::Car,
            age: 0.0,
        }
    }

    pub fn on_person() -> Self {
        Self {
            place: Place::Person,
            age: 0.0,
        }
    }

    /// For how many seconds it has burned.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Burn on for some seconds. Returns whether the fire is still there.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.age += seconds;
        self.sprite().is_some()
    }

    /// Which of the sprites of [`load_sprites`] shows the fire now, until it is out.
    fn sprite(&self) -> Option<usize> {
        let shown = (self.age * SPEED) as usize;
        let burning = ROUNDS * SPRITES_PER_ROUND;
        match self.place {
            Place::Car if shown < burning => Some(shown % SPRITES_PER_ROUND),
            Place::Car => {
                Some(SPRITES_PER_ROUND + shown - burning).filter(|&sprite| sprite < ON_CAR.len())
            }
            Place::Person => (shown < burning).then_some(ON_CAR.len() + shown % SPRITES_PER_ROUND),
        }
    }
}

/// The sprites of [`FirePainter`]: those for cars, then those for people.
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    SpriteSet::numbered(style, SpriteType::Object, ON_CAR.chain(ON_PERSON))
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
        if let Some(sprite) = fire.sprite() {
            self.0
                .draw(graphics, view_projection, sprite, position, Quat::IDENTITY);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
