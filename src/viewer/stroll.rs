use glam::Vec3;
use race_n_chase::{
    map::{Block, BlockKind, Map},
    slope::Side,
};

use super::random_below;

/// One in how many times people turn off where they could also go straight on.
const TURN_ODDS: usize = 8;
/// How far to each side of the middle of the pavement people walk at most, in
/// hundredths of a block. Any further and walls get in their way.
const LARGEST_OFFSET: usize = 25;
/// How much higher or lower the next block can be where it begins, in blocks.
const LARGEST_STEP: f32 = 0.2;

/// A walk along the pavement that never ends.
pub struct Stroll {
    from: Place,
    to: Place,
    /// The side of `from` that leads to `to`.
    side: Side,
    /// Where in each block they walk, from its middle.
    offset: Vec3,
}

impl Stroll {
    /// Starts at `position` on the ground, if there is pavement.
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
        Vec3::new(f32::from(self.to.x) + 0.5, 0.0, f32::from(self.to.y) + 0.5) + self.offset
    }

    /// Choose the next block after the destination: mostly straight on, and back
    /// only if there is no other.
    pub fn go_on(&mut self, map: &Map) {
        let back = self.side.opposite();
        let next = |side| Some((side, self.to.neighbour(map, side)?));
        let ahead = next(self.side);
        let mut turns: Vec<_> = Side::ALL
            .into_iter()
            .filter(|&side| side != self.side && side != back)
            .filter_map(next)
            .collect();
        let goes_ahead = turns.is_empty() || random_below(TURN_ODDS) != 0;
        let choice = match ahead.filter(|_| goes_ahead) {
            None if turns.is_empty() => next(back),
            None => Some(turns.swap_remove(random_below(turns.len()))),
            ahead => ahead,
        };
        if let Some((side, to)) = choice {
            self.from = self.to;
            self.to = to;
            self.side = side;
        }
    }

    /// Walk back to the last block, as something is in the way.
    pub fn turn_back(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
        self.side = self.side.opposite();
    }
}

/// A block of pavement.
#[derive(Clone, Copy)]
struct Place {
    x: u8,
    y: u8,
    /// How many blocks are below it.
    level: u8,
}

impl Place {
    fn at(map: &Map, position: Vec3) -> Option<Self> {
        let place = Self {
            x: position.x as u8,
            y: position.z as u8,
            level: position.y as u8,
        };
        place.block(map).map(|_| place)
    }

    fn block(self, map: &Map) -> Option<&Block> {
        map.column(self.x, self.y)
            .nth(self.level.into())
            .filter(|block| block.kind == BlockKind::Pavement)
    }

    /// The pavement that goes on beyond one side, which can be a level higher or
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

    /// How high the pavement is in the middle of one side.
    fn height_at(self, map: &Map, side: Side) -> Option<f32> {
        let (x, y) = match side {
            Side::North => (0.5, 0.0),
            Side::South => (0.5, 1.0),
            Side::West => (0.0, 0.5),
            Side::East => (1.0, 0.5),
        };
        let ground = self.block(map)?.ground_at(x, y)?;
        Some(f32::from(self.level) + ground)
    }
}
