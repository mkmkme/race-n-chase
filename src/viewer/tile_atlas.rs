use race_n_chase::{
    style::{Style, StyleError},
    tiles::{Tile, TileKind, REMAPS_PER_TILE, TILE_SIDE},
};

const COLUMNS: usize = 32;
const TILE_ROW_BYTES: usize = TILE_SIDE * 4;
/// Maps number the tiles of each kind with a byte.
const MAX_TILES: usize = 256;

/// One picture with every tile that blocks use, so that a whole city can be
/// drawn without changing textures. Lids are there once for each remap.
pub struct TileAtlas {
    side_count: usize,
    lid_count: usize,
    rows: usize,
    /// RGBA pixels in top-to-bottom row order.
    pixels: Vec<u8>,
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
            pixels: vec![0; rows * COLUMNS * TILE_SIDE * TILE_ROW_BYTES],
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
        let start = (row * COLUMNS * TILE_SIDE + column) * TILE_ROW_BYTES;
        let rows = self.pixels[start..].chunks_mut(COLUMNS * TILE_ROW_BYTES);
        let pixels = style.tile_pixels(tile, remap)?;
        for (target, source) in rows.zip(pixels.as_chunks::<TILE_ROW_BYTES>().0) {
            target[..TILE_ROW_BYTES].copy_from_slice(source);
        }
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

    /// The width and height in pixels.
    pub fn size(&self) -> [usize; 2] {
        self.tiles().map(|tiles| tiles * TILE_SIDE)
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}
