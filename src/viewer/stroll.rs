use std::collections::{HashSet, VecDeque};

use glam::Vec3;
use log::debug;
use race_n_chase::{
    map::{Block, BlockKind, Map},
    slope::Side,
};

use super::{
    obstacles,
    parked_car::{way_around, ParkedCar},
    pedestrian::{standing_height, ELEVATION},
    random_below,
};

/// One in how many times people turn off where they could also go straight on.
const TURN_ODDS: usize = 8;
/// How far to each side of the middle of the pavement people walk at most, in
/// hundredths of a block. Any further and walls get in their way.
const LARGEST_OFFSET: usize = 25;
/// How much higher or lower the next block can be where it begins, in blocks.
const LARGEST_STEP: f32 = 0.2;
/// How many blocks people look at for the nearest pavement.
const LARGEST_SEARCH: usize = 500;
/// How many blocks people look ahead for a place to run to.
const LONGEST_FLIGHT: usize = 12;
/// How close people come to where they are strolling before they go on to the next
/// place, in blocks, as in OpenGTA.
const ARRIVAL_DISTANCE: f32 = 0.19;

/// A walk along the pavement that never ends. Elsewhere, it leads to the nearest
/// pavement first.
pub struct Stroll {
    from: Place,
    to: Place,
    /// The side of `from` that leads to `to`.
    side: Side,
    /// Where in each block they walk, from its middle.
    offset: Vec3,
    /// The pavement that they had to leave, as no other is next to it. They do not go
    /// back there before they have been on another.
    dead_end: Option<Place>,
}

impl Stroll {
    /// Starts at `position` on the ground, unless nobody walks there.
    pub fn start(map: &Map, position: Vec3) -> Option<Self> {
        let place = Place::at(map, position)?;
        let offset = || (random_below(2 * LARGEST_OFFSET + 1) as f32) / 100.0;
        let largest = LARGEST_OFFSET as f32 / 100.0;
        Some(Self {
            from: place,
            to: place,
            side: Side::ALL[random_below(Side::ALL.len())],
            offset: Vec3::new(offset() - largest, 0.0, offset() - largest),
            dead_end: None,
        })
    }

    /// Where to walk straight to from `position`. `None` if they have arrived or cannot
    /// get there.
    pub fn next_position(&self, map: &Map, cars: &[ParkedCar], position: Vec3) -> Option<Vec3> {
        let destination = self.spot(self.to, map, cars)?.with_y(position.y);
        if destination.distance(position) < ARRIVAL_DISTANCE {
            return None;
        }
        way_around(map, cars, position, destination)
    }

    /// Where they walk in a block: as close to their offset as the cars there let them.
    fn spot(&self, place: Place, map: &Map, cars: &[ParkedCar]) -> Option<Vec3> {
        let middle = place.standing_position(map)?;
        let is_free = |offset: &Vec3| !cars.iter().any(|car| car.covers(middle + offset));
        if is_free(&self.offset) {
            return Some(middle + self.offset);
        }
        let largest = LARGEST_OFFSET as f32 / 100.0;
        let xs = [self.offset.x, -largest, largest];
        let zs = [self.offset.z, -largest, largest];
        xs.into_iter()
            .flat_map(|x| zs.map(|z| Vec3::new(x, 0.0, z)))
            .filter(is_free)
            .min_by(|a, b| {
                let distance = |offset: &Vec3| offset.distance(self.offset);
                distance(a).total_cmp(&distance(b))
            })
            .map(|offset| middle + offset)
    }

    /// Whether somebody at `position` in the block that they walk to can get from one
    /// block to the next.
    fn is_way(
        &self,
        map: &Map,
        cars: &[ParkedCar],
        position: Vec3,
        from: Place,
        to: Place,
    ) -> bool {
        let start = if from == self.to {
            Some(position)
        } else {
            self.spot(from, map, cars)
        };
        start
            .zip(self.spot(to, map, cars))
            .is_some_and(|(start, end)| way_around(map, cars, start, end).is_some())
    }

