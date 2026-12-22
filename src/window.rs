use miniquad::{
    conf::{AppleGfxApi, Conf, Platform},
    window,
};

use crate::geometry::{Point, Size};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 480;

/// The current size of the window in points, or `None` if it has no area to
/// draw on.
pub fn viewport() -> Option<Size> {
    let (width, height) = window::screen_size();
    let size = Size {
        width: width / window::dpi_scale(),
        height: height / window::dpi_scale(),
    };
    (size.width > 0.0 && size.height > 0.0).then_some(size)
}

/// A viewport to draw text in, which makes it grow with the window. The pixels of
/// a font only stay even if each covers a whole number of those on the screen,
/// so the text grows in steps.
pub fn text_viewport(viewport: Size) -> Size {
    let dpi_scale = window::dpi_scale();
    let growth = (viewport.width / WIDTH as f32).min(viewport.height / HEIGHT as f32);
    let scale = ((growth * dpi_scale).floor() / dpi_scale).max(1.0);
    Size {
        width: viewport.width / scale,
        height: viewport.height / scale,
    }
}

/// Where the mouse is, given its position in an event: in pixels, measured from
/// the top-left corner.
pub fn mouse_position(viewport: Size, x: f32, y: f32) -> Point {
    let dpi_scale = window::dpi_scale();
    Point::new(x / dpi_scale, viewport.height - y / dpi_scale)
}

/// Redraws the window after a resize.
///
/// Miniquad's Metal backend still draws the first frame after a resize into a
/// surface of the old size, and the blocking event loop draws no other, so
/// ask for a second one.
#[derive(Default)]
pub struct ResizeRedraw {
    pending: bool,
}

impl ResizeRedraw {
    pub fn window_resized(&mut self) {
        self.pending = true;
        window::schedule_update();
    }

    /// Returns whether another frame has to follow, which this asks for.
    pub fn frame_drawn(&mut self) -> bool {
        let pending = std::mem::take(&mut self.pending);
        if pending {
            window::schedule_update();
        }
        pending
    }
}

pub fn viewer_config(title: &str) -> Conf {
    Conf {
        window_title: title.to_owned(),
        window_width: WIDTH,
        window_height: HEIGHT,
        platform: Platform {
            apple_gfx_api: AppleGfxApi::Metal,
            blocking_event_loop: true,
            ..Platform::default()
        },
        ..Conf::default()
    }
}
