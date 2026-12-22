use glam::{
    camera::rh::{proj, view},
    Mat4, Vec3,
};
use miniquad::Backend;
use race_n_chase::map::{MAP_HEIGHT, MAP_SIDE};

use crate::geometry::Size;

/// Looks straight down on the city, so that all of it fills the left of the
/// window. All blocks are the same size, however high they are.
pub fn view_projection(viewport: Size, backend: Backend) -> Mat4 {
    // The two disagree on the range of depths.
    let orthographic = match backend {
        Backend::OpenGl => proj::opengl::orthographic,
        Backend::Metal => proj::directx::orthographic,
    };
    let blocks_per_point = MAP_SIDE as f32 / viewport.width.min(viewport.height);
    // A block away from the highest and the lowest one.
    let height = (MAP_HEIGHT + 1) as f32;
    orthographic(
        0.0,
        viewport.width * blocks_per_point,
        -viewport.height * blocks_per_point,
        0.0,
        0.0,
        height + 1.0,
    ) * view::look_to_mat4(Vec3::Y * height, Vec3::NEG_Y, Vec3::NEG_Z)
}
