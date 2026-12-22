use glam::Vec3;
use race_n_chase::map::{Block, Map};

use super::quad_mesh::{Quad, Vertex};

/// The size of an arrow in blocks.
const LENGTH: f32 = 0.6;
const WIDTH: f32 = 0.2;
/// How far arrows are above the ground, in blocks, as in OpenGTA.
const ELEVATION: f32 = 0.1;

/// Arrows for the ways that traffic may go, which point to the top of their
/// quads.
pub fn build(map: &Map) -> Vec<Quad> {
    let mut arrows = Vec::new();
    for y in 0..=u8::MAX {
        for x in 0..=u8::MAX {
            for (height, block) in (0u8..).zip(map.column(x, y)) {
                let corner = Vec3::new(x.into(), height.into(), y.into());
                let directions = block.directions;
                arrows.extend(
                    [
                        (directions.up, Vec3::NEG_Z),
                        (directions.down, Vec3::Z),
                        (directions.left, Vec3::NEG_X),
                        (directions.right, Vec3::X),
                    ]
                    .into_iter()
                    .filter(|(allowed, _)| *allowed)
                    .map(|(_, forwards)| arrow(block, corner, forwards)),
                );
            }
        }
    }
    arrows
}

/// An arrow in the middle of a block, whose lowest corner is at `corner`.
fn arrow(block: &Block, corner: Vec3, forwards: Vec3) -> Quad {
    let right = forwards.cross(Vec3::Y);
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|[u, v]| {
        let mut position =
            Vec3::new(0.5, 0.0, 0.5) + right * (u - 0.5) * WIDTH + forwards * (0.5 - v) * LENGTH;
        // The space above a road is a block without a slope.
        let ground = if block.slope.is_flat() {
            0.0
        } else {
            block.slope.height_at(position.x, position.z)
        };
        position.y = ground + ELEVATION;
        Vertex {
            position: (corner + position).to_array(),
            uv: [u, v],
        }
    })
}
