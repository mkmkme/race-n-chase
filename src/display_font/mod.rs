use main_error::MainResult;
use miniquad::{window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::font::{Font, FontParser};

use crate::{
    assets::Assets,
    font_renderer::FontRenderer,
    geometry::{Point, Size},
    textured_quad::TexturedQuad,
    window::{viewer_config, HEIGHT, WIDTH},
};

const TEXT: &str = "HELLO 1234567890 Hello !";
const TEXT_POSITION: Point = Point::new(5.0, 50.0);

pub fn run() -> MainResult {
    let font = {
        let mut parser = FontParser::from_reader(Assets::new()?.open("F_MTEXT.FON")?);
        Font::new(&mut parser)?
    };

    miniquad::start(viewer_config("Display Font"), move || {
        let mut graphics = window::new_rendering_backend();
        let quad = TexturedQuad::new(graphics.as_mut());
        let label = FontRenderer::new(graphics.as_mut(), font, TEXT);
        Box::new(DisplayFont {
            graphics,
            quad,
            label,
        })
    });
    Ok(())
}

struct DisplayFont {
    graphics: Box<dyn RenderingBackend>,
    quad: TexturedQuad,
    label: FontRenderer,
}

impl EventHandler for DisplayFont {
    fn update(&mut self) {}

    fn draw(&mut self) {
        let graphics = self.graphics.as_mut();
        graphics.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        let viewport = Size {
            width: WIDTH as f32,
            height: HEIGHT as f32,
        };
        self.label
            .draw(graphics, &self.quad, viewport, TEXT_POSITION);
        graphics.end_render_pass();
        graphics.commit_frame();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        window::schedule_update();
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, _repeat: bool) {
        if key == KeyCode::Escape {
            window::quit();
        }
    }
}

impl Drop for DisplayFont {
    fn drop(&mut self) {
        self.label.delete(self.graphics.as_mut());
        self.quad.delete(self.graphics.as_mut());
    }
}
