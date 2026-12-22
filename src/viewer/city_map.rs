use glam::{
    camera::rh::{proj, view},
    Mat4, Vec2, Vec3,
};
use miniquad::{Backend, RenderingBackend};
use race_n_chase::map::{Location, LocationKind, MAP_HEIGHT, MAP_SIDE};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    line::Lines,
};

/// The width and height of a marker in points, as in OpenGTA.
const MARKER_SIZE: f32 = 10.0;

/// Looks straight down on the city, so that all of it fills the left of the
/// window. All blocks are the same size, however high they are.
pub fn view_projection(viewport: Size, backend: Backend) -> Mat4 {
    // The two disagree on the range of depths.
    let orthographic = match backend {
        Backend::OpenGl => proj::opengl::orthographic,
        Backend::Metal => proj::directx::orthographic,
    };
    let blocks_per_point = points_per_block(viewport).recip();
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

/// Mark the police stations, hospitals and fire stations.
pub fn draw_markers(
    graphics: &mut dyn RenderingBackend,
    lines: &Lines,
    viewport: Size,
    locations: &[Location],
) {
    let points_per_block = points_per_block(viewport);
    for Location { kind, position } in locations {
        let color = match kind {
            LocationKind::Police => Color::from_rgb8(40, 90, 255),
            LocationKind::Hospital => Color::from_rgb8(230, 30, 30),
            LocationKind::Fire => Color::from_rgb8(255, 160, 0),
            LocationKind::Unknown(_) => continue,
        };
        // The middle of the block, from the top-left corner of the window.
        let [x, y] =
            [position.x, position.y].map(|position| (f32::from(position) + 0.5) * points_per_block);
        let marker = Rect::new(
            x - MARKER_SIZE / 2.0,
            viewport.height - y - MARKER_SIZE / 2.0,
            MARKER_SIZE,
            MARKER_SIZE,
        );
        lines.fill_rect(graphics, viewport, marker, color);
        lines.draw_rect(graphics, viewport, marker, Color::BLACK);
    }
}

/// The place in the city shown at `point`, in blocks to the east and south, or
/// `None` next to the map.
pub fn position_at(viewport: Size, point: Point) -> Option<Vec2> {
    let position = Vec2::new(point.x, viewport.height - point.y) / points_per_block(viewport);
    let in_map = 0.0..MAP_SIDE as f32;
    (in_map.contains(&position.x) && in_map.contains(&position.y)).then_some(position)
}

fn points_per_block(viewport: Size) -> f32 {
    viewport.width.min(viewport.height) / MAP_SIDE as f32
}
