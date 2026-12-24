use glam::{Mat4, Quat, Vec3, Vec3Swizzles};
use miniquad::RenderingBackend;
use race_n_chase::map::Map;

use super::{
    fire::Fire,
    obstacles, pedestrian,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// How far inside a box somebody can be and still count as next to it, in
/// blocks. Turning positions to and fro is not exact.
const TOLERANCE: f32 = 0.001;

/// How far people keep away from the corners of a car that they walk around, in blocks.
const CORNER_CLEARANCE: f32 = 0.05;
/// How far away the cars can be that people walk around at once, in blocks.
const LONGEST_DETOUR: f32 = 2.0;
/// How much of its health a car loses by each bullet, as in OpenGTA.
const HEALTH_PER_BULLET: u8 = 5;
/// How long after an explosion near it a car explodes too, in seconds. Measured in a
/// video of the original game.
const FUSE_TIME: f32 = 0.4;

/// A car as something that is in the way and can be shot to pieces.
pub struct ParkedCar {
    /// Where its middle is, in blocks: x goes east, y up and z south.
    pub position: Vec3,
    rotation: Quat,
    /// Half of its size, before it is turned.
    half_size: Vec3,
    /// How far the middle of a pedestrian who touches the car is from its own,
    /// before the car is turned.
    extent: Vec3,
    /// A car without any is a wreck.
    health: u8,
    /// In how many seconds it explodes, if there was an explosion near it.
    fuse: Option<f32>,
    /// Burns on the wreck for a while.
    pub fire: Option<Fire>,
}

impl ParkedCar {
    /// `size` is in blocks, before the car is turned: x is its width, y its height
    /// and z its length.
    pub fn new(position: Vec3, rotation: Quat, size: Vec3, health: u8) -> Self {
        let half_size = size / 2.0;
        Self {
            position,
            rotation,
            half_size,
            extent: half_size + pedestrian::EXTENT,
            health,
            fuse: None,
            fire: None,
        }
    }

    /// Whether the car takes up the room at `position`.
    pub fn is_at(&self, position: Vec3) -> bool {
        self.to_local(position).abs().cmplt(self.half_size).all()
    }

    /// How far the car is from `position`, in blocks.
    pub fn distance(&self, position: Vec3) -> f32 {
        let outside = self.to_local(position).abs() - self.half_size;
        outside.max(Vec3::ZERO).length()
    }

    /// Returns whether that turned the car into a wreck.
    pub fn take_bullet(&mut self) -> bool {
        self.lose_health(HEALTH_PER_BULLET)
    }

    /// Returns whether that turned the car into a wreck.
    pub fn destroy(&mut self) -> bool {
        self.lose_health(self.health)
    }

    /// Let the car explode soon, unless it did already.
    pub fn light_fuse(&mut self) {
        if !self.is_wreck() {
            self.fuse.get_or_insert(FUSE_TIME);
        }
    }

    /// Get closer to the explosion by some seconds, if there is to be one. Returns
    /// whether that turned the car into a wreck.
    pub fn burn_fuse(&mut self, seconds: f32) -> bool {
        self.fuse
            .take_if(|fuse| {
                *fuse -= seconds;
                *fuse <= 0.0
            })
            .is_some()
            && self.destroy()
    }

    fn lose_health(&mut self, loss: u8) -> bool {
        let was_wreck = self.is_wreck();
        self.health = self.health.saturating_sub(loss);
        let is_destroyed = self.is_wreck() && !was_wreck;
        if is_destroyed {
            self.fire = Some(Fire::on_car());
        }
        is_destroyed
    }

    /// Burn on for some seconds. Returns whether the car burns or is about to.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.fire.take_if(|fire| !fire.advance(seconds));
        self.fire.is_some() || self.fuse.is_some()
    }

    pub fn is_wreck(&self) -> bool {
        self.health == 0
    }

    /// What is left of a level step that somebody at `position` takes. They slide
    /// along the sides of the car. Whoever is in it already can only get out.
    pub fn limit(&self, position: Vec3, step: Vec3) -> Vec3 {
        if !self.blocks(position, position + step) {
            return step;
        }
        let start = self.to_local(position);
        let mut end = self.to_local(position + step);
        if start.x.abs() >= self.extent.x - TOLERANCE {
            end.x = self.extent.x.copysign(start.x);
        } else if start.z.abs() >= self.extent.z - TOLERANCE {
            end.z = self.extent.z.copysign(start.z);
        } else {
            return Vec3::ZERO;
        }
        (self.rotation * (end - start)).with_y(0.0)
    }

    /// Whether the car keeps somebody from going straight from `start` to `end`.
    /// OpenGTA only stops steps towards the middle, so that nobody gets stuck,
    /// but that lets people in past the middle. Do so only if they are inside.
    pub fn blocks(&self, start: Vec3, end: Vec3) -> bool {
        let distance = |position| self.to_local(position).xz().length_squared();
        self.covers(end) && (!self.covers(start) || distance(end) < distance(start))
    }

    /// Whether somebody at `position` would touch the car.
    pub fn covers(&self, position: Vec3) -> bool {
        // Nearly all cars are far away, and this is much faster.
        position.distance_squared(self.position) < self.extent.length_squared()
            && self
                .to_local(position)
                .abs()
                .cmplt(self.extent - TOLERANCE)
                .all()
    }

    /// Whether somebody would touch the car on the straight way from `start` to `end`.
    fn is_between(&self, start: Vec3, end: Vec3) -> bool {
        // As in `covers`, most cars are too far away to need a closer look.
        let middle = start.midpoint(end).xz();
        let reach = self.extent.length() + start.distance(end) / 2.0;
        if middle.distance_squared(self.position.xz()) > reach * reach {
            return false;
        }
        let (start, end) = (self.to_local(start), self.to_local(end));
        let extent = self.extent - TOLERANCE;
        if start.y.abs() >= extent.y {
            return false;
        }
        // Which part of the way is between the front and the back, and the two sides.
        let (mut first, mut last) = (0.0_f32, 1.0_f32);
        for (start, end, extent) in [(start.x, end.x, extent.x), (start.z, end.z, extent.z)] {
            let way = end - start;
            if way == 0.0 {
                if start.abs() >= extent {
                    return false;
                }
                continue;
            }
            let (one, other) = ((-extent - start) / way, (extent - start) / way);
            first = first.max(one.min(other));
            last = last.min(one.max(other));
        }
        first < last
    }

    /// Just off the corners of the car, at the height of `position`.
    fn corners(&self, position: Vec3) -> [Vec3; 4] {
        let Vec3 { x, z, .. } = self.extent + CORNER_CLEARANCE;
        [(x, z), (x, -z), (-x, z), (-x, -z)]
            .map(|(x, z)| (self.position + self.rotation * Vec3::new(x, 0.0, z)).with_y(position.y))
    }

    /// Where somebody at `position` in the car gets who goes straight out on each side.
    fn exits(&self, position: Vec3) -> [Vec3; 4] {
        let Vec3 { x, z, .. } = self.extent + CORNER_CLEARANCE;
        let local = self.to_local(position);
        [
            local.with_x(x),
            local.with_x(-x),
            local.with_z(z),
            local.with_z(-z),
        ]
        .map(|exit| self.position + self.rotation * exit)
    }

    /// A position as seen from the middle of the car, before it is turned.
    fn to_local(&self, position: Vec3) -> Vec3 {
        self.rotation.inverse() * (position - self.position)
    }
}

