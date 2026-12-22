use race_n_chase::{
    style::{Palette, Style, StyleError, TileBitmap, COLORS_PER_PALETTE},
    tiles::{Tile, TileKind, REMAPS_PER_TILE, TILE_SIDE},
};

const COLUMNS: usize = 32;
/// The width and height of a tile in texels. Miniquad's Metal backend has no textures
/// with one byte per pixel, so each channel of a texel is a pixel, from left to right.
pub const TEXELS_PER_TILE: [usize; 2] = [TILE_SIDE / 4, TILE_SIDE];
/// Maps number the tiles of each kind with a byte.
const MAX_TILES: usize = 256;

/// Which palette belongs to the tile at a column and row.
pub fn palette_index([column, row]: [usize; 2]) -> usize {
    row * COLUMNS + column
}

/// One picture with every tile that blocks use, so that a whole city can be
/// drawn without changing textures. Lids are there once for each remap. The pixels
/// are colour indices, and each tile has its own palette.
pub struct TileAtlas {
    side_count: usize,
    lid_count: usize,
    rows: usize,
    /// Colour indices in top-to-bottom row order.
    pixels: Vec<u8>,
    /// For each tile, row by row.
    palettes: Vec<Palette>,
}

impl TileAtlas {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let side_count = style.tile_count(TileKind::Side).min(MAX_TILES);
        let lid_count = style.tile_count(TileKind::Lid).min(MAX_TILES);
        let slot_count = side_count + lid_count * usize::from(REMAPS_PER_TILE);
        let rows = slot_count.div_ceil(COLUMNS).max(1);
        let mut atlas = Self {
            side_count,
            lid_count,
            rows,
            pixels: vec![0; rows * COLUMNS * TILE_SIDE * TILE_SIDE],
            palettes: vec![[[0; 4]; COLORS_PER_PALETTE]; rows * COLUMNS],
        };
        for number in (0..=u8::MAX).take(side_count) {
            atlas.insert(style, Tile::side(number), 0)?;
        }
        for number in (0..=u8::MAX).take(lid_count) {
            for remap in 0..REMAPS_PER_TILE {
                atlas.insert(style, Tile::lid(number), remap)?;
            }
        }
        Ok(atlas)
    }

    fn insert(&mut self, style: &Style, tile: Tile, remap: u8) -> Result<(), StyleError> {
        let [column, row] = self.position(tile, remap)?;
        let start = (row * COLUMNS * TILE_SIDE + column) * TILE_SIDE;
        let rows = self.pixels[start..].chunks_mut(COLUMNS * TILE_SIDE);
        let TileBitmap { pixels, palette } = style.tile_bitmap(tile, remap)?;
        for (target, source) in rows.zip(pixels.as_chunks::<TILE_SIDE>().0) {
            target[..TILE_SIDE].copy_from_slice(source);
        }
        self.palettes[palette_index([column, row])] = palette;
        Ok(())
    }

    /// The column and row of a tile. Only lids have remaps here.
    pub fn position(&self, tile: Tile, remap: u8) -> Result<[usize; 2], StyleError> {
        let number = usize::from(tile.number);
        let slot = match tile.kind {
            TileKind::Side if number < self.side_count => number,
            TileKind::Lid if number < self.lid_count => {
                self.side_count + number * usize::from(REMAPS_PER_TILE) + usize::from(remap)
            }
            _ => return Err(StyleError::InvalidTile(tile)),
        };
        Ok([slot % COLUMNS, slot / COLUMNS])
    }

    /// How many columns and rows of tiles there are.
    pub fn tiles(&self) -> [usize; 2] {
        [COLUMNS, self.rows]
    }

    /// The width and height in texels.
    pub fn size(&self) -> [usize; 2] {
        [COLUMNS * TEXELS_PER_TILE[0], self.rows * TEXELS_PER_TILE[1]]
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The palettes of the tiles, in the order of [`palette_index`].
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }
}
