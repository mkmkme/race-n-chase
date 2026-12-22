use std::{collections::HashMap, io, ops::RangeInclusive};

use main_error::MainResult;
use miniquad::{date, window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::{
    font::{Font, FontParser},
    fxt::parse_fxt_reader,
    style::{parse_style, CarInfo, SpriteType, Style},
};

mod line;

use self::line::Lines;
use crate::{
    assets::Assets,
    car_sprite::CarSprite,
    color::Color,
    font_renderer::FontRenderer,
    geometry::{Point, Rect, Size},
    sprite_cache::{SpriteCache, SpriteIdentifier},
    textured_quad::TexturedQuad,
    window::viewer_config,
};

const MESSAGES_FILENAME: &str = "ENGLISH.FXT";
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
/// The highest model ID OpenGTA lets car mode reach.
const LAST_CAR_MODEL: u8 = 88;
/// OpenGTA marks a car's first door this far above the car.
const DOOR_ELEVATION: f32 = 0.1;
/// Like the bounding box, the door marker keeps GL's current colour.
const DOOR_MARKER_COLOR: Color = Color::WHITE;
/// Car records give their size in units of 1/128 of a world unit per side.
const CAR_EXTENT_UNITS: f32 = 128.0;

pub const KEYS_HELP: &str = "\
Keys:
  = -          zoom in / out
  , .          previous / next frame
  n m          previous / next sprite type
  Tab          switch between a white and a black background
  F2           toggle the bounding box
  F3           toggle the sprite border
  F5           start the animation at the current frame
  F6           end the animation at the current frame
  F7           play or stop the animation
  F8           toggle car mode
  Esc          quit

In car mode:
  , .          previous / next model
  Shift + , .  previous / next model that exists
  n m          previous / next remap
  k l          previous / next delta (damage, door and siren stages)
  Space        keep the current delta visible, or release it
  1 2 3 4      open or close a door (if it exists)
  s            toggle the siren (if it exists)";

pub fn run(style_filename: &str) -> MainResult {
    let (style, first_sprite, bitmap, font, messages) = {
        let mut assets = Assets::new()?;
        info!("loading style from {style_filename}");
        let style = parse_style(assets.open(style_filename)?)?;
        if style.sprite_numbers.count_by_type(SpriteType::Ped) == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{style_filename} contains no pedestrian sprites"),
            )
            .into());
        }
        info!("loading message db from {MESSAGES_FILENAME}");
        info!("Trying to load file {MESSAGES_FILENAME}");
        let messages = parse_fxt_reader(assets.open(MESSAGES_FILENAME)?);
        let font = Font::new(&mut FontParser::from_reader(assets.open("F_MTEXT.FON")?));
        let sprite = SpriteIdentifier::base(style.sprite_numbers.reindex(0, SpriteType::Ped));
        let bitmap = SpriteCache::load_bitmap(&style, sprite)?;
        (style, sprite, bitmap, font, messages)
    };

    miniquad::start(viewer_config("Spriteplayer"), move || {
        let mut graphics = window::new_rendering_backend();
        let quad = TexturedQuad::new(graphics.as_mut());
        let lines = Lines::new(graphics.as_mut());
        let cache = SpriteCache::new(graphics.as_mut(), first_sprite, &bitmap);
        let label = FontRenderer::new(graphics.as_mut(), font, "");
        let mut player = SpritePlayer {
            graphics,
            quad,
            lines,
            style,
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
            car_mode: false,
            car_model: 0,
            car_sprite: None,
            messages,
            label,
        };
        player.update_label();
        Box::new(player)
    });
    Ok(())
}

fn vehicle_type_name(vehicle_type: u8) -> &'static str {
    match vehicle_type {
        0 => "bus",
        3 => "motorcycle",
        4 => "car",
        8 => "train",
        _ => "",
    }
}

fn car_sprite_type(car: &CarInfo) -> SpriteType {
    match car.vehicle_type {
        0 => SpriteType::Bus,
        3 => SpriteType::Bike,
        8 => SpriteType::Train,
        _ => SpriteType::Car,
    }
}

/// What the player shows: a sprite with the box around it and, for a car,
/// its first door.
struct Shown {
    sprite: SpriteIdentifier,
    extent: [f32; 3],
    door: Option<Point>,
}

struct SpritePlayer {
    graphics: Box<dyn RenderingBackend>,
    quad: TexturedQuad,
    lines: Lines,
    style: Style,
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
    car_mode: bool,
    car_model: u8,
    /// Set in car mode, if the chosen model exists.
    car_sprite: Option<CarSprite>,
    messages: HashMap<String, String>,
    label: FontRenderer,
}

