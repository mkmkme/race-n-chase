use std::f32::consts::{FRAC_PI_4, SQRT_2};

use glam::{
    camera::rh::{proj, view},
    Mat4, Vec3,
};
use miniquad::Backend;
use race_n_chase::map::Map;

use crate::geometry::Size;

const VERTICAL_FOV: f32 = 60.0;
const NEAR_PLANE: f32 = 0.1;
/// Reaches from any corner of a city to the opposite one.
const FAR_PLANE: f32 = 400.0;

/// In radians for each point that the mouse moves.
const MOUSE_SENSITIVITY: f32 = 0.01;
/// How far up or down the camera can look, just short of straight.
const MAX_PITCH: f32 = 85.0_f32.to_radians();
/// In blocks per second.
const FLYING_SPEED: f32 = 5.0;
/// In blocks per second. The camera sinks rather than accelerates.
const FALLING_SPEED: f32 = 2.5;
/// In radians per second.
const ORBITING_SPEED: f32 = 0.6;
/// How far in front of the camera the point that it circles is, in blocks.
const ORBIT_RADIUS: f32 = SQRT_2;
/// How fast the camera goes up or down after what it follows, in blocks per
/// second. In OpenGTA this depends on the frame rate: at 500 fps it is as fast.
const FOLLOWING_SPEED: f32 = 2.0;
/// How close the camera gets to the ground, in blocks.
const GROUND_CLEARANCE: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Straight down on the city, with north at the top of the window.
    TopDown,
    /// Wherever the mouse points the camera.
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flight {
    Forwards,
    Backwards,
}

pub struct Camera {
    pub view: View,
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
    pub flight: Option<Flight>,
    /// Whether the camera circles the point in front of it.
    pub orbiting: bool,
    /// Whether the camera sinks to the ground and moves along it.
    pub gravity: bool,
    /// Clockwise from east, in radians.
    yaw: f32,
    /// Up from the horizon, in radians.
    pitch: f32,
}

impl Camera {
    /// Starts out looking straight down. The free view looks south-east.
    pub fn new(position: Vec3) -> Self {
        Self {
            view: View::TopDown,
            position,
            flight: None,
            orbiting: false,
            gravity: false,
            yaw: FRAC_PI_4,
            pitch: -(1.0 / SQRT_2).atan(),
        }
    }

    pub fn view_projection(&self, viewport: Size, backend: Backend) -> Mat4 {
        // The two disagree on the range of depths.
        let perspective = match backend {
            Backend::OpenGl => proj::opengl::perspective,
            Backend::Metal => proj::directx::perspective,
        };
        let aspect_ratio = viewport.width / viewport.height;
        let (direction, up) = match self.view {
            View::TopDown => (Vec3::NEG_Y, Vec3::NEG_Z),
            View::Free => (self.direction(), Vec3::Y),
        };
        perspective(
            VERTICAL_FOV.to_radians(),
            aspect_ratio,
            NEAR_PLANE,
            FAR_PLANE,
        ) * view::look_to_mat4(self.position, direction, up)
    }

    pub fn sight(&self, viewport: Size) -> Sight {
        // The backends only disagree on the depth, which does not matter here.
        Sight::new(self.view_projection(viewport, Backend::OpenGl))
    }

    /// Turn the free view by how far the mouse moved to the right and down.
    pub fn turn(&mut self, right: f32, down: f32) {
        self.yaw += right * MOUSE_SENSITIVITY;
        self.pitch = (self.pitch - down * MOUSE_SENSITIVITY).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Move the free view on by some seconds. Returns whether it did move.
    pub fn advance(&mut self, seconds: f32, map: &Map) -> bool {
        if self.view == View::TopDown {
            return false;
        }
        let before = (self.position, self.yaw);
        if let Some(flight) = self.flight {
            let direction = if self.gravity {
                self.heading()
            } else {
                self.direction()
            };
            let distance = seconds * FLYING_SPEED;
            self.position += match flight {
                Flight::Forwards => direction * distance,
                Flight::Backwards => -direction * distance,
            };
        }
        if self.orbiting {
            let centre = self.position + self.heading() * ORBIT_RADIUS;
            self.yaw += seconds * ORBITING_SPEED;
            self.position = centre - self.heading() * ORBIT_RADIUS;
        }
        let ground = map.ground_below(self.position.x, self.position.z, self.position.y);
        if self.gravity {
            self.position.y -= seconds * FALLING_SPEED;
        }
        self.position.y = self.position.y.max(ground + GROUND_CLEARANCE);
        before != (self.position, self.yaw)
    }

    /// Go to `target` in some seconds: at once across the city, but only slowly up
    /// or down. Returns whether the camera did move.
    pub fn follow(&mut self, target: Vec3, seconds: f32) -> bool {
        let before = self.position;
        self.position = target
            .with_y(before.y)
            .move_towards(target, seconds * FOLLOWING_SPEED);
        before != self.position
    }

    /// Where the free view looks.
    pub fn direction(&self) -> Vec3 {
        self.heading() * self.pitch.cos() + Vec3::Y * self.pitch.sin()
    }

    /// Where the free view looks, ignoring how far up or down.
    fn heading(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }
}

/// What a camera sees.
pub struct Sight {
    view_projection: Mat4,
}

impl Sight {
    pub fn new(view_projection: Mat4) -> Self {
        Self { view_projection }
    }

    /// Whether a box around `middle` may be in view. `half_size` is how far it reaches
    /// in each direction. Boxes that are close to a corner of the view can count too.
    pub fn reaches(&self, middle: Vec3, half_size: Vec3) -> bool {
        let [x, y, w] = [0, 1, 3].map(|row| self.view_projection.row(row));
        // Each of these is negative on the outside of one edge of the view.
        [w + x, w - x, w + y, w - y].into_iter().all(|edge| {
            let furthest_inside = half_size.dot(edge.truncate().abs());
            edge.dot(middle.extend(1.0)) + furthest_inside >= 0.0
        })
    }
}