/// The closest place to `position` that is neither on one of `cars` nor too close to a
/// wall.
pub fn beside(map: &Map, cars: &[ParkedCar], position: Vec3) -> Vec3 {
    let position = obstacles::keep_off_walls(map, position);
    let Some(car) = cars.iter().find(|car| car.covers(position)) else {
        return position;
    };
    car.exits(position)
        .into_iter()
        .chain(car.corners(position))
        .filter(|&place| {
            !cars.iter().any(|car| car.covers(place))
                && obstacles::is_free_of_walls(map, position, place)
        })
        .min_by(|a, b| a.distance(position).total_cmp(&b.distance(position)))
        .unwrap_or(position)
}

/// Where to go first to get from `start` to `end` on the shortest way around `cars`:
/// straight to the end, or to a corner of a car. `None` if there is no way.
pub fn way_around(map: &Map, cars: &[ParkedCar], start: Vec3, end: Vec3) -> Option<Vec3> {
    let is_clear = |start, end| !cars.iter().any(|car| car.is_between(start, end));
    if is_clear(start, end) {
        return Some(end);
    }
    let is_clear =
        |start, end| is_clear(start, end) && obstacles::is_free_of_walls(map, start, end);
    let corners: Vec<_> = cars
        .iter()
        .filter(|car| car.distance(start) < LONGEST_DETOUR)
        .flat_map(|car| car.corners(start))
        .map(|corner| obstacles::keep_off_walls(map, corner))
        .filter(|&corner| !cars.iter().any(|car| car.covers(corner)))
        .collect();
    // How far it is from each corner to the end, by way of the others.
    let mut lengths: Vec<_> = corners
        .iter()
        .map(|&corner| {
            if is_clear(corner, end) {
                corner.distance(end)
            } else {
                f32::INFINITY
            }
        })
        .collect();
    let mut has_changed = true;
    while has_changed {
        has_changed = false;
        for (index, &corner) in corners.iter().enumerate() {
            for (other_index, &other) in corners.iter().enumerate() {
                let length = corner.distance(other) + lengths[other_index];
                if length < lengths[index] && is_clear(corner, other) {
                    lengths[index] = length;
                    has_changed = true;
                }
            }
        }
    }
    corners
        .into_iter()
        .zip(lengths)
        .filter(|&(corner, length)| length.is_finite() && is_clear(start, corner))
        .map(|(corner, length)| (corner, start.distance(corner) + length))
        .min_by(|(_, length), (_, other)| length.total_cmp(other))
        .map(|(corner, _)| corner)
}

pub struct CarPainter(SpritePainter);

impl CarPainter {
    /// `sprites` has one for each car, then one for the wreck of each.
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        cars: &[ParkedCar],
    ) {
        for (index, car) in cars.iter().enumerate() {
            let sprite = if car.is_wreck() {
                cars.len() + index
            } else {
                index
            };
            self.0.draw(
                graphics,
                view_projection,
                sprite,
                car.position,
                car.rotation,
            );
        }
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
