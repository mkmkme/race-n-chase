use std::{
    array,
    collections::{hash_map::Entry, HashMap},
};

use race_n_chase::style::{Palette, SpriteBitmap, Style, StyleError};

use crate::{
    geometry::{Rect, Size},
    sprite_cache::{scale2x, SpriteIdentifier},
};

/// Wide enough for any sprite, which are at most 255 pixels before scaling. The
/// GLSL shader for colour indices knows it too.
const WIDTH: usize = 1024;
/// How many times larger sprites are in the atlas.
const SCALE: usize = 2;
/// Transparent pixels between sprites, to keep them off each other.
const GAP: usize = 1;
const CHANNELS: usize = 4;

/// Where a sprite is in the atlas.
#[derive(Clone, Copy, Debug)]
pub struct AtlasSprite {
    /// In source pixels.
    pub size: Size,
    /// As a part of the atlas, from 0 to 1.
    pub area: Rect,
}

/// One picture with several sprites, so that they can be drawn together.
pub struct SpriteAtlas {
    sprites: HashMap<SpriteIdentifier, AtlasSprite>,
    /// The width and height of the texture.
    size: [usize; 2],
    /// The RGBA texture in top-to-bottom row order.
    pixels: Vec<u8>,
}

impl SpriteAtlas {
    pub fn new(
        style: &Style,
        ids: impl IntoIterator<Item = SpriteIdentifier>,
    ) -> Result<Self, StyleError> {
        Self::pack(ids, |id| {
            style.sprite_bitmap(usize::from(id.index), id.remap, id.deltas)
        })
    }

    /// The colour indices of sprites instead of their colours. Miniquad's Metal
    /// backend has no textures with one byte per pixel, so each channel of the texture
    /// is a pixel, from left to right. The remaps of the sprites make no difference.
    pub fn of_indices(
        style: &Style,
        ids: impl IntoIterator<Item = SpriteIdentifier>,
    ) -> Result<Self, StyleError> {
        let indices: Palette = array::from_fn(|index| [index as u8; CHANNELS]);
        let atlas = Self::pack(ids, |id| {
            style.sprite_bitmap_in(usize::from(id.index), &indices, id.deltas)
        })?;
        let [width, height] = atlas.size;
        Ok(Self {
            size: [width / CHANNELS, height],
            pixels: atlas.pixels.into_iter().step_by(CHANNELS).collect(),
            ..atlas
        })
    }

    fn pack(
        ids: impl IntoIterator<Item = SpriteIdentifier>,
        decode: impl Fn(SpriteIdentifier) -> Result<SpriteBitmap, StyleError>,
    ) -> Result<Self, StyleError> {
        let mut bitmaps = HashMap::new();
        for id in ids {
            if let Entry::Vacant(entry) = bitmaps.entry(id) {
                entry.insert(decode(id)?);
            }
        }
        // Rows waste little space when their sprites are about as high.
        let mut bitmaps: Vec<_> = bitmaps.into_iter().collect();
        bitmaps.sort_by_key(|(id, bitmap)| (bitmap.height, id.index));

        let mut pixels = Vec::new();
        let mut places = Vec::with_capacity(bitmaps.len());
        let (mut x, mut y) = (0, 0);
        for (id, bitmap) in bitmaps {
            let [width, height] = scaled_size(&bitmap);
            if x + width > WIDTH {
                x = 0;
                y = pixels.len() / WIDTH;
            }
            // Sprites get higher along a row, so it may have to grow.
            pixels.resize((y + height + GAP) * WIDTH, [0; 4]);
            if width > 0 {
                let rows = pixels[y * WIDTH..].chunks_mut(WIDTH);
                for (target, source) in rows.zip(scale2x(&bitmap).chunks(width)) {
                    target[x..x + width].copy_from_slice(source);
                }
            }
            places.push((id, bitmap, [x, y]));
            x += width + GAP;
        }
        // A texture cannot be empty, even if there are no sprites.
        if pixels.is_empty() {
            pixels.resize(WIDTH, [0; 4]);
        }

        let height = pixels.len() / WIDTH;
        let sprites = places
            .into_iter()
            .map(|(id, bitmap, [x, y])| {
                let [scaled_width, scaled_height] = scaled_size(&bitmap);
                let sprite = AtlasSprite {
                    size: Size {
                        width: f32::from(bitmap.width),
                        height: f32::from(bitmap.height),
                    },
                    area: Rect::new(
                        x as f32 / WIDTH as f32,
                        y as f32 / height as f32,
                        scaled_width as f32 / WIDTH as f32,
                        scaled_height as f32 / height as f32,
                    ),
                };
                (id, sprite)
            })
            .collect();
        Ok(Self {
            sprites,
            size: [WIDTH, height],
            pixels: pixels.into_flattened(),
        })
    }

    pub fn get(&self, id: SpriteIdentifier) -> Option<AtlasSprite> {
        self.sprites.get(&id).copied()
    }

    /// The width and height of the texture.
    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

fn scaled_size(bitmap: &SpriteBitmap) -> [usize; 2] {
    [bitmap.width, bitmap.height].map(|side| usize::from(side) * SCALE)
}
