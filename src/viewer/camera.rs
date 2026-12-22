use glam::{
    camera::rh::{proj, view},
    Mat4, Vec3,
};
use miniquad::Backend;

use crate::geometry::Size;

const VERTICAL_FOV: f32 = 60.0;
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 250.0;

/// Looks straight down on the city, with north at the top of the window.
pub struct TopDownCamera {
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
}

impl TopDownCamera {
    pub fn view_projection(&self, viewport: Size, backend: Backend) -> Mat4 {
        // The two disagree on the range of depths.
        let perspective = match backend {
            Backend::OpenGl => proj::opengl::perspective,
            Backend::Metal => proj::directx::perspective,
        };
        let aspect_ratio = viewport.width / viewport.height;
        perspective(
            VERTICAL_FOV.to_radians(),
            aspect_ratio,
            NEAR_PLANE,
            FAR_PLANE,
        ) * view::look_to_mat4(self.position, Vec3::NEG_Y, Vec3::NEG_Z)
    }
}
