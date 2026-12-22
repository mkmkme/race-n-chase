use race_n_chase::{
    map::{Block, Map, MAP_HEIGHT, MAP_SIDE},
    slope::{Corner, Side},
    style::StyleError,
    tiles::Tile,
};

use super::tile_atlas::TileAtlas;

/// How many columns of blocks a piece has along each side.
const PIECE_SIDE: usize = 16;
const FACES_PER_BLOCK: usize = 5;
pub const CORNERS_PER_FACE: usize = 4;
/// The unit of positions in a [`Vertex`]. The shaders know it too.
const POSITION_UNITS_PER_BLOCK: f32 = 1024.0;
/// The unit of tile positions in a [`Vertex`]. The shaders know it too. Slopes
/// cut tiles at eighths.
const UV_UNITS_PER_TILE: f32 = 8.0;
const FENCE_OFFSET: f32 = 1.0 / POSITION_UNITS_PER_BLOCK;
/// How far a piece's origin is from its first block. Vertices cannot have
/// negative positions, but the backs of fences lie outside of their blocks.
const MARGIN: f32 = 1.0;

// Miniquad's Metal backend only draws with 16-bit indices, which is why a city
// is in pieces.
const _: () = assert!(
    PIECE_SIDE * PIECE_SIDE * MAP_HEIGHT as usize * FACES_PER_BLOCK * CORNERS_PER_FACE
        <= u16::MAX as usize + 1
);

/// A corner of a face, packed because Miniquad's Metal backend keeps 30 copies
/// of every buffer.
#[repr(C)]
pub struct Vertex {
    /// From the origin of the piece: x going east, y up and z south.
    position: [u16; 3],
    /// 1 if the transparent pixels of the tile are holes, 0 if they are solid.
    see_through: u16,
    /// The position in the tile.
    uv: [u8; 2],
    /// The column and row of the tile in the atlas.
    tile: [u8; 2],
}

/// The faces of a square part of the city.
pub struct Piece {
    /// Where the vertices count from in the city: x going east, z south, in
    /// blocks.
    pub origin: [f32; 2],
    /// Four for each face, counterclockwise as seen from the front.
    pub vertices: Vec<Vertex>,
}

/// Build the blocks of a city.
pub fn build(map: &Map, atlas: &TileAtlas) -> Result<Vec<Piece>, StyleError> {
    let pieces_per_side = MAP_SIDE / PIECE_SIDE;
    let mut pieces: Vec<Piece> = (0..pieces_per_side * pieces_per_side)
        .map(|index| Piece {
            origin: [index % pieces_per_side, index / pieces_per_side]
                .map(|position| (position * PIECE_SIDE) as f32 - MARGIN),
            vertices: Vec::new(),
        })
        .collect();
    for y in 0..=u8::MAX {
        for x in 0..=u8::MAX {
            let [piece_x, piece_y] = [x, y].map(|position| usize::from(position) / PIECE_SIDE);
            let piece = &mut pieces[piece_y * pieces_per_side + piece_x];
            for (height, block) in (0u8..).zip(map.column(x, y)) {
                let position = [
                    f32::from(x) - piece.origin[0],
                    f32::from(height),
                    f32::from(y) - piece.origin[1],
                ];
                piece.add_block(block, position, atlas)?;
            }
        }
    }
    pieces.retain(|piece| !piece.vertices.is_empty());
    Ok(pieces)
}

impl Piece {
    fn add_block(
        &mut self,
        block: &Block,
        position: [f32; 3],
        atlas: &TileAtlas,
    ) -> Result<(), StyleError> {
        let faces = block.faces;
        if faces.lid != 0 {
            let corners = rotate_tile(block.slope.lid(), block.lid_rotation);
            let tile = atlas.position(Tile::lid(faces.lid), block.lid_remap)?;
            self.add_face(corners, position, tile, block.flat);
        }
        for (side, number, opposite_side, opposite_number, mirrored) in [
            (
                Side::North,
                faces.top,
                Side::South,
                faces.bottom,
                block.flip_top_bottom,
            ),
            (
                Side::West,
                faces.left,
                Side::East,
                faces.right,
                block.flip_left_right,
            ),
        ] {
            let wall = |side| {
                let corners = block.slope.wall(side)?;
                Some(if mirrored {
                    mirror_tile(corners)
                } else {
                    corners
                })
            };
            let is_fence = block.flat && (opposite_number == number || opposite_number == 0);
            let opposite = if is_fence {
                (number, wall(side).map(|corners| back(corners, side)))
            } else {
                (opposite_number, wall(opposite_side))
            };
            for (number, corners) in [(number, wall(side)), opposite] {
                if let Some(corners) = corners.filter(|_| number != 0) {
                    let tile = atlas.position(Tile::side(number), 0)?;
                    self.add_face(corners, position, tile, block.flat);
                }
            }
        }
        Ok(())
    }

    fn add_face(
        &mut self,
        corners: [Corner; CORNERS_PER_FACE],
        block: [f32; 3],
        tile: [usize; 2],
        see_through: bool,
    ) {
        self.vertices.extend(corners.map(|corner| {
            Vertex {
                position: [
                    block[0] + corner.x,
                    block[1] + corner.height,
                    block[2] + corner.y,
                ]
                .map(|position| (position * POSITION_UNITS_PER_BLOCK) as u16),
                see_through: u16::from(see_through),
                uv: [corner.u, corner.v].map(|position| (position * UV_UNITS_PER_TILE) as u8),
                tile: tile.map(|position| position as u8),
            }
        }));
    }
}

/// The other side of a fence, which stands on the north or west edge of its
/// block. It is moved a little out of the block, so that a solid wall in the
/// same place covers it.
fn back(wall: [Corner; CORNERS_PER_FACE], side: Side) -> [Corner; CORNERS_PER_FACE] {
    let [x, y] = match side {
        Side::North => [0.0, -FENCE_OFFSET],
        Side::South => [0.0, FENCE_OFFSET],
        Side::West => [-FENCE_OFFSET, 0.0],
        Side::East => [FENCE_OFFSET, 0.0],
    };
    let mut corners = wall.map(|corner| Corner {
        x: corner.x + x,
        y: corner.y + y,
        ..corner
    });
    corners.reverse();
    corners
}

fn mirror_tile(wall: [Corner; CORNERS_PER_FACE]) -> [Corner; CORNERS_PER_FACE] {
    wall.map(|corner| Corner {
        u: 1.0 - corner.u,
        ..corner
    })
}

/// Turn a tile clockwise on its lid by a number of quarter turns.
fn rotate_tile(lid: [Corner; CORNERS_PER_FACE], quarter_turns: u8) -> [Corner; CORNERS_PER_FACE] {
    std::array::from_fn(|index| {
        // The corners go counterclockwise, so each takes the tile's next one.
        let source = lid[(index + usize::from(quarter_turns)) % CORNERS_PER_FACE];
        Corner {
            u: source.u,
            v: source.v,
            ..lid[index]
        }
    })
}
