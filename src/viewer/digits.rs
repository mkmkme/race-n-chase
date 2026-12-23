use miniquad::{RenderingBackend, TextureId};
use race_n_chase::font::Font;

use crate::{geometry::Size, texture::new_sharp_texture};

pub struct Digit {
    pub texture: TextureId,
    /// In pixels.
    pub size: Size,
}

/// The textures of a font that has nothing but the digits.
pub struct Digits(Vec<Digit>);

impl Digits {
    pub fn new(graphics: &mut dyn RenderingBackend, font: &Font) -> Self {
        let height = font.character_height();
        let digits = (0..10)
            .map_while(|digit| font.character(digit))
            .map(|character| {
                let size = [character.width.into(), height.into()];
                Digit {
                    texture: new_sharp_texture(graphics, size, &font.bitmap(character)),
                    size: Size {
                        width: character.width.into(),
                        height: height.into(),
                    },
                }
            })
            .collect();
        Self(digits)
    }

    pub fn get(&self, digit: usize) -> Option<&Digit> {
        self.0.get(digit)
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for digit in &self.0 {
            graphics.delete_texture(digit.texture);
        }
    }
}