    /// Choose the next block for somebody at `position`.
    pub fn go_on(&mut self, map: &Map, cars: &[ParkedCar], position: Vec3) {
        let is_way = |from, to| self.is_way(map, cars, position, from, to);
        let next = if self.to.is_pavement(map) {
            self.next_pavement(map, is_way)
        } else {
            None
        };
        let dead_end = if self.to.is_pavement(map) {
            next.is_none().then_some(self.to)
        } else {
            self.dead_end
        };
        let next = next.or_else(|| self.to.step_to_pavement(map, dead_end, is_way));
        if self.dead_end != dead_end && next.is_some() {
            if let Some(Place { x, y, .. }) = dead_end {
                debug!("somebody leaves the single block of pavement at {x}, {y}");
            }
        }
        self.dead_end = dead_end;
        self.go_to(next);
    }

    /// Choose the next block for somebody at `position` on the way to where `danger` is
    /// furthest away, on pavement or not. Stay there if this is the place. The way gets
    /// no closer to the danger than `clearance`, in blocks.
    pub fn flee(
        &mut self,
        map: &Map,
        cars: &[ParkedCar],
        position: Vec3,
        danger: Vec3,
        clearance: f32,
    ) {
        let next = self.to.step_away(map, danger, |from, to| {
            to.distance(danger) >= clearance && self.is_way(map, cars, position, from, to)
        });
        self.go_to(next);
    }

    /// Go on to the block that a side leads to, if there is one.
    fn go_to(&mut self, next: Option<(Side, Place)>) {
        if let Some((side, to)) = next {
            self.from = self.to;
            self.to = to;
            self.side = side;
        }
    }

    /// The next block of pavement and the side that leads there: mostly straight on,
    /// and back only if there is no other.
    fn next_pavement(
        &self,
        map: &Map,
        is_way: impl Fn(Place, Place) -> bool,
    ) -> Option<(Side, Place)> {
        let back = self.side.opposite();
        let next = |side| {
            if self.to.is_walled(map, side) {
                return None;
            }
            let place = self.to.neighbour(map, side)?;
            (place.is_pavement(map) && is_way(self.to, place)).then_some((side, place))
        };
        let ahead = next(self.side);
        let mut turns: Vec<_> = Side::ALL
            .into_iter()
            .filter(|&side| side != self.side && side != back)
            .filter_map(next)
            .collect();
        let goes_ahead = turns.is_empty() || random_below(TURN_ODDS) != 0;
        match ahead.filter(|_| goes_ahead) {
            None if turns.is_empty() => next(back),
            None => Some(turns.swap_remove(random_below(turns.len()))),
            ahead => ahead,
        }
    }

    /// Walk back to the last block, as something is in the way.
    pub fn turn_back(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
        self.side = self.side.opposite();
    }
}

/// Whether somebody who comes to the ground below `position` can walk on to other
/// pavement. Cars do not count.
pub fn leads_on(map: &Map, position: Vec3) -> bool {
    let position = position.with_y(standing_height(position, map));
    Place::at(map, position)
        .and_then(|place| place.step_to_pavement(map, Some(place), |_, _| true))
        .is_some()
}

/// A block that people can walk on.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    x: u8,
    y: u8,
    /// How many blocks are below it.
    level: u8,
}

impl Place {
    fn at(map: &Map, position: Vec3) -> Option<Self> {
        let level = position.y as u8;
        // At the top of a slope, people are already as high as the next level.
        [level, level.saturating_sub(1)]
            .map(|level| Self {
                x: position.x as u8,
                y: position.z as u8,
                level,
            })
            .into_iter()
            .find(|place| {
                place
                    .ground_at(map, position.x.fract(), position.z.fract())
                    .is_some_and(|ground| (ground - position.y).abs() <= LARGEST_STEP)
            })
    }

    /// The middle of the block, without its height.
    fn middle(self) -> Vec3 {
        Vec3::new(f32::from(self.x) + 0.5, 0.0, f32::from(self.y) + 0.5)
    }

    /// Where somebody in the middle of the block is.
    fn standing_position(self, map: &Map) -> Option<Vec3> {
        let ground = self.ground_at(map, 0.5, 0.5)?;
        Some(self.middle().with_y(ground + ELEVATION))
    }

    /// How far the middle of the block is from `position`. The height does not count.
    fn distance(self, position: Vec3) -> f32 {
        self.middle().distance(position.with_y(0.0))
    }

