use std::{
    collections::{hash_map::Entry, HashMap},
    io,
};

use main_error::{MainError, MainResult};
use miniquad::{FilterMode, MipmapFilterMode, RenderingBackend, TextureId};
use race_n_chase::g24parser::{G24Sprites, SpriteBitmap};

use crate::geometry::Size;

pub struct SpriteTexture {
    pub texture: TextureId,
    /// The sprite's size in source pixels.
    pub size: Size,
}

impl SpriteTexture {
    fn new(graphics: &mut dyn RenderingBackend, bitmap: &SpriteBitmap) -> Self {
        let pixels = scale2x(bitmap);
        let texture = graphics.new_texture_from_rgba8(
            u16::from(bitmap.width) * 2,
            u16::from(bitmap.height) * 2,
            pixels.as_flattened(),
        );
        graphics.texture_set_filter(texture, FilterMode::Nearest, MipmapFilterMode::None);
        Self {
            texture,
            size: Size {
                width: f32::from(bitmap.width),
                height: f32::from(bitmap.height),
            },
        }
    }
}

pub struct SpriteCache {
    textures: HashMap<u16, SpriteTexture>,
}

impl SpriteCache {
    // Decode the first sprite before opening the window so startup errors
    // can still be returned to the command line.
    pub fn load_bitmap(sprites: &G24Sprites, index: u16) -> Result<SpriteBitmap, MainError> {
        info!("sprite not loaded sprnum: {index} remap: -1");
        let bitmap = sprites.sprite_bitmap(usize::from(index))?;
        if bitmap.width == 0 || bitmap.height == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("sprite {index} has zero width or height"),
            )
            .into());
        }
        Ok(bitmap)
    }

    pub fn new(graphics: &mut dyn RenderingBackend, index: u16, bitmap: &SpriteBitmap) -> Self {
        Self {
            textures: HashMap::from([(index, SpriteTexture::new(graphics, bitmap))]),
        }
    }

    pub fn load(
        &mut self,
        graphics: &mut dyn RenderingBackend,
        sprites: &G24Sprites,
        index: u16,
    ) -> MainResult {
        if let Entry::Vacant(entry) = self.textures.entry(index) {
            let bitmap = Self::load_bitmap(sprites, index)?;
            entry.insert(SpriteTexture::new(graphics, &bitmap));
        }
        Ok(())
    }

    pub fn get(&self, index: u16) -> Option<&SpriteTexture> {
        self.textures.get(&index)
    }

    pub fn clear(&mut self, graphics: &mut dyn RenderingBackend) {
        for (_, sprite) in self.textures.drain() {
            graphics.delete_texture(sprite.texture);
        }
    }
}

fn scale2x(bitmap: &SpriteBitmap) -> Vec<[u8; 4]> {
    let width = usize::from(bitmap.width);
    let height = usize::from(bitmap.height);
    let padded_width = width.next_power_of_two();
    let padded_height = height.next_power_of_two();
    // OpenGTA pads the source texture before scaling. The padding can affect
    // the edge pixels, but only the original sprite rectangle is drawn.
    let mut source = vec![[0; 4]; padded_width * padded_height];
    for (row, pixels) in source
        .chunks_exact_mut(padded_width)
        .zip(bitmap.pixels.as_chunks::<4>().0.chunks_exact(width))
    {
        row[..width].copy_from_slice(pixels);
    }

    let stride = width * 2;
    let mut scaled = vec![[0; 4]; stride * height * 2];
    for y in 0..height {
        for x in 0..width {
            let center = source[y * padded_width + x];
            let above = source[y.saturating_sub(1) * padded_width + x];
            let below = source[(y + 1).min(padded_height - 1) * padded_width + x];
            let left = source[y * padded_width + x.saturating_sub(1)];
            let right = source[y * padded_width + (x + 1).min(padded_width - 1)];
            let [top_left, top_right, bottom_left, bottom_right] =
                if above != below && left != right {
                    [
                        if left == above { left } else { center },
                        if right == above { right } else { center },
                        if left == below { left } else { center },
                        if right == below { right } else { center },
                    ]
                } else {
                    [center; 4]
                };
            let top = y * 2 * stride + x * 2;
            scaled[top..top + 2].copy_from_slice(&[top_left, top_right]);
            let bottom = top + stride;
            scaled[bottom..bottom + 2].copy_from_slice(&[bottom_left, bottom_right]);
        }
    }
    scaled
}
