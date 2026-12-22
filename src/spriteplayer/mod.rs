use std::{io, ops::RangeInclusive};

use main_error::MainResult;
use miniquad::{date, window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::{
    font::{Font, FontParser},
    g24parser::{G24Parser, G24Sprites, SpriteType},
};

mod line;

use self::line::Lines;
use crate::{
    assets::Assets,
    color::Color,
    font_renderer::FontRenderer,
    geometry::{Point, Rect, Size},
    sprite_cache::SpriteCache,
    textured_quad::TexturedQuad,
    window::viewer_config,
};

const INITIAL_CAMERA_HEIGHT: f32 = 5.0;
const ZOOM_STEP: f32 = 0.5;
const PED_ELEVATION: f32 = 0.01;
const VERTICAL_FOV: f32 = 60.0;
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 250.0;
const PIXELS_PER_WORLD_UNIT: f32 = 64.0;
/// OpenGTA's pedestrian box: `OBox` halves the `{0.5, 0.5, 0.5}` it is given.
const PED_EXTENT: [f32; 3] = [0.25, 0.25, 0.25];
const TEXTURE_BORDER_COLOR: Color = Color::from_rgb8(202, 31, 123);
/// OpenGTA sets no colour for the bounding box, so it keeps GL's current
/// colour, which the texture border resets to white after every use.
const BOUNDING_BOX_COLOR: Color = Color::WHITE;
/// OpenGTA translates to (10, 10) before drawing the label.
const LABEL_POSITION: Point = Point::new(10.0, 10.0);
/// Seconds between frames while playing, as in OpenGTA.
const PLAYBACK_STEP: f64 = 0.2;

pub fn run(style_filename: &str) -> MainResult {
    let (sprites, first_index, bitmap, font) = {
        let mut assets = Assets::new()?;
        let sprites = G24Parser::from_reader(assets.open(style_filename)?).parse_sprites()?;
        if sprites.sprite_numbers.count_by_type(SpriteType::Ped) == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{style_filename} contains no pedestrian sprites"),
            )
            .into());
        }
        let index = sprites.sprite_numbers.reindex(0, SpriteType::Ped);
        let font = Font::new(&mut FontParser::from_reader(assets.open("F_MTEXT.FON")?));
        let bitmap = SpriteCache::load_bitmap(&sprites, index)?;
        (sprites, index, bitmap, font)
    };

    miniquad::start(viewer_config("Spriteplayer"), move || {
        let mut graphics = window::new_rendering_backend();
        let quad = TexturedQuad::new(graphics.as_mut());
        let lines = Lines::new(graphics.as_mut());
        let cache = SpriteCache::new(graphics.as_mut(), first_index, &bitmap);
        let label = FontRenderer::new(graphics.as_mut(), font, &label_text(SpriteType::Ped, 0));
        Box::new(SpritePlayer {
            graphics,
            quad,
            lines,
            sprites,
            cache,
            sprite_type: SpriteType::Ped,
            frame_offset: 0,
            background: Color::WHITE,
            camera_height: INITIAL_CAMERA_HEIGHT,
            bounding_box: false,
            texture_border: false,
            first_frame: 0,
            last_frame: 0,
            playback: None,
            label,
        })
    });
    Ok(())
}

fn label_text(sprite_type: SpriteType, offset: u16) -> String {
    format!("{} offset {offset}", sprite_type.name())
}

struct SpritePlayer {
    graphics: Box<dyn RenderingBackend>,
    quad: TexturedQuad,
    lines: Lines,
    sprites: G24Sprites,
    cache: SpriteCache,
    sprite_type: SpriteType,
    frame_offset: u16,
    background: Color,
    camera_height: f32,
    bounding_box: bool,
    texture_border: bool,
    first_frame: u16,
    last_frame: u16,
    playback: Option<Playback>,
    label: FontRenderer,
}

struct Playback {
    frame: u16,
    last_step: f64,
}