    fn block(self, map: &Map) -> Option<&Block> {
        map.column(self.x, self.y)
            .nth(self.level.into())
            .filter(|block| {
                matches!(
                    block.kind,
                    BlockKind::Pavement | BlockKind::Road | BlockKind::Field
                )
            })
    }

    fn is_pavement(self, map: &Map) -> bool {
        self.block(map)
            .is_some_and(|block| block.kind == BlockKind::Pavement)
    }

    /// The first block on the shortest way to pavement other than `dead_end` and the side
    /// that leads there, if there is any near. `is_way` tells whether one can get from a block to
    /// the next.
    fn step_to_pavement(
        self,
        map: &Map,
        dead_end: Option<Self>,
        is_way: impl Fn(Self, Self) -> bool,
    ) -> Option<(Side, Self)> {
        let mut seen = HashSet::from([self]);
        let mut queue = VecDeque::from([(self, None)]);
        while let Some((place, first_step)) = queue.pop_front() {
            if place.is_pavement(map) && Some(place) != dead_end {
                return first_step;
            }
            if seen.len() > LARGEST_SEARCH {
                return None;
            }
            for (side, next) in place.steps(map) {
                if !seen.contains(&next) && is_way(place, next) {
                    seen.insert(next);
                    queue.push_back((next, first_step.or(Some((side, next)))));
                }
            }
        }
        None
    }

    /// The first block on the shortest way to the place in reach that is furthest away
    /// from `danger`, and the side that leads there, unless this is the place already.
    /// `is_way` tells whether one can get from a block to the next.
    fn step_away(
        self,
        map: &Map,
        danger: Vec3,
        is_way: impl Fn(Self, Self) -> bool,
    ) -> Option<(Side, Self)> {
        let mut furthest = (self.distance(danger), None);
        let mut seen = HashSet::from([self]);
        let mut queue = VecDeque::from([(self, None, 0)]);
        while let Some((place, first_step, length)) = queue.pop_front() {
            let distance = place.distance(danger);
            if distance > furthest.0 {
                furthest = (distance, first_step);
            }
            if length == LONGEST_FLIGHT {
                continue;
            }
            for (side, next) in place.steps(map) {
                if !seen.contains(&next) && is_way(place, next) {
                    seen.insert(next);
                    queue.push_back((next, first_step.or(Some((side, next))), length + 1));
                }
            }
        }
        furthest.1
    }

    /// The blocks that one can walk on to from this one, and the sides that lead there.
    fn steps(self, map: &Map) -> impl Iterator<Item = (Side, Self)> + '_ {
        Side::ALL
            .into_iter()
            .filter(move |&side| !self.is_walled(map, side))
            .filter_map(move |side| Some((side, self.neighbour(map, side)?)))
    }

    /// Whether a wall keeps people in the middle of the block from leaving it on one
    /// side.
    fn is_walled(self, map: &Map, side: Side) -> bool {
        self.standing_position(map)
            .is_some_and(|position| obstacles::is_blocked(map, position, side))
    }

    /// The block that goes on beyond one side, which can be a level higher or
    /// lower next to a slope.
    fn neighbour(self, map: &Map, side: Side) -> Option<Self> {
        let (east, south) = match side {
            Side::North => (0, -1),
            Side::South => (0, 1),
            Side::West => (-1, 0),
            Side::East => (1, 0),
        };
        let x = self.x.checked_add_signed(east)?;
        let y = self.y.checked_add_signed(south)?;
        let height = self.height_at(map, side)?;
        (self.level.saturating_sub(1)..=self.level + 1)
            .map(|level| Self { x, y, level })
            .find(|place| {
                place
                    .height_at(map, side.opposite())
                    .is_some_and(|other| (other - height).abs() <= LARGEST_STEP)
            })
    }

    /// How high the ground is at a point of the block, from 0 to 1.
    fn ground_at(self, map: &Map, x: f32, y: f32) -> Option<f32> {
        let ground = self.block(map)?.ground_at(x, y)?;
        Some(f32::from(self.level) + ground)
    }

    /// How high the ground is in the middle of one side.
    fn height_at(self, map: &Map, side: Side) -> Option<f32> {
        let (x, y) = match side {
            Side::North => (0.5, 0.0),
            Side::South => (0.5, 1.0),
            Side::West => (0.0, 0.5),
            Side::East => (1.0, 0.5),
        };
        self.ground_at(map, x, y)
    }
}

