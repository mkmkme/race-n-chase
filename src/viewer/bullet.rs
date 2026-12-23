use glam::{Mat4, Quat, Vec3};
use race_n_chase::map::Map;

use super::{
    flame, obstacles,
    parked_car::ParkedCar,
    pedestrian::{standing_height, Pedestrian},
    quad_mesh::{flat_quad, Quad, PIXELS_PER_BLOCK},
};
use crate::{
    color::Color,
    geometry::{Rect, Size},
};

/// In blocks per second, as in OpenGTA.
const SPEED: f32 = 10.0;
/// How long a bullet is there, in seconds, as in OpenGTA.
const LIFETIME: f32 = 1.0;
/// How far bullets fly before they look at the ground again, in blocks. It can
/// rise as much, and [`standing_height`] looks no further up.
const LONGEST_STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bullet,
    /// Destroys cars at once, and explodes wherever it ends.
    Rocket,
    /// Slower than a bullet and soon gone.
    Flame,
}

impl Kind {
    /// In blocks per second.
    fn speed(self) -> f32 {
        match self {
            Self::Bullet | Self::Rocket => SPEED,
            Self::Flame => flame::SPEED,
        }
    }

    /// In seconds.
    fn lifetime(self) -> f32 {
        match self {
            Self::Bullet | Self::Rocket => LIFETIME,
            Self::Flame => flame::LIFETIME,
        }
    }
}

/// What became of a bullet.
pub enum Outcome {
    Flying,
    Gone,
    /// It hit a wall or a wreck, neither of which it can harm.
    Blocked,
    /// It killed somebody at this position.
    Hit(Vec3),
    /// It hit the car at this position, which can take more.
    Damage(Vec3),
    /// It was the last one that the car at this position could take.
    Wreck(Vec3),
}

pub struct Bullet {
    pub kind: Kind,
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
    /// Counterclockwise from south, as seen from above, in radians.
    pub rotation: f32,
    /// In seconds.
    time_left: f32,
}

impl Bullet {
    /// As in OpenGTA.
    pub const COLOR: Color = Color::gray(0.2);

    pub fn new(kind: Kind, position: Vec3, rotation: f32) -> Self {
        Self {
            kind,
            position,
            rotation,
            time_left: kind.lifetime(),
        }
    }

    /// For how many seconds it has been there.
    pub fn age(&self) -> f32 {
        self.kind.lifetime() - self.time_left
    }

    /// Fly on for some seconds, up to a wall, a car or somebody alive, who is
    /// killed or catches fire.
    pub fn advance(
        &mut self,
        seconds: f32,
        map: &Map,
        people: &mut [Pedestrian],
        cars: &mut [ParkedCar],
    ) -> Outcome {
        let distance = seconds.min(self.time_left) * self.kind.speed();
        self.time_left -= seconds;
        let steps = (distance / LONGEST_STEP).ceil();
        let direction = Vec3::new(self.rotation.sin(), 0.0, self.rotation.cos());
        let step = direction * distance / steps.max(1.0);
        for _ in 0..steps as usize {
            let Some(position) = obstacles::fly(map, self.position, step) else {
                return Outcome::Blocked;
            };
            // Fly up slopes, but not down.
            let lowest = standing_height(position, map);
            self.position = position.with_y(position.y.max(lowest));
            let hit = people
                .iter_mut()
                .find(|person| person.is_alive() && person.is_at(self.position));
            if let Some(person) = hit {
                match self.kind {
                    Kind::Bullet => person.kill(direction),
                    Kind::Rocket => person.kill_and_burn(direction),
                    Kind::Flame => {
                        person.ignite(direction);
                        return Outcome::Gone;
                    }
                }
                return Outcome::Hit(person.position);
            }
            if let Some(car) = cars.iter_mut().find(|car| car.is_at(self.position)) {
                if car.is_wreck() {
                    return Outcome::Blocked;
                }
                let is_destroyed = match self.kind {
                    Kind::Bullet | Kind::Flame => car.take_bullet(),
                    Kind::Rocket => car.destroy(),
                };
                return if is_destroyed {
                    Outcome::Wreck(car.position)
                } else {
                    Outcome::Damage(car.position)
                };
            }
        }
        if self.time_left > 0.0 {
            Outcome::Flying
        } else {
            Outcome::Gone
        }
    }

    /// The shape of every bullet, around the origin.
    pub fn shape() -> Quad {
        // As in OpenGTA.
        let side = 0.05 * PIXELS_PER_BLOCK;
        let size = Size {
            width: side,
            height: side,
        };
        let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
        flat_quad(Vec3::ZERO, Quat::IDENTITY, size, uv)
    }

    /// Moves [`Self::shape`] to where the bullet is.
    pub fn transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.rotation), self.position)
    }
}