impl SpritePlayer {
    fn select_frame(&mut self, sprite_type: SpriteType, offset: u16) -> MainResult {
        self.load_frame(sprite_type, offset)?;
        self.label
            .set_text(self.graphics.as_mut(), &label_text(sprite_type, offset));
        let category_changed = sprite_type != self.sprite_type;
        self.sprite_type = sprite_type;
        self.frame_offset = offset;
        if category_changed && self.playback.is_some() {
            // The old frames may not exist in the new category.
            self.play_frame(self.first_playback_frame())?;
        }
        window::schedule_update();
        Ok(())
    }

    fn load_frame(&mut self, sprite_type: SpriteType, offset: u16) -> MainResult {
        let index = self.sprites.sprite_numbers.reindex(offset, sprite_type);
        self.cache
            .load(self.graphics.as_mut(), &self.sprites, index)
    }

    /// The frames F5 and F6 chose that the current category has. A last frame
    /// before the first one plays the first frame alone, as in OpenGTA.
    fn playback_range(&self) -> Option<RangeInclusive<u16>> {
        let count = self.sprites.sprite_numbers.count_by_type(self.sprite_type);
        (self.first_frame < count)
            .then(|| self.first_frame..=self.last_frame.clamp(self.first_frame, count - 1))
    }

    /// With nothing to play, playback shows the selected frame.
    fn first_playback_frame(&self) -> u16 {
        self.playback_range()
            .map_or(self.frame_offset, |range| *range.start())
    }

    fn next_playback_frame(&self, frame: u16) -> u16 {
        match self.playback_range() {
            Some(range) if range.contains(&frame) && frame < *range.end() => frame + 1,
            _ => self.first_playback_frame(),
        }
    }

    fn play_frame(&mut self, frame: u16) -> MainResult {
        self.load_frame(self.sprite_type, frame)?;
        self.playback = Some(Playback {
            frame,
            last_step: date::now(),
        });
        Ok(())
    }

    fn displayed_frame(&self) -> u16 {
        self.playback
            .as_ref()
            .map_or(self.frame_offset, |playback| playback.frame)
    }
}

impl EventHandler for SpritePlayer {
    fn update(&mut self) {
        let Some(playback) = &self.playback else {
            return;
        };
        if date::now() - playback.last_step >= PLAYBACK_STEP {
            let frame = self.next_playback_frame(playback.frame);
            if let Err(error) = self.play_frame(frame) {
                error!("{error:?}");
                self.playback = None;
            }
        }
        // The event loop blocks, so keep it running while playing.
        window::schedule_update();
    }