#[cfg(test)]
mod tests {
    use race_n_chase::map::{parse_map, MAP_SIDE};

    use super::*;

    const WATER: u8 = 1;
    const PAVEMENT: u8 = 3;
    const FIELD: u8 = 4;

    /// A map of one kind of block on the ground with some blocks of pavement.
    fn map_with_pavement(kind: u8, pavement: &[(usize, usize)]) -> Map {
        map_with_walls(kind, pavement, &[])
    }

    /// The same, but some of the blocks of pavement have a wall in the east.
    fn map_with_walls(kind: u8, pavement: &[(usize, usize)], walled: &[(usize, usize)]) -> Map {
        const VERSION: u32 = 331;
        const LOCATIONS_SIZE: usize = 6 * 6 * 3;
        // Each is a column with five empty blocks above one block.
        let columns = [5_u16, 0, 5, 1, 5, 2].map(u16::to_le_bytes).concat();
        let blocks = [(kind, 0), (PAVEMENT, 0), (PAVEMENT, 1)]
            .map(|(kind, east)| [kind << 4, 0, 0, 0, east, 0, 0, 0])
            .concat();

        let sizes = [0, 0, columns.len() as u32, blocks.len() as u32, 0];
        let mut bytes = VERSION.to_le_bytes().to_vec();
        bytes.extend([1, 1, 0, 0]);
        bytes.extend(sizes.iter().flat_map(|size| size.to_le_bytes()));
        for y in 0..MAP_SIDE {
            for x in 0..MAP_SIDE {
                let offset: u32 = if walled.contains(&(x, y)) {
                    8
                } else if pavement.contains(&(x, y)) {
                    4
                } else {
                    0
                };
                bytes.extend(offset.to_le_bytes());
            }
        }
        bytes.extend(columns);
        bytes.extend(blocks);
        bytes.extend([0; LOCATIONS_SIZE]);
        parse_map(bytes.as_slice()).unwrap()
    }

    /// The blocks that somebody visits who starts in the middle of one.
    fn visit(map: &Map, (x, y): (usize, usize), count: usize) -> Vec<(usize, usize)> {
        let mut position = Vec3::new(x as f32 + 0.5, ELEVATION, y as f32 + 0.5);
        let mut stroll = Stroll::start(map, position).unwrap();
        (0..count)
            .map(|_| {
                stroll.go_on(map, &[], position);
                position = stroll.next_position(map, &[], position).unwrap_or(position);
                (position.x as usize, position.z as usize)
            })
            .collect()
    }

    #[test]
    fn leaves_single_block_of_pavement() {
        let (start, other) = ((100, 100), (104, 101));
        let map = map_with_pavement(FIELD, &[start, other]);
        let visited = visit(&map, start, 10);
        // Straight there, then back, as there is nothing else.
        assert_eq!(visited[4], other);
        assert_eq!(visited[9], start);
    }

    #[test]
    fn stays_on_pavement() {
        let pavement = [(100, 100), (101, 100), (102, 100)];
        let map = map_with_pavement(FIELD, &pavement);
        let visited = visit(&map, pavement[0], 100);
        assert!(visited.iter().all(|place| pavement.contains(place)));
        assert!(pavement.iter().all(|place| visited.contains(place)));
    }

    #[test]
    fn walks_around_wall() {
        let (west, east) = ((100, 100), (101, 100));
        let pavement = [west, east, (100, 101), (101, 101)];
        let map = map_with_walls(FIELD, &pavement, &[west]);
        let visited = visit(&map, west, 100);
        assert!(visited.contains(&east));
        assert!(visited
            .windows(2)
            .all(|pair| pair != [west, east] && pair != [east, west]));
    }

    #[test]
    fn finds_closed_in_pavement() {
        let position = Vec3::new(100.5, 0.0, 100.5);
        let pavement = [(100, 100), (104, 101)];
        assert!(leads_on(&map_with_pavement(FIELD, &pavement), position));
        assert!(!leads_on(&map_with_pavement(WATER, &pavement), position));
    }
}
