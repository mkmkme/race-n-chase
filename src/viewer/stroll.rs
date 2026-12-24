use std::collections::{HashSet, VecDeque};

use glam::Vec3;
use race_n_chase::{
    map::{Block, BlockKind, Map},
    slope::Side,
};

use super::{obstacles, pedestrian::ELEVATION, random_below};

/// One in how many times people turn off where they could also go straight on.
const TURN_ODDS: usize = 8;
/// How far to each side of the middle of the pavement people walk at most, in
/// hundredths of a block. Any further and walls get in their way.
const LARGEST_OFFSET: usize = 25;
/// How much higher or lower the next block can be where it begins, in blocks.
const LARGEST_STEP: f32 = 0.2;
/// How many blocks people look at for the nearest pavement.
const LARGEST_SEARCH: usize = 500;

/// A walk along the pavement that never ends. Elsewhere, it leads to the nearest
/// pavement first.
pub struct Stroll {
    from: Place,
    to: Place,
    /// The side of `from` that leads to `to`.
    side: Side,
    /// Where in each block they walk, from its middle.
    offset: Vec3,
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
        })
    }

    /// Where to walk next. The height does not count.
    pub fn destination(&self) -> Vec3 {
        self.to.middle() + self.offset
    }

    /// Choose the next block after the destination.
    pub fn go_on(&mut self, map: &Map) {
        let next = if self.to.is_pavement(map) {
            self.next_pavement(map)
        } else {
            self.to.step_to_pavement(map)
        };
        self.go_to(next);
    }

    /// Choose the next block after the destination as far away from `danger` as
    /// possible, on pavement or not, and back only if there is no other.
    pub fn flee(&mut self, map: &Map, danger: Vec3) {
        let is_back = |side| self.from != self.to && side == self.side.opposite();
        let next = Side::ALL
            .into_iter()
            .filter(|&side| !self.to.is_walled(map, side))
            .filter_map(|side| Some((side, self.to.neighbour(map, side)?)))
            .max_by(|(side, place), (other_side, other)| {
                is_back(*other_side)
                    .cmp(&is_back(*side))
                    .then(place.distance(danger).total_cmp(&other.distance(danger)))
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
    fn next_pavement(&self, map: &Map) -> Option<(Side, Place)> {
        let back = self.side.opposite();
        let next = |side| {
            let place = self.to.neighbour(map, side)?;
            place.is_pavement(map).then_some((side, place))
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

    /// The first block on the shortest way to pavement and the side that leads there,
    /// if there is any pavement near.
    fn step_to_pavement(self, map: &Map) -> Option<(Side, Self)> {
        let mut seen = HashSet::from([self]);
        let mut queue = VecDeque::from([(self, None)]);
        while let Some((place, first_step)) = queue.pop_front() {
            if place.is_pavement(map) {
                return first_step;
            }
            if seen.len() > LARGEST_SEARCH {
                return None;
            }
            for side in Side::ALL {
                if place.is_walled(map, side) {
                    continue;
                }
                if let Some(next) = place.neighbour(map, side) {
                    if seen.insert(next) {
                        queue.push_back((next, first_step.or(Some((side, next)))));
                    }
                }
            }
        }
        None
    }

    /// Whether a wall keeps people in the middle of the block from leaving it on one
    /// side.
    fn is_walled(self, map: &Map, side: Side) -> bool {
        self.ground_at(map, 0.5, 0.5).is_some_and(|ground| {
            obstacles::is_blocked(map, self.middle().with_y(ground + ELEVATION), side)
        })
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
