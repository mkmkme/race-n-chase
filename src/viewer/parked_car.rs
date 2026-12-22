use glam::{Mat4, Quat, Vec3, Vec3Swizzles};
use miniquad::RenderingBackend;

use super::{
    pedestrian,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// How far inside a box somebody can be and still count as next to it, in
/// blocks. Turning positions to and fro is not exact.
const TOLERANCE: f32 = 0.001;

/// A car as something that is in the way.
pub struct ParkedCar {
    /// Where its middle is, in blocks: x goes east, y up and z south.
    position: Vec3,
    rotation: Quat,
    /// Half of its size, before it is turned.
    half_size: Vec3,
    /// How far the middle of a pedestrian who touches the car is from its own,
    /// before the car is turned.
    extent: Vec3,
}

impl ParkedCar {
    /// `size` is in blocks, before the car is turned: x is its width, y its height
    /// and z its length.
    pub fn new(position: Vec3, rotation: Quat, size: Vec3) -> Self {
        let half_size = size / 2.0;
        Self {
            position,
            rotation,
            half_size,
            extent: half_size + pedestrian::EXTENT,
        }
    }

    /// Whether the car takes up the room at `position`.
    pub fn is_at(&self, position: Vec3) -> bool {
        self.to_local(position).abs().cmplt(self.half_size).all()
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
        let (start, end) = (self.to_local(start), self.to_local(end));
        let is_inside = |position: Vec3| position.abs().cmplt(self.extent - TOLERANCE).all();
        is_inside(end)
            && (!is_inside(start) || end.xz().length_squared() < start.xz().length_squared())
    }

    /// A position as seen from the middle of the car, before it is turned.
    fn to_local(&self, position: Vec3) -> Vec3 {
        self.rotation.inverse() * (position - self.position)
    }
}

pub struct CarPainter(SpritePainter);

impl CarPainter {
    /// `sprites` has one for each car.
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        cars: &[ParkedCar],
    ) {
        for (sprite, car) in cars.iter().enumerate() {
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