struct Playback {
    frame: u16,
    last_step: f64,
}

impl SpritePlayer {
    fn select_frame(&mut self, sprite_type: SpriteType, offset: u16) -> MainResult {
        let category_changed = sprite_type != self.sprite_type;
        self.sprite_type = sprite_type;
        self.frame_offset = offset;
        self.update_label();
        if category_changed && self.playback.is_some() {
            // The old frames may not exist in the new category.
            self.play_frame(self.first_playback_frame())
        } else {
            self.load_shown()
        }
    }

    fn select_car(&mut self, model: u8) -> MainResult {
        self.car_model = model;
        self.update_label();
        self.car_sprite = self.style.find_car_by_model(model).map(|car| {
            let index = self.car_sprite_index(car);
            CarSprite::new(self.style.delta_count(usize::from(index)))
        });
        if self.car_sprite.is_none() {
            error!("not a model");
        }
        self.load_shown()
    }

    fn car_sprite_index(&self, car: &CarInfo) -> u16 {
        self.style
            .sprite_numbers
            .reindex(car.sprite_number, car_sprite_type(car))
    }

    /// Loads the texture of whatever is shown now and redraws.
    fn load_shown(&mut self) -> MainResult {
        window::schedule_update();
        match self.shown() {
            Some(shown) => self
                .cache
                .load(self.graphics.as_mut(), &self.style, shown.sprite),
            None => Ok(()),
        }
    }

    /// Changes the look of the shown car; returns whether there is one.
    fn change_car(&mut self, change: impl FnOnce(&mut CarSprite)) -> bool {
        let Some(car) = &mut self.car_sprite else {
            return false;
        };
        change(car);
        if let Err(error) = self.load_shown() {
            error!("{error:?}");
        }
        true
    }

    fn update_label(&mut self) {
        let text = if self.car_mode {
            match self.style.find_car_by_model(self.car_model) {
                Some(car) => {
                    let key = format!("car{}", self.car_model);
                    let name = self.messages.get(&key).map_or_else(
                        || {
                            // OpenGTA also logs the whole message table.
                            error!("string lookup failed for key: {key}");
                            "ERROR"
                        },
                        String::as_str,
                    );
                    format!(
                        "{} model: {} name: {name}",
                        vehicle_type_name(car.vehicle_type),
                        self.car_model
                    )
                }
                None => format!("not a model: {}", self.car_model),
            }
        } else {
            format!("{} offset {}", self.sprite_type.name(), self.frame_offset)
        };
        self.label.set_text(self.graphics.as_mut(), &text);
    }

    fn shown(&self) -> Option<Shown> {
        if !self.car_mode {
            let index = self
                .style
                .sprite_numbers
                .reindex(self.displayed_frame(), self.sprite_type);
            return Some(Shown {
                sprite: SpriteIdentifier::base(index),
                extent: PED_EXTENT,
                door: None,
            });
        }
        let car = self.style.find_car_by_model(self.car_model)?;
        let car_sprite = self.car_sprite.as_ref()?;
        Some(Shown {
            sprite: SpriteIdentifier {
                index: self.car_sprite_index(car),
                remap: car_sprite
                    .remap()
                    .map(|remap| car.remaps[usize::from(remap)]),
                deltas: car_sprite.deltas(),
            },
            extent: [car.width, car.depth, car.height]
                .map(|size| f32::from(size) / CAR_EXTENT_UNITS),
            // OpenGTA also marks the centre of a car without doors, where
            // its empty door record points; that dot means nothing, so skip it.
            door: car
                .doors
                .first()
                .map(|door| Point::new(f32::from(door.x), f32::from(door.y))),
        })
    }

    /// The frames F5 and F6 chose that the current category has. A last frame
    /// before the first one plays the first frame alone, as in OpenGTA.
    fn playback_range(&self) -> Option<RangeInclusive<u16>> {
        let count = self.style.sprite_numbers.count_by_type(self.sprite_type);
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
        self.playback = Some(Playback {
            frame,
            last_step: date::now(),
        });
        self.load_shown()
    }

    fn displayed_frame(&self) -> u16 {
        self.playback
            .as_ref()
            .map_or(self.frame_offset, |playback| playback.frame)
    }
}

