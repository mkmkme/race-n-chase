use miniquad::{
    conf::{AppleGfxApi, Conf, Platform},
    window,
};

use crate::geometry::Size;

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
