use std::collections::HashMap;

use glam::Vec3;
use race_n_chase::{
    map::Map,
    style::{Style, StyleError, TileBitmap},
    tiles::{Tile, TileKind, REMAPS_PER_TILE},
};

use super::tile_atlas::TileAtlas;

/// How often the game moves on per second, which tiles count their time in.
const GAME_CYCLES_PER_SECOND: f64 = 25.0;
/// From the middle of a block to its corners, in blocks.
const BLOCK_RADIUS: f32 = 0.87;

/// The tiles of the atlas that change over time.
pub struct TileAnimations {
    tiles: Vec<AnimatedTile>,
}

impl TileAnimations {
    pub fn new(map: &Map, style: &Style, atlas: &TileAtlas) -> Result<Self, StyleError> {
        let mut blocks = blocks_by_tile(map, atlas)?;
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
                    .map(|tile| style.tile_bitmap(tile, remap))
                    .collect::<Result<_, _>>()?;
                let position = atlas.position(animation.tile, remap)?;
                tiles.push(AnimatedTile {
                    position,
                    blocks: blocks.remove(&position).unwrap_or_default(),
                    is_visible: false,
                    frames,
                    frame_time: f64::from(animation.speed.max(1)) / GAME_CYCLES_PER_SECOND,
                    shown: 0,
                });
            }
        }
        Ok(Self { tiles })
    }

    /// Find out which tiles are visible. `sees` tells whether something at a position
    /// that reaches some blocks in each direction is.
    pub fn look(&mut self, sees: impl Fn(Vec3, f32) -> bool) {
        for tile in &mut self.tiles {
            tile.is_visible = tile.blocks.iter().any(|&block| sees(block, BLOCK_RADIUS));
        }
    }

    pub fn are_visible(&self) -> bool {
        self.tiles.iter().any(|tile| tile.is_visible)
    }

    /// Hand the visible tiles that have changed to `show`, as their columns and rows in
    /// the atlas and what they look like now. `time` is in seconds. Returns whether there
    /// were any.
    pub fn update(&mut self, time: f64, mut show: impl FnMut([usize; 2], &TileBitmap)) -> bool {
        let mut changed = false;
        for tile in self.tiles.iter_mut().filter(|tile| tile.is_visible) {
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
    /// The middles of the blocks that have the tile.
    blocks: Vec<Vec3>,
    /// Whether the camera sees one of them.
    is_visible: bool,
    /// The tile itself and then what replaces it.
    frames: Vec<TileBitmap>,
    /// How long each frame stays, in seconds.
    frame_time: f64,
    /// Which frame is in the atlas.
    shown: usize,
}

/// The middles of the blocks that have each tile, by its column and row in the atlas.
fn blocks_by_tile(
    map: &Map,
    atlas: &TileAtlas,
) -> Result<HashMap<[usize; 2], Vec<Vec3>>, StyleError> {
    let mut blocks: HashMap<_, Vec<_>> = HashMap::new();
    for (x, y) in (0..=u8::MAX).flat_map(|y| (0..=u8::MAX).map(move |x| (x, y))) {
        for (height, block) in (0u8..).zip(map.column(x, y)) {
            let middle = Vec3::new(f32::from(x), f32::from(height), f32::from(y)) + 0.5;
            let faces = block.faces;
            let sides = [faces.left, faces.right, faces.top, faces.bottom]
                .map(|number| (number, Tile::side(number), 0));
            let lid = (faces.lid, Tile::lid(faces.lid), block.lid_remap);
            for (_, tile, remap) in sides.into_iter().chain([lid]).filter(|face| face.0 != 0) {
                blocks
                    .entry(atlas.position(tile, remap)?)
                    .or_default()
                    .push(middle);
            }
        }
    }
    Ok(blocks)
}
