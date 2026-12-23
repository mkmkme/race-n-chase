use glam::Vec3;
use miniquad::RenderingBackend;
use race_n_chase::{
    font::Font,
    style::{SpriteBitmap, SpriteType, Style, StyleError},
};

use super::cash_label::CashLabel;
use crate::{
    font_renderer::FontRenderer,
    geometry::{Point, Rect, Size},
    sprite_cache::SpriteTexture,
    textured_quad::TexturedQuad,
    window::text_viewport,
};

/// As in OpenGTA.
const HIGHEST_WANTED_LEVEL: u8 = 5;

/// The arrow sprites that take turns for each wanted level, as in OpenGTA. They
/// show a policeman.
const WANTED_SPRITES: [u16; 2] = [16, 17];
/// How many of them are shown per second.
const WANTED_SPEED: f64 = 10.0;
/// How large they are drawn, and how far apart, as in OpenGTA.
const WANTED_SIDE: f32 = 16.0;
const WANTED_GAP: f32 = 1.0;
/// Where OpenGTA draws the first one: how far to the left of the middle, and how
/// far below the top.
const WANTED_LEFT: f32 = 50.0;
const WANTED_BELOW: f32 = 32.0;
/// Where OpenGTA draws the cash: how far from the right, and how far below the top.
const CASH_RIGHT: f32 = 5.0;
const CASH_BELOW: f32 = 30.0;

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
    wanted_level: u8,
    /// From the oldest to the newest.
    pub labels: Vec<CashLabel>,
}

impl Score {
    /// `position` is where it was done, in blocks.
    pub fn count(&mut self, deed: Deed, position: Vec3) {
        self.cash += deed.cash();
        self.labels.push(CashLabel::new(deed.cash(), position));
        if deed == Deed::KillPerson {
            self.wanted_level = (self.wanted_level + 1).min(HIGHEST_WANTED_LEVEL);
        }
    }

    /// Go on for some seconds. Returns whether there are any labels.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.labels.retain_mut(|label| label.advance(seconds));
        !self.labels.is_empty()
    }

    pub fn is_wanted(&self) -> bool {
        self.wanted_level > 0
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
    cash_label: FontRenderer,
    /// What the label says.
    cash: Option<u32>,
    cash_width: f32,
}

impl ScorePainter {
    pub fn new(graphics: &mut dyn RenderingBackend, font: Font, sprites: WantedSprites) -> Self {
        Self {
            quad: TexturedQuad::new(graphics),
            wanted: sprites
                .0
                .map(|bitmap| SpriteTexture::new(graphics, &bitmap)),
            cash_label: FontRenderer::new(graphics, font, ""),
            cash: None,
            cash_width: 0.0,
        }
    }

    /// `seconds` is any time that goes on.
    pub fn draw(
        &mut self,
        graphics: &mut dyn RenderingBackend,
        viewport: Size,
        score: &Score,
        seconds: f64,
    ) {
        let viewport = text_viewport(viewport);
        if self.cash != Some(score.cash) {
            self.cash = Some(score.cash);
            self.cash_width = self.cash_label.set_text(graphics, &score.cash.to_string());
        }
        let position = Point::new(
            viewport.width - CASH_RIGHT - self.cash_width,
            viewport.height - CASH_BELOW,
        );
        self.cash_label
            .draw(graphics, &self.quad, viewport, position);

        let frame = (seconds * WANTED_SPEED) as usize % self.wanted.len();
        let texture = self.wanted[frame].texture;
        // Whole pixels keep the sprites sharp.
        let left = (viewport.width / 2.0).floor() - WANTED_LEFT;
        for level in 0..score.wanted_level {
            let rect = Rect::new(
                left + f32::from(level) * (WANTED_SIDE + WANTED_GAP),
                viewport.height - WANTED_BELOW,
                WANTED_SIDE,
                WANTED_SIDE,
            );
            self.quad.draw(graphics, texture, viewport, rect);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for sprite in &self.wanted {
            graphics.delete_texture(sprite.texture);
        }
        self.cash_label.delete(graphics);
        self.quad.delete(graphics);
    }
}
