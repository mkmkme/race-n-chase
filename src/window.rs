use miniquad::conf::{AppleGfxApi, Conf, Platform};

pub const WIDTH: i32 = 640;
pub const HEIGHT: i32 = 480;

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
