use glam::Vec3;
use miniquad::RenderingBackend;
use race_n_chase::{
    font::Font,
    style::{SpriteBitmap, SpriteType, Style, StyleError},
};

use super::{cash_counter::CashCounter, cash_label::CashLabel, digits::Digits};
use crate::{
    geometry::{Rect, Size},
    sprite_cache::SpriteTexture,
    textured_quad::TexturedQuad,
    window::text_viewport,
};

/// As in OpenGTA.
const HIGHEST_WANTED_LEVEL: usize = 5;

/// The arrow sprites that take turns for each wanted level, as in OpenGTA. They
/// show a policeman.
const WANTED_SPRITES: [u16; 2] = [16, 17];
/// How many of them are shown per second, as measured in a video of the original
/// game.
const WANTED_SPEED: f32 = 11.7;
/// How many pixels each of theirs covers in each direction, as in the original game.
const WANTED_SCALE: f32 = 2.0;

/// What a pedestrian gets cash for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    KillPerson,
    HitCar,
    DestroyCar,
}

impl Deed {
    /// What it is worth, as in the original game.
    fn cash(self) -> u32 {
        match self {
            Self::KillPerson | Self::DestroyCar => 100,
            Self::HitCar => 10,
        }
    }
}

/// What a pedestrian has got from shooting people and cars.
#[derive(Default)]
pub struct Score {
    cash: u32,
    counter: CashCounter,
    /// For each wanted level, how many seconds ago it was reached.
    wanted: Vec<f32>,
    /// From the oldest to the newest.
    pub labels: Vec<CashLabel>,
}

impl Score {
    /// `position` is where it was done, in blocks.
    pub fn count(&mut self, deed: Deed, position: Vec3) {
        self.cash += deed.cash();
        self.labels.push(CashLabel::new(deed.cash(), position));
    }

    pub fn raise_wanted_level(&mut self) {
        if self.wanted.len() < HIGHEST_WANTED_LEVEL {
            self.wanted.push(0.0);
        }
    }

    /// Go on for some seconds. Returns whether there are any labels or the counter
    /// rolls.
    pub fn advance(&mut self, seconds: f32) -> bool {
        for age in &mut self.wanted {
            *age += seconds;
        }
        self.labels.retain_mut(|label| label.advance(seconds));
        self.counter.advance(self.cash, seconds) || !self.labels.is_empty()
    }

    pub fn is_wanted(&self) -> bool {
        !self.wanted.is_empty()
    }
}

/// The pictures that take turns for each wanted level.
pub struct WantedSprites([SpriteBitmap; WANTED_SPRITES.len()]);

impl WantedSprites {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let load = |number| {
            let index = style.sprite_numbers.reindex(number, SpriteType::Arrow);
            style.sprite_bitmap(index.into(), None, Default::default())
        };
        let [first, second] = WANTED_SPRITES;
        Ok(Self([load(first)?, load(second)?]))
    }
}

/// Draws a [`Score`] at the top of the window.
pub struct ScorePainter {
    quad: TexturedQuad,
    wanted: [SpriteTexture; WANTED_SPRITES.len()],
    digits: Digits,
}

impl ScorePainter {
    /// `font` has nothing but the digits.
    pub fn new(graphics: &mut dyn RenderingBackend, font: &Font, sprites: WantedSprites) -> Self {
        Self {
            quad: TexturedQuad::new(graphics),
            wanted: sprites
                .0
                .map(|bitmap| SpriteTexture::new(graphics, &bitmap)),
            digits: Digits::new(graphics, font),
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, viewport: Size, score: &Score) {
        let viewport = text_viewport(viewport);
        score
            .counter
            .draw(graphics, &self.quad, &self.digits, viewport);

        // In a row at the top, in the middle.
        let [SpriteTexture { size, .. }, _] = &self.wanted;
        let width = size.width * WANTED_SCALE;
        let height = size.height * WANTED_SCALE;
        // Whole pixels keep the sprites sharp.
        let mut left = ((viewport.width - score.wanted.len() as f32 * width) / 2.0).floor();
        for age in &score.wanted {
            let frame = (age * WANTED_SPEED) as usize % self.wanted.len();
            let rect = Rect::new(left, viewport.height - height, width, height);
            self.quad
                .draw(graphics, self.wanted[frame].texture, viewport, rect);
            left += width;
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for sprite in &self.wanted {
            graphics.delete_texture(sprite.texture);
        }
        self.digits.delete(graphics);
        self.quad.delete(graphics);
    }
}
