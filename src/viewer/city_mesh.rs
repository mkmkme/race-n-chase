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
}

/// The faces of a square part of the city.
#[derive(Default)]
pub struct Piece {
    /// Four for each face, counterclockwise as seen from the front.
    pub vertices: Vec<Vertex>,
}

/// Build the opaque blocks of a city.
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
        if block.flat {
            return Ok(());
        }
        let faces = block.faces;
        if faces.lid != 0 {
            let corners = rotate_tile(block.slope.lid(), block.lid_rotation);
            let tile = atlas.position(Tile::lid(faces.lid), block.lid_remap)?;
            self.add_face(corners, origin, tile);
        }
        for (number, side, mirrored) in [
            (faces.top, Side::North, block.flip_top_bottom),
            (faces.bottom, Side::South, block.flip_top_bottom),
            (faces.left, Side::West, block.flip_left_right),
            (faces.right, Side::East, block.flip_left_right),
        ] {
            if number == 0 {
                continue;
            }
            if let Some(mut corners) = block.slope.wall(side) {
                if mirrored {
                    corners = corners.map(|corner| Corner {
                        u: 1.0 - corner.u,
                        ..corner
                    });
                }
                self.add_face(corners, origin, atlas.position(Tile::side(number), 0)?);
            }
        }
        Ok(())
    }

    fn add_face(
        &mut self,
        corners: [Corner; CORNERS_PER_FACE],
        origin: [f32; 3],
        tile: [usize; 2],
    ) {
        self.vertices.extend(corners.map(|corner| Vertex {
            position: [
                origin[0] + corner.x,
                origin[1] + corner.height,
                origin[2] + corner.y,
            ],
            uv: [corner.u, corner.v],
            tile: tile.map(|position| position as f32),
        }));
    }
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
