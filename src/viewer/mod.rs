use glam::Vec3;
use main_error::MainResult;
use miniquad::{window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::{map::parse_map, style::parse_style};

mod camera;
mod city;
mod city_mesh;
mod tile_atlas;

use self::{camera::TopDownCamera, city::City, tile_atlas::TileAtlas};
use crate::{
    assets::Assets,
    window::{viewer_config, viewport, ResizeRedraw},
};

/// The cities of the game, as their map files are named.
pub const CITIES: [&str; 3] = ["NYC", "SANB", "MIAMI"];
const INITIAL_POSITION: Vec3 = Vec3::new(12.0, 12.0, 20.0);

pub fn run(city: &str) -> MainResult {
    let (atlas, pieces) = {
        let mut assets = Assets::new()?;
        let map_filename = format!("{city}.CMP");
        info!("loading map: {map_filename}");
        let map = parse_map(assets.open(&map_filename)?)?;
        let style_filename = format!("STYLE{:03}.G24", map.style_number);
        info!("loading style: {style_filename}");
        let style = parse_style(assets.open(&style_filename)?)?;
        let atlas = TileAtlas::new(&style)?;
        let pieces = city_mesh::build(&map, &atlas)?;
        (atlas, pieces)
    };

    miniquad::start(viewer_config("Viewer"), move || {
        let mut graphics = window::new_rendering_backend();
        let city = City::new(graphics.as_mut(), &atlas, &pieces);
        Box::new(Viewer {
            graphics,
            city,
            camera: TopDownCamera {
                position: INITIAL_POSITION,
            },
            resize_redraw: ResizeRedraw::default(),
        })
    });
    Ok(())
}

struct Viewer {
    graphics: Box<dyn RenderingBackend>,
    city: City,
    camera: TopDownCamera,
    resize_redraw: ResizeRedraw,
}

impl EventHandler for Viewer {
    fn update(&mut self) {}

    fn draw(&mut self) {
        let Some(viewport) = viewport() else {
            return;
        };
        let graphics = self.graphics.as_mut();
        let view_projection = self
            .camera
            .view_projection(viewport, graphics.info().backend);
        graphics.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        self.city.draw(graphics, view_projection);
        graphics.end_render_pass();
        graphics.commit_frame();
        self.resize_redraw.frame_drawn();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        self.resize_redraw.window_resized();
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, _repeat: bool) {
        let step = match key {
            KeyCode::Escape => {
                window::quit();
                return;
            }
            KeyCode::Left => Vec3::NEG_X,
            KeyCode::Right => Vec3::X,
            KeyCode::Up => Vec3::NEG_Z,
            KeyCode::Down => Vec3::Z,
            KeyCode::Equal => Vec3::Y,
            KeyCode::Minus => Vec3::NEG_Y,
            _ => return,
        };
        self.camera.position += step;
        window::schedule_update();
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.city.delete(self.graphics.as_mut());
    }
}
