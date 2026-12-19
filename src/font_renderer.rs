use std::collections::HashMap;

use miniquad::{RenderingBackend, TextureId};
use race_n_chase::font::{mtext_glyph_index, Font};

use crate::textured_quad::TexturedQuad;

struct Glyph {
    texture: TextureId,
    x: f32,
    width: f32,
}

pub struct FontRenderer {
    font: Font,
    textures: HashMap<usize, TextureId>,
    glyphs: Vec<Glyph>,
}

impl FontRenderer {
    pub fn new(graphics: &mut dyn RenderingBackend, font: Font, text: &str, x: f32) -> Self {
        let mut renderer = Self {
            font,
            textures: HashMap::new(),
            glyphs: Vec::new(),
        };
        renderer.set_text(graphics, text, x);
        renderer
    }

    pub fn set_text(&mut self, graphics: &mut dyn RenderingBackend, text: &str, mut x: f32) {
        self.glyphs.clear();
        let font = &self.font;
        let height = font.character_height();
        for character in text.bytes() {
            let glyph = mtext_glyph_index(character);
            if character != b' ' {
                let width = font.character_width(glyph);
                let texture = *self.textures.entry(glyph).or_insert_with(|| {
                    graphics.new_texture_from_rgba8(
                        width.into(),
                        height.into(),
                        &font.character_bitmap(glyph),
                    )
                });
                self.glyphs.push(Glyph {
                    texture,
                    x,
                    width: f32::from(width),
                });
            }
            x += font.character_advance(glyph);
        }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        quad: &TexturedQuad,
        viewport: [f32; 2],
        y: f32,
    ) {
        let height = f32::from(self.font.character_height());
        for glyph in &self.glyphs {
            quad.draw(
                graphics,
                glyph.texture,
                viewport,
                [glyph.x, y, glyph.width, height],
            );
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for &texture in self.textures.values() {
            graphics.delete_texture(texture);
        }
    }
}
