use std::collections::HashMap;

use font_dump::{mtext_glyph_index, Font};
use miniquad::{RenderingBackend, TextureId};

use crate::textured_quad::TexturedQuad;

struct Glyph {
    texture: TextureId,
    x: f32,
    width: f32,
}

pub struct FontRenderer {
    textures: HashMap<usize, TextureId>,
    glyphs: Vec<Glyph>,
    height: f32,
}

impl FontRenderer {
    pub fn new(graphics: &mut dyn RenderingBackend, font: &Font, text: &str, mut x: f32) -> Self {
        let mut textures = HashMap::new();
        let mut glyphs = Vec::new();
        let height = font.character_height();
        for character in text.bytes() {
            let glyph = mtext_glyph_index(character);
            if character != b' ' {
                let width = font.character_width(glyph);
                let texture = *textures.entry(glyph).or_insert_with(|| {
                    graphics.new_texture_from_rgba8(
                        width.into(),
                        height.into(),
                        &font.character_bitmap(glyph),
                    )
                });
                glyphs.push(Glyph {
                    texture,
                    x,
                    width: f32::from(width),
                });
            }
            x += font.character_advance(glyph);
        }

        Self {
            textures,
            glyphs,
            height: f32::from(height),
        }
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        quad: &TexturedQuad,
        viewport: [f32; 2],
        y: f32,
    ) {
        for glyph in &self.glyphs {
            quad.draw(
                graphics,
                glyph.texture,
                viewport,
                [glyph.x, y, glyph.width, self.height],
            );
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for &texture in self.textures.values() {
            graphics.delete_texture(texture);
        }
    }
}
