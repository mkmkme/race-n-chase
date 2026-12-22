use std::collections::HashMap;

use miniquad::{RenderingBackend, TextureId};
use race_n_chase::font::{mtext_glyph_index, Font};

use crate::{
    geometry::{Point, Rect, Size},
    textured_quad::TexturedQuad,
};

struct Glyph {
    texture: TextureId,
    /// Relative to where the text is drawn.
    position: Point,
    width: f32,
}

pub struct FontRenderer {
    font: Font,
    textures: HashMap<usize, TextureId>,
    glyphs: Vec<Glyph>,
}

impl FontRenderer {
    pub fn new(graphics: &mut dyn RenderingBackend, font: Font, text: &str) -> Self {
        let mut renderer = Self {
            font,
            textures: HashMap::new(),
            glyphs: Vec::new(),
        };
        renderer.set_text(graphics, text);
        renderer
    }

    /// Returns how wide the text is.
    pub fn set_text(&mut self, graphics: &mut dyn RenderingBackend, text: &str) -> f32 {
        self.clear();
        self.add_text(graphics, text, Point::new(0.0, 0.0))
    }

    pub fn clear(&mut self) {
        self.glyphs.clear();
    }

    pub fn line_height(&self) -> f32 {
        self.font.character_height().into()
    }

    /// Add a line of text to what is already there, starting at `position`
    /// relative to where all of it is drawn, and leaving out characters that
    /// the font lacks. Returns where the line ends.
    pub fn add_text(
        &mut self,
        graphics: &mut dyn RenderingBackend,
        text: &str,
        position: Point,
    ) -> f32 {
        let mut x = position.x;
        let font = &self.font;
        let height = font.character_height();
        for byte in text.bytes() {
            let glyph = mtext_glyph_index(byte);
            let Some(character) = font.character(glyph) else {
                continue;
            };
            if byte != b' ' && !character.data.is_empty() {
                let width = character.width;
                let texture = *self.textures.entry(glyph).or_insert_with(|| {
                    graphics.new_texture_from_rgba8(
                        width.into(),
                        height.into(),
                        &font.bitmap(character),
                    )
                });
                self.glyphs.push(Glyph {
                    texture,
                    position: Point::new(x, position.y),
                    width: f32::from(width),
                });
            }
            x += character.advance();
        }
        x
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        quad: &TexturedQuad,
        viewport: Size,
        position: Point,
    ) {
        let height = self.line_height();
        for glyph in &self.glyphs {
            let rect = Rect::new(
                position.x + glyph.position.x,
                position.y + glyph.position.y,
                glyph.width,
                height,
            );
            quad.draw(graphics, glyph.texture, viewport, rect);
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for &texture in self.textures.values() {
            graphics.delete_texture(texture);
        }
    }
}