impl EventHandler for SpritePlayer {
    fn update(&mut self) {
        let now = date::now();
        if let Some(playback) = &self.playback {
            if now - playback.last_step >= PLAYBACK_STEP {
                let frame = self.next_playback_frame(playback.frame);
                if let Err(error) = self.play_frame(frame) {
                    error!("{error:?}");
                    self.playback = None;
                }
            }
            // The event loop blocks, so keep it running while playing.
            window::schedule_update();
        }
        if let Some(car) = &mut self.car_sprite {
            if car.is_animating() {
                window::schedule_update();
            }
            if car.update(now) {
                if let Err(error) = self.load_shown() {
                    error!("{error:?}");
                }
            }
        }
    }

    fn draw(&mut self) {
        let (width, height) = window::screen_size();
        let width = width / window::dpi_scale();
        let height = height / window::dpi_scale();
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let viewport = Size { width, height };
        let shown = self.shown();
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

        if let Some(shown) = shown {
            let sprite = self.cache.get(shown.sprite);
            let sprite_rect = sprite.zip(scale_at(depth)).map(|(sprite, scale)| {
                let size = Size {
                    width: sprite.size.width * scale,
                    height: sprite.size.height * scale,
                };
                let rect = Rect::centered(size, viewport);
                self.quad.draw(graphics, sprite.texture, viewport, rect);
                rect
            });
            if let Some((door, scale)) = shown.door.zip(scale_at(depth - DOOR_ELEVATION)) {
                // Door positions are in sprite pixels, with y growing towards
                // the bottom of the screen.
                let point = Point::new(
                    viewport.width / 2.0 + door.x * scale,
                    viewport.height / 2.0 - door.y * scale,
                );
                self.lines
                    .draw_point(graphics, viewport, point, DOOR_MARKER_COLOR);
            }
            if self.bounding_box {
                // The bottom rectangle lies in the sprite's plane, the top one
                // the box's height above it.
                let [extent_x, extent_y, extent_z] = shown.extent;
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
        }

        self.label
            .draw(graphics, &self.quad, viewport, LABEL_POSITION);
        graphics.end_render_pass();
        graphics.commit_frame();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        window::schedule_update();
    }

    fn key_down_event(&mut self, key: KeyCode, modifiers: KeyMods, _repeat: bool) {
        let numbers = &self.style.sprite_numbers;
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
            KeyCode::F8 => {
                self.car_mode = !self.car_mode;
                let result = if self.car_mode {
                    self.select_car(self.car_model)
                } else {
                    self.car_sprite = None;
                    self.update_label();
                    self.load_shown()
                };
                if let Err(error) = result {
                    error!("{error:?}");
                }
                return;
            }
            KeyCode::Comma | KeyCode::Period if self.car_mode => {
                let mut models: Box<dyn Iterator<Item = u8>> = if key == KeyCode::Comma {
                    Box::new((0..self.car_model).rev())
                } else {
                    Box::new(self.car_model + 1..=LAST_CAR_MODEL)
                };
                // Not in OpenGTA: with Shift, skip to the next model that
                // exists, staying put if there is none.
                let model = if modifiers.shift {
                    models.find(|&model| self.style.find_car_by_model(model).is_some())
                } else {
                    models.next()
                };
                if let Some(model) = model {
                    if let Err(error) = self.select_car(model) {
                        error!("{error:?}");
                    }
                }
                return;
            }
            KeyCode::N | KeyCode::M if self.car_mode => {
                self.change_car(|car| {
                    let changed = if key == KeyCode::N {
                        car.previous_remap()
                    } else {
                        car.next_remap()
                    };
                    if changed {
                        info!("remap: {}", car.remap().map_or(-1, i32::from));
                    }
                });
                return;
            }
            // Space is not in OpenGTA, whose K and L count through
            // combinations of the first few deltas.
            KeyCode::K | KeyCode::L | KeyCode::Space => {
                let found = self.change_car(|car| match key {
                    KeyCode::K => car.previous_delta(),
                    KeyCode::L => car.next_delta(),
                    _ => car.toggle_kept_delta(),
                });
                if !found {
                    error!("No car to set delta");
                }
                return;
            }
            KeyCode::Key1 | KeyCode::Key2 | KeyCode::Key3 | KeyCode::Key4 => {
                let door = key as usize - KeyCode::Key1 as usize;
                self.change_car(|car| car.toggle_door(door, date::now()));
                return;
            }
            KeyCode::S => {
                if !self.change_car(|car| car.toggle_siren(date::now())) {
                    warn!("No car to set siren anim on");
                }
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
                let result = if self.playback.take().is_none() {
                    info!("Playing: {} .. {}", self.first_frame, self.last_frame);
                    self.play_frame(self.first_playback_frame())
                } else {
                    self.load_shown()
                };
                if let Err(error) = result {
                    error!("{error:?}");
                }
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
