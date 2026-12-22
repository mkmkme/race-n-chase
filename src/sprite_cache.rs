use std::{
    collections::{hash_map::Entry, HashMap},
    io,
};

use main_error::{MainError, MainResult};
use miniquad::{RenderingBackend, TextureId};
use race_n_chase::style::{DeltaSet, SpriteBitmap, Style};

use crate::{geometry::Size, texture::new_sharp_texture};

/// A sprite together with everything that changes its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpriteIdentifier {
    pub index: u16,
    /// One of a car's remaps.
    pub remap: Option<u16>,
    pub deltas: DeltaSet,
}

impl SpriteIdentifier {
    /// The sprite as stored, without a remap or deltas.
    pub fn base(index: u16) -> Self {
        Self {
            index,
            remap: None,
            deltas: DeltaSet::default(),
        }
    }

    pub fn without_remap(self) -> Self {
        Self {
            remap: None,
            ..self
        }
    }
}

pub struct SpriteTexture {
    pub texture: TextureId,
    /// The sprite's size in source pixels.
    pub size: Size,
}

impl SpriteTexture {
    pub fn new(graphics: &mut dyn RenderingBackend, bitmap: &SpriteBitmap) -> Self {
        let pixels = scale2x(bitmap);
        let size = [bitmap.width, bitmap.height].map(|side| usize::from(side) * 2);
        let texture = new_sharp_texture(graphics, size, pixels.as_flattened());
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
    textures: HashMap<SpriteIdentifier, SpriteTexture>,
}

impl SpriteCache {
    // Decode the first sprite before opening the window so startup errors
    // can still be returned to the command line.
    pub fn load_bitmap(style: &Style, id: SpriteIdentifier) -> Result<SpriteBitmap, MainError> {
        let SpriteIdentifier {
            index,
            remap,
            deltas,
        } = id;
        let logged_remap = remap.map_or(-1, i32::from);
        info!(
            "sprite not loaded sprnum: {index} remap: {logged_remap} delta: {}",
            deltas.bits()
        );
        info!("creating new sprite: {index} remap: {logged_remap}");
        let bitmap = style.sprite_bitmap(usize::from(index), remap, deltas)?;
        if bitmap.width == 0 || bitmap.height == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("sprite {index} has zero width or height"),
            )
            .into());
        }
        Ok(bitmap)
    }

    pub fn new(
        graphics: &mut dyn RenderingBackend,
        id: SpriteIdentifier,
        bitmap: &SpriteBitmap,
    ) -> Self {
        Self {
            textures: HashMap::from([(id, SpriteTexture::new(graphics, bitmap))]),
        }
    }

    pub fn load(
        &mut self,
        graphics: &mut dyn RenderingBackend,
        style: &Style,
        id: SpriteIdentifier,
    ) -> MainResult {
        if let Entry::Vacant(entry) = self.textures.entry(id) {
            let bitmap = Self::load_bitmap(style, id)?;
            entry.insert(SpriteTexture::new(graphics, &bitmap));
        }
        Ok(())
    }

    pub fn get(&self, id: SpriteIdentifier) -> Option<&SpriteTexture> {
        self.textures.get(&id)
    }

    pub fn clear(&mut self, graphics: &mut dyn RenderingBackend) {
        for (_, sprite) in self.textures.drain() {
            graphics.delete_texture(sprite.texture);
        }
    }
}

/// Double a sprite's size, rounding off diagonal edges.
pub fn scale2x(bitmap: &SpriteBitmap) -> Vec<[u8; 4]> {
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

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 4] = [200, 0, 0, 255];
    const B: [u8; 4] = [0, 0, 200, 255];
    const CLEAR: [u8; 4] = [0; 4];

    fn bitmap(width: u8, rows: &[&[[u8; 4]]]) -> SpriteBitmap {
        SpriteBitmap {
            width,
            height: rows.len() as u8,
            pixels: rows.concat().concat(),
        }
    }

    #[test]
    fn scale2x_repeats_a_single_pixel() {
        assert_eq!(scale2x(&bitmap(1, &[&[A]])), [A; 4]);
    }

    #[test]
    fn scale2x_rounds_diagonal_edges() {
        let scaled = scale2x(&bitmap(2, &[&[A, B], &[B, A]]));
        #[rustfmt::skip]
        let expected = [
            A, A, B, B,
            A, B, A, B,
            B, A, B, A,
            B, B, A, A,
        ];
        assert_eq!(scaled, expected);
    }

    #[test]
    fn scale2x_keeps_a_uniform_power_of_two_sprite() {
        let row: &[_] = &[A; 4];
        assert_eq!(scale2x(&bitmap(4, &[row; 4])), [A; 64]);
    }

    #[test]
    fn scale2x_lets_the_padding_cut_the_last_corner() {
        // Like OpenGTA, the 3x3 sprite is padded to 4x4 with transparent
        // pixels before scaling, so its bottom-right pixel sees transparent
        // neighbours to the right and below.
        let row: &[_] = &[A; 3];
        let scaled = scale2x(&bitmap(3, &[row; 3]));
        let mut expected = [A; 36];
        expected[35] = CLEAR;
        assert_eq!(scaled, expected);
    }
}
