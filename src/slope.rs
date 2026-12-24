//! The shapes of blocks. A block is a cube whose top may be a slope, which
//! its walls then reach up to.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    North,
    South,
    West,
    East,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::North, Self::South, Self::West, Self::East];

    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// The ends of this side as x and y, the left one first, looking at the
    /// block from outside.
    fn ends(self) -> [(f32, f32); 2] {
        match self {
            Self::North => [(1.0, 0.0), (0.0, 0.0)],
            Self::South => [(0.0, 1.0), (1.0, 1.0)],
            Self::West => [(0.0, 0.0), (0.0, 1.0)],
            Self::East => [(1.0, 1.0), (1.0, 0.0)],
        }
    }
}

/// A corner of a block's face: where it is in the block, and in the face's
/// tile, both from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// From west to east.
    pub x: f32,
    /// From north to south.
    pub y: f32,
    /// From the bottom of the block to its top.
    pub height: f32,
    /// From the left of the tile to its right.
    pub u: f32,
    /// From the top of the tile to its bottom.
    pub v: f32,
}

/// The number that a map stores for the shape of a block's top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slope(u8);

/// What a slope number stands for.
struct Incline {
    low: f32,
    high: f32,
    /// The side that the high edge is on.
    up: Side,
}

impl Slope {
    /// Returns `None` for numbers that stand for no shape.
    pub fn new(number: u8) -> Option<Self> {
        (number <= 44).then_some(Self(number))
    }

    pub fn is_flat(self) -> bool {
        self.0 == 0
    }

    /// The numbers come in runs that climb a block in 2, 8 or 1 steps, one run
    /// for each side.
    fn incline(self) -> Incline {
        let (index, steps) = match self.0 {
            0 => {
                return Incline {
                    low: 1.0,
                    high: 1.0,
                    up: Side::North,
                }
            }
            number @ 1..=8 => (number - 1, 2),
            number @ 9..=40 => (number - 9, 8),
            number => (number - 41, 1),
        };
        let height = |step: u8| f32::from(step) / f32::from(steps);
        let step = index % steps;
        Incline {
            low: height(step),
            high: height(step + 1),
            up: Side::ALL[usize::from(index / steps)],
        }
    }

    /// How high the top is at a point of the block, all from 0 to 1.
    pub fn height_at(self, x: f32, y: f32) -> f32 {
        let Incline { low, high, up } = self.incline();
        let climbed = match up {
            Side::North => 1.0 - y,
            Side::South => y,
            Side::West => 1.0 - x,
            Side::East => x,
        };
        low + (high - low) * climbed
    }

    /// The top of the block, counterclockwise as seen from above.
    pub fn lid(self) -> [Corner; 4] {
        [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)].map(|(x, y)| Corner {
            x,
            y,
            height: self.height_at(x, y),
            u: x,
            v: y,
        })
    }

    /// A wall of the block, counterclockwise as seen from outside. The slope
    /// cuts off its tile rather than squeeze it. There is no wall below an
    /// edge that is at the bottom of the block.
    ///
    /// The game's maps expect the east walls of slopes 41 and 42, which rise to
    /// the north and south over a whole block, to mirror their tiles.
    pub fn wall(self, side: Side) -> Option<[Corner; 4]> {
        let [left, right] = side.ends();
        let mirrored = side == Side::East && matches!(self.0, 41 | 42);
        let corner = |(x, y), u, height| Corner {
            x,
            y,
            height,
            u: if mirrored { 1.0 - u } else { u },
            v: 1.0 - height,
        };
        let left_height = self.height_at(left.0, left.1);
        let right_height = self.height_at(right.0, right.1);
        (left_height > 0.0 || right_height > 0.0).then(|| {
            [
                corner(right, 1.0, right_height),
                corner(left, 0.0, left_height),
                corner(left, 0.0, 0.0),
                corner(right, 1.0, 0.0),
            ]
        })
    }
}

impl fmt::Display for Slope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