    fn draw(&mut self) {
        let (width, height) = window::screen_size();
        let width = width / window::dpi_scale();
        let height = height / window::dpi_scale();
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let viewport = Size { width, height };
        let frame = self.displayed_frame();
        let graphics = self.graphics.as_mut();
        let Color {
            red,
            green,
            blue,
            alpha,
        } = self.background;
        graphics.begin_default_pass(PassAction::clear_color(red, green, blue, alpha));

        // The camera looks straight down, so each horizontal plane reduces to
        // a uniform scale, and the clip planes apply to a whole plane at once.
        let scale_at = |depth: f32| {
            (NEAR_PLANE..=FAR_PLANE).contains(&depth).then(|| {
                let visible_world_height = 2.0 * depth * (VERTICAL_FOV.to_radians() / 2.0).tan();
                height / (visible_world_height * PIXELS_PER_WORLD_UNIT)
            })
        };
        let depth = self.camera_height - PED_ELEVATION;

        let sprite_rect = scale_at(depth).map(|scale| {
            let index = self.sprites.sprite_numbers.reindex(frame, self.sprite_type);
            let sprite = self.cache.get(index).expect("displayed frame is loaded");
            let size = Size {
                width: sprite.size.width * scale,
                height: sprite.size.height * scale,
            };
            let rect = Rect::centered(size, viewport);
            self.quad.draw(graphics, sprite.texture, viewport, rect);
            rect
        });
        if self.bounding_box {
            // The bottom rectangle lies in the sprite's plane, the top one
            // the box's height above it.
            let [extent_x, extent_y, extent_z] = PED_EXTENT;
            for elevation in [0.0, extent_y] {
                if let Some(scale) = scale_at(depth - elevation) {
                    let pixels = 2.0 * PIXELS_PER_WORLD_UNIT * scale;
                    let size = Size {
                        width: extent_x * pixels,
                        height: extent_z * pixels,
                    };
                    let rect = Rect::centered(size, viewport);
                    self.lines
                        .draw_rect(graphics, viewport, rect, BOUNDING_BOX_COLOR);
                }
            }
        }
        if let Some(rect) = sprite_rect.filter(|_| self.texture_border) {
            self.lines
                .draw_rect(graphics, viewport, rect, TEXTURE_BORDER_COLOR);
        }

        self.label
            .draw(graphics, &self.quad, viewport, LABEL_POSITION);
        graphics.end_render_pass();
        graphics.commit_frame();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        window::schedule_update();
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, _repeat: bool) {
        let numbers = &self.sprites.sprite_numbers;
        let count = numbers.count_by_type(self.sprite_type);
        let current = self.sprite_type as usize;
        let (sprite_type, offset) = match key {
            KeyCode::Escape => {
                window::quit();
                return;
            }
            KeyCode::Tab => {
                // OpenGTA clears with zero alpha once Tab has been pressed.
                let gray = 1.0 - self.background.red;
                self.background = Color::gray(gray).with_alpha(0.0);
                window::schedule_update();
                return;
            }
            KeyCode::F2 => {
                self.bounding_box = !self.bounding_box;
                window::schedule_update();
                return;
            }
            KeyCode::F3 => {
                self.texture_border = !self.texture_border;
                window::schedule_update();
                return;
            }
            KeyCode::F5 => {
                self.first_frame = self.frame_offset;
                info!("First frame: {}", self.first_frame);
                return;
            }
            KeyCode::F6 => {
                self.last_frame = self.frame_offset;
                info!("Last frame: {}", self.last_frame);
                return;
            }
            KeyCode::F7 => {
                if self.playback.take().is_none() {
                    info!("Playing: {} .. {}", self.first_frame, self.last_frame);
                    if let Err(error) = self.play_frame(self.first_playback_frame()) {
                        error!("{error:?}");
                    }
                }
                window::schedule_update();
                return;
            }
            KeyCode::Equal | KeyCode::Minus => {
                if key == KeyCode::Equal {
                    self.camera_height -= ZOOM_STEP;
                } else {
                    self.camera_height += ZOOM_STEP;
                }
                window::schedule_update();
                return;
            }
            KeyCode::Comma if self.frame_offset > 0 => (self.sprite_type, self.frame_offset - 1),
            KeyCode::Period if self.frame_offset + 1 < count => {
                (self.sprite_type, self.frame_offset + 1)
            }
            // Both keys skip empty categories and stay put at either end of
            // the list; either way they return to the first frame. OpenGTA
            // would loop forever on `n` if the first category were empty.
            KeyCode::N => {
                let previous = SpriteType::ALL[..current]
                    .iter()
                    .rev()
                    .find(|&&sprite_type| numbers.count_by_type(sprite_type) > 0);
                (*previous.unwrap_or(&self.sprite_type), 0)
            }
            KeyCode::M => {
                let next = SpriteType::ALL[current + 1..]
                    .iter()
                    .find(|&&sprite_type| numbers.count_by_type(sprite_type) > 0);
                (*next.unwrap_or(&self.sprite_type), 0)
            }
            _ => return,
        };
        if let Err(error) = self.select_frame(sprite_type, offset) {
            error!("{error:?}");
        }
    }
}

impl Drop for SpritePlayer {
    fn drop(&mut self) {
        self.cache.clear(self.graphics.as_mut());
        self.label.delete(self.graphics.as_mut());
        self.lines.delete(self.graphics.as_mut());
        self.quad.delete(self.graphics.as_mut());
    }
}
