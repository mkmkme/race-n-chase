use glam::Vec3;
use main_error::MainResult;
use miniquad::{date, window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::{
    map::{parse_map, Map},
    style::parse_style,
};

mod camera;
mod city;
mod city_mesh;
mod objects;
mod outlines;
mod placed_objects;
mod quad_mesh;
mod sprite_atlas;
mod tile_animations;
mod tile_atlas;

use self::{
    camera::{Camera, Flight, View},
    city::City,
    objects::Objects,
    outlines::{OutlinePainter, Outlines},
    placed_objects::PlacedObjects,
    tile_animations::TileAnimations,
    tile_atlas::TileAtlas,
};
use crate::{
    assets::Assets,
    color::Color,
    window::{viewer_config, viewport, ResizeRedraw},
};

/// The cities of the game, as their map files are named.
pub const CITIES: [&str; 3] = ["NYC", "SANB", "MIAMI"];
const INITIAL_POSITION: Vec3 = Vec3::new(12.0, 12.0, 20.0);
/// How long the first frame of a movement is taken to be, in seconds.
const FIRST_FRAME_TIME: f64 = 1.0 / 60.0;
/// Longer frames, in seconds, slow the camera down rather than make it jump.
const LONGEST_FRAME_TIME: f64 = 0.1;

pub fn run(city: &str) -> MainResult {
    let (map, atlas, animations, pieces, placed_objects) = {
        let mut assets = Assets::new()?;
        let map_filename = format!("{city}.CMP");
        info!("loading map: {map_filename}");
        let map = parse_map(assets.open(&map_filename)?)?;
        let style_filename = format!("STYLE{:03}.G24", map.style_number);
        info!("loading style: {style_filename}");
        let style = parse_style(assets.open(&style_filename)?)?;
        let atlas = TileAtlas::new(&style)?;
        let animations = TileAnimations::new(&style, &atlas)?;
        let pieces = city_mesh::build(&map, &atlas)?;
        let placed_objects = PlacedObjects::new(&map, &style)?;
        (map, atlas, animations, pieces, placed_objects)
    };

    miniquad::start(viewer_config("Viewer"), move || {
        let mut graphics = window::new_rendering_backend();
        let city = City::new(graphics.as_mut(), &atlas, &pieces);
        let objects = Objects::new(graphics.as_mut(), &placed_objects);
        let outline_painter = OutlinePainter::new(graphics.as_mut());
        let PlacedObjects {
            sprite_borders,
            bounding_boxes,
            ..
        } = placed_objects;
        Box::new(Viewer {
            graphics,
            city,
            objects,
            outline_painter,
            bounding_boxes: Outlines::hidden(bounding_boxes, Color::BOUNDING_BOX),
            texture_borders: Outlines::hidden(sprite_borders, Color::TEXTURE_BORDER),
            animations,
            started: date::now(),
            map,
            camera: Camera::new(INITIAL_POSITION),
            last_moved: None,
            resize_redraw: ResizeRedraw::default(),
        })
    });
    Ok(())
}

struct Viewer {
    graphics: Box<dyn RenderingBackend>,
    city: City,
    objects: Objects,
    outline_painter: OutlinePainter,
    bounding_boxes: Outlines,
    texture_borders: Outlines,
    animations: TileAnimations,
    started: f64,
    map: Map,
    camera: Camera,
    /// When the camera last moved by itself, unless it has come to rest.
    last_moved: Option<f64>,
    resize_redraw: ResizeRedraw,
}

impl Viewer {
    fn set_view(&mut self, view: View) {
        self.camera.view = view;
        window::set_cursor_grab(view == View::Free);
    }
}

impl EventHandler for Viewer {
    fn update(&mut self) {
        let now = date::now();
        let elapsed = self
            .last_moved
            .map_or(FIRST_FRAME_TIME, |last_moved| now - last_moved)
            .clamp(0.0, LONGEST_FRAME_TIME);
        let moved = self.camera.advance(elapsed as f32, &self.map);
        self.last_moved = moved.then_some(now);
        let Self {
            graphics,
            city,
            animations,
            ..
        } = self;
        animations.update(now - self.started, |position, pixels| {
            city.replace_tile(graphics.as_mut(), position, pixels);
        });
        if moved || !self.animations.is_empty() {
            // The event loop blocks, so keep it running while things move.
            window::schedule_update();
        }
    }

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
        self.objects.draw(graphics, view_projection);
        for outlines in [&self.bounding_boxes, &self.texture_borders] {
            self.outline_painter
                .draw(graphics, view_projection, outlines);
        }
        graphics.end_render_pass();
        graphics.commit_frame();
        self.resize_redraw.frame_drawn();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        self.resize_redraw.window_resized();
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, repeat: bool) {
        match key {
            KeyCode::Escape => {
                window::quit();
                return;
            }
            KeyCode::Left => self.camera.position += Vec3::NEG_X,
            KeyCode::Right => self.camera.position += Vec3::X,
            KeyCode::Up => self.camera.position += Vec3::NEG_Z,
            KeyCode::Down => self.camera.position += Vec3::Z,
            KeyCode::Equal => self.camera.position += Vec3::Y,
            KeyCode::Minus => self.camera.position += Vec3::NEG_Y,
            KeyCode::X => self.set_view(View::Free),
            KeyCode::Z => self.set_view(View::TopDown),
            KeyCode::W => self.camera.flight = Some(Flight::Forwards),
            KeyCode::S => self.camera.flight = Some(Flight::Backwards),
            KeyCode::F2 if !repeat => self.bounding_boxes.toggle(self.graphics.as_mut()),
            KeyCode::F3 if !repeat => self.texture_borders.toggle(self.graphics.as_mut()),
            KeyCode::R if !repeat => self.camera.orbiting = !self.camera.orbiting,
            KeyCode::G if !repeat => self.camera.gravity = !self.camera.gravity,
            _ => return,
        }
        window::schedule_update();
    }

    fn key_up_event(&mut self, key: KeyCode, _modifiers: KeyMods) {
        if matches!(key, KeyCode::W | KeyCode::S) {
            self.camera.flight = None;
        }
    }

    fn raw_mouse_motion(&mut self, right: f32, down: f32) {
        if self.camera.view == View::Free {
            self.camera.turn(right, down);
            window::schedule_update();
        }
    }

    // On macOS, Miniquad sends these two when the window loses and gains the
    // focus. Another window gets the mouse then, and the release of any key.
    fn window_minimized_event(&mut self) {
        self.camera.flight = None;
        window::set_cursor_grab(false);
    }

    fn window_restored_event(&mut self) {
        window::set_cursor_grab(self.camera.view == View::Free);
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.city.delete(self.graphics.as_mut());
        self.objects.delete(self.graphics.as_mut());
        self.bounding_boxes.delete(self.graphics.as_mut());
        self.texture_borders.delete(self.graphics.as_mut());
        self.outline_painter.delete(self.graphics.as_mut());
    }
}
