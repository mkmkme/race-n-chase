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
const FENCE_OFFSET: f32 = 0.001;

// Miniquad's Metal backend only draws with 16-bit indices, which is why a city
// is in pieces.
const _: () = assert!(
    PIECE_SIDE * PIECE_SIDE * MAP_HEIGHT as usize * FACES_PER_BLOCK * CORNERS_PER_FACE
        <= u16::MAX as usize + 1
);

/// Positions have x going east, y up and z south, in blocks.
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    /// The position in the tile, from 0 to 1.
    pub uv: [f32; 2],
    /// The column and row of the tile in the atlas.
    pub tile: [f32; 2],
    /// 1 if the transparent pixels of the tile are holes, 0 if they are solid.
    pub see_through: f32,
}

/// The faces of a square part of the city.
#[derive(Default)]
pub struct Piece {
    /// Four for each face, counterclockwise as seen from the front.
    pub vertices: Vec<Vertex>,
}

/// Build the blocks of a city.
pub fn build(map: &Map, atlas: &TileAtlas) -> Result<Vec<Piece>, StyleError> {
    let pieces_per_side = MAP_SIDE / PIECE_SIDE;
    let mut pieces = Vec::new();
    pieces.resize_with(pieces_per_side * pieces_per_side, Piece::default);
    for y in 0..=u8::MAX {
        for x in 0..=u8::MAX {
            let [piece_x, piece_y] = [x, y].map(|position| usize::from(position) / PIECE_SIDE);
            let piece = &mut pieces[piece_y * pieces_per_side + piece_x];
            for (height, block) in (0u8..).zip(map.column(x, y)) {
                let origin = [x, height, y].map(f32::from);
                piece.add_block(block, origin, atlas)?;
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
        origin: [f32; 3],
        atlas: &TileAtlas,
    ) -> Result<(), StyleError> {
        let faces = block.faces;
        if faces.lid != 0 {
            let corners = rotate_tile(block.slope.lid(), block.lid_rotation);
            let tile = atlas.position(Tile::lid(faces.lid), block.lid_remap)?;
            self.add_face(corners, origin, tile, block.flat);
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
                    self.add_face(corners, origin, tile, block.flat);
                }
            }
        }
        Ok(())
    }

    fn add_face(
        &mut self,
        corners: [Corner; CORNERS_PER_FACE],
        origin: [f32; 3],
        tile: [usize; 2],
        see_through: bool,
    ) {
        self.vertices.extend(corners.map(|corner| Vertex {
            position: [
                origin[0] + corner.x,
                origin[1] + corner.height,
                origin[2] + corner.y,
            ],
            uv: [corner.u, corner.v],
            tile: tile.map(|position| position as f32),
            see_through: f32::from(see_through),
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
