use glam::Vec3;
use race_n_chase::{
    map::{Block, Map, MAP_SIDE},
    slope::Side,
};

use super::{parked_car::ParkedCar, pedestrian::ELEVATION};

/// How far pedestrians stay away from what is in their way, in blocks, as in
/// OpenGTA.
const CLEARANCE: f32 = 0.2;
/// How high something has to be above the ground to be in the way, in blocks.
const STEP_HEIGHT: f32 = 0.3;
/// How far inside a block its edges are looked at from, in blocks.
const EDGE_OFFSET: f32 = 0.001;
/// How much closer to a wall a way can lead, in blocks. Its steps are not exact.
const TOLERANCE: f32 = 0.001;

/// The walls that one can walk through or under: signs, gantries and poles.
/// OpenGTA has only the list for style 1, which it uses for all of them, though
/// the same numbers are doors and fences elsewhere. It lacks 103 and 194.
fn is_passable(style_number: u8, tile: u8) -> bool {
    let passable: &[u8] = match style_number {
        1 => &[10, 20, 97, 103, 109, 110, 115, 116, 155, 156, 157, 158, 194],
        2 => &[9, 21, 58, 126, 184, 193],
        3 => &[70, 123, 140, 148, 166, 171, 197],
        _ => &[],
    };
    passable.contains(&tile)
}

/// How far somebody at `position` gets who takes `step` along the ground. They
/// slide along what is in their way.
pub fn walk(map: &Map, cars: &[ParkedCar], position: Vec3, step: Vec3) -> Vec3 {
    let step = cars
        .iter()
        .fold(step, |step, car| car.limit(position, step));
    let end = move_along_walls(map, CLEARANCE, position, step);
    // Sliding along one thing can lead into another.
    if cars.iter().any(|car| car.blocks(position, end)) {
        return position;
    }
    end
}

/// The closest place to `position` that is as far from the walls around its block as
/// people stay.
pub fn keep_off_walls(map: &Map, position: Vec3) -> Vec3 {
    let (x, z) = (position.x.floor(), position.z.floor());
    let mut place = position;
    if is_blocked(map, position, Side::West) {
        place.x = place.x.max(x + CLEARANCE);
    }
    if is_blocked(map, position, Side::East) {
        place.x = place.x.min(x + 1.0 - CLEARANCE);
    }
    if is_blocked(map, position, Side::North) {
        place.z = place.z.max(z + CLEARANCE);
    }
    if is_blocked(map, position, Side::South) {
        place.z = place.z.min(z + 1.0 - CLEARANCE);
    }
    place
}

/// Whether no wall is in the way of somebody who walks straight from `start` to `end`.
pub fn is_free_of_walls(map: &Map, start: Vec3, end: Vec3) -> bool {
    // Each step only looks at the walls of the block that it starts in.
    let count = (start.distance(end) / CLEARANCE).ceil().max(1.0);
    let step = (end - start) / count;
    (0..count as usize).all(|index| {
        let position = start + step * index as f32;
        let end = position + step;
        move_along_walls(map, CLEARANCE, position, step).abs_diff_eq(end, TOLERANCE)
    })
}

/// Where a bullet gets that flies on by `step`, which has to be shorter than a
/// block, unless a wall stops it.
pub fn fly(map: &Map, position: Vec3, step: Vec3) -> Option<Vec3> {
    let end = position + step;
    (move_along_walls(map, 0.0, position, step) == end).then_some(end)
}

/// Take a step, but stay `clearance` blocks away from walls.
fn move_along_walls(map: &Map, clearance: f32, position: Vec3, step: Vec3) -> Vec3 {
    let mut end = position;
    let block = end.x.floor();
    end.x += step.x;
    if step.x > 0.0 && end.x > block + 1.0 - clearance && is_blocked(map, position, Side::East) {
        end.x = position.x.max(block + 1.0 - clearance);
    } else if step.x < 0.0 && end.x < block + clearance && is_blocked(map, position, Side::West) {
        end.x = position.x.min(block + clearance);
    }

    let position = end;
    let block = end.z.floor();
    end.z += step.z;
    if step.z > 0.0 && end.z > block + 1.0 - clearance && is_blocked(map, position, Side::South) {
        end.z = position.z.max(block + 1.0 - clearance);
    } else if step.z < 0.0 && end.z < block + clearance && is_blocked(map, position, Side::North) {
        end.z = position.z.min(block + clearance);
    }
    end
}

/// Whether something keeps somebody at `position` from leaving their block on
/// one side.
pub fn is_blocked(map: &Map, position: Vec3, side: Side) -> bool {
    let (column_x, column_y) = (position.x.floor(), position.z.floor());
    let (x, y) = (position.x - column_x, position.z - column_y);
    // Where they get to the edge, seen from this block and from the next.
    let (here, there, [east, south]) = match side {
        Side::North => ([x, 0.0], [x, 1.0], [0.0, -1.0]),
        Side::South => ([x, 1.0], [x, 0.0], [0.0, 1.0]),
        Side::West => ([0.0, y], [1.0, y], [-1.0, 0.0]),
        Side::East => ([1.0, y], [0.0, y], [1.0, 0.0]),
    };
    let ground = map.ground_below(
        column_x + here[0].clamp(EDGE_OFFSET, 1.0 - EDGE_OFFSET),
        column_y + here[1].clamp(EDGE_OFFSET, 1.0 - EDGE_OFFSET),
        position.y,
    );
    // They may be above the ground there, about to fall.
    let height = ground.max(position.y - ELEVATION) + STEP_HEIGHT;
    let level = height.floor();
    let height = height - level;

    let is_wall = |block: &Block, side, [x, y]: [f32; 2]| {
        block.slope.height_at(x, y) > height
            && block
                .wall(side)
                .is_some_and(|tile| !is_passable(map.style_number, tile))
    };
    let block_here = block_at(map, column_x, column_y, level);
    let block_there = block_at(map, column_x + east, column_y + south, level);
    block_here.is_some_and(|block| is_wall(block, side, here))
        || block_there.is_some_and(|block| {
            is_wall(block, side.opposite(), there)
                || block
                    .ground_at(there[0], there[1])
                    .is_some_and(|ground| ground > height)
        })
}

fn block_at(map: &Map, x: f32, y: f32, level: f32) -> Option<&Block> {
    let in_map = 0.0..MAP_SIDE as f32;
    if !in_map.contains(&x) || !in_map.contains(&y) {
        return None;
    }
    map.column(x as u8, y as u8).nth(level as usize)
}
