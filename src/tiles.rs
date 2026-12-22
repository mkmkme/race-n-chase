//! The block textures of a style and their animations.

use std::io::{self, Read};

use log::warn;

use crate::style::StyleError;

/// The width and height of a tile in pixels.
pub const TILE_SIDE: usize = 64;
/// How many palettes a style has for each tile.
pub const REMAPS_PER_TILE: u8 = 4;
const TILES_PER_ROW: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    /// The walls of blocks.
    Side,
    /// The tops of blocks.
    Lid,
    /// The frames that animations replace the others with.
    Aux,
}

/// A tile, numbered from 0 within its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub kind: TileKind,
    pub number: u8,
}

impl Tile {
    pub fn side(number: u8) -> Self {
        Self {
            kind: TileKind::Side,
            number,
        }
    }

    pub fn lid(number: u8) -> Self {
        Self {
            kind: TileKind::Lid,
            number,
        }
    }

    pub fn aux(number: u8) -> Self {
        Self {
            kind: TileKind::Aux,
            number,
        }
    }
}

/// The pixels of all tiles as colour indices, in rows of four tiles.
pub(crate) struct Tiles {
    side_count: usize,
    lid_count: usize,
    aux_count: usize,
    graphics: Vec<u8>,
}

impl Tiles {
    /// `sizes` are the sizes of the side, lid and aux sections in bytes, and
    /// `graphics` their contents with the padding.
    pub fn new(sizes: [u32; 3], graphics: Vec<u8>) -> Self {
        let [side_count, lid_count, aux_count] =
            sizes.map(|size| size as usize / (TILE_SIDE * TILE_SIDE));
        Self {
            side_count,
            lid_count,
            aux_count,
            graphics,
        }
    }

    pub fn count(&self, kind: TileKind) -> usize {
        match kind {
            TileKind::Side => self.side_count,
            TileKind::Lid => self.lid_count,
            TileKind::Aux => self.aux_count,
        }
    }

    /// Where a tile is among the tiles of all kinds.
    pub fn position(&self, tile: Tile) -> Option<usize> {
        let number = usize::from(tile.number);
        let start = match tile.kind {
            TileKind::Side => 0,
            TileKind::Lid => self.side_count,
            TileKind::Aux => self.side_count + self.lid_count,
        };
        (number < self.count(tile.kind)).then_some(start + number)
    }

    /// The colour indices of the tile at `position`, row by row.
    pub fn indices(&self, position: usize) -> impl Iterator<Item = u8> + '_ {
        let row = position / TILES_PER_ROW * TILE_SIDE;
        let start = (row * TILES_PER_ROW + position % TILES_PER_ROW) * TILE_SIDE;
        self.graphics[start..]
            .chunks(TILES_PER_ROW * TILE_SIDE)
            .take(TILE_SIDE)
            .flat_map(|row| &row[..TILE_SIDE])
            .copied()
    }
}

/// How a tile changes over time.
#[derive(Debug)]
pub struct TileAnimation {
    /// The side or lid that is animated.
    pub tile: Tile,
    /// How long each frame stays, apparently in game cycles. OpenGTA ignores it.
    pub speed: u8,
    /// The numbers of the aux tiles to show in turn, after the tile itself.
    pub frames: Vec<u8>,
}

/// Read the whole animation section.
pub(crate) fn read_animations(mut section: &[u8]) -> Result<Vec<TileAnimation>, StyleError> {
    let Some((&count, rest)) = section.split_first() else {
        return Ok(Vec::new());
    };
    section = rest;

    let mut animations = Vec::with_capacity(usize::from(count));
    while animations.len() < usize::from(count) {
        // STYLE003.GRY counts one more animation than it has.
        if section.is_empty() {
            warn!("Found {} animations instead of {count}", animations.len());
            break;
        }
        let mut record = [0; 4];
        section.read_exact(&mut record)?;
        let [number, kind, speed, frame_count] = record;
        let kind = match kind {
            0 => TileKind::Side,
            1 => TileKind::Lid,
            _ => return Err(StyleError::InvalidAnimationKind(kind)),
        };
        let (frames, rest) = section
            .split_at_checked(usize::from(frame_count))
            .ok_or(io::Error::from(io::ErrorKind::UnexpectedEof))?;
        section = rest;
        animations.push(TileAnimation {
            tile: Tile { kind, number },
            speed,
            frames: frames.to_vec(),
        });
    }
    Ok(animations)
}
