use race_n_chase::{
    style::{Style, StyleError},
    tiles::{Tile, TileKind, REMAPS_PER_TILE},
};

use super::tile_atlas::TileAtlas;

/// How often the game moves on per second, which tiles count their time in.
const GAME_CYCLES_PER_SECOND: f64 = 25.0;

/// The tiles of the atlas that change over time.
pub struct TileAnimations {
    tiles: Vec<AnimatedTile>,
}

impl TileAnimations {
    pub fn new(style: &Style, atlas: &TileAtlas) -> Result<Self, StyleError> {
        let mut tiles = Vec::new();
        for animation in &style.animations {
            // The atlas only has remaps of lids.
            let remaps = match animation.tile.kind {
                TileKind::Lid => 0..REMAPS_PER_TILE,
                TileKind::Side | TileKind::Aux => 0..1,
            };
            for remap in remaps {
                let frames = std::iter::once(animation.tile)
                    .chain(animation.frames.iter().copied().map(Tile::aux))
                    .map(|tile| style.tile_pixels(tile, remap))
                    .collect::<Result<_, _>>()?;
                tiles.push(AnimatedTile {
                    position: atlas.position(animation.tile, remap)?,
                    frames,
                    frame_time: f64::from(animation.speed.max(1)) / GAME_CYCLES_PER_SECOND,
                    shown: 0,
                });
            }
        }
        Ok(Self { tiles })
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Hand the tiles that have changed to `show`, as their columns and rows in
    /// the atlas and their RGBA pixels. `time` is in seconds. Returns whether there
    /// were any.
    pub fn update(&mut self, time: f64, mut show: impl FnMut([usize; 2], &[u8])) -> bool {
        let mut changed = false;
        for tile in &mut self.tiles {
            let frame = (time / tile.frame_time) as usize % tile.frames.len();
            if frame != tile.shown {
                tile.shown = frame;
                show(tile.position, &tile.frames[frame]);
                changed = true;
            }
        }
        changed
    }
}

struct AnimatedTile {
    /// The column and row in the atlas.
    position: [usize; 2],
    /// The RGBA pixels of the tile itself and then of what replaces it.
    frames: Vec<Vec<u8>>,
    /// How long each frame stays, in seconds.
    frame_time: f64,
    /// Which frame is in the atlas.
    shown: usize,
}
