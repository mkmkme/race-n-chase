use std::io;

use main_error::MainResult;
use miniquad::{window, EventHandler, KeyCode, KeyMods, PassAction, RenderingBackend};
use race_n_chase::{
    font::{Font, FontParser},
    g24parser::{G24Parser, G24Sprites, SpriteType},
};

mod line;

use self::line::Lines;
use crate::{
    assets::Assets, font_renderer::FontRenderer, sprite_cache::SpriteCache,
    textured_quad::TexturedQuad, window::viewer_config,
};

const INITIAL_CAMERA_HEIGHT: f32 = 5.0;
const ZOOM_STEP: f32 = 0.5;
const PED_ELEVATION: f32 = 0.01;
const VERTICAL_FOV: f32 = 60.0;
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 250.0;
const PIXELS_PER_WORLD_UNIT: f32 = 64.0;
const TEXTURE_BORDER_COLOR: [f32; 4] = [202.0 / 255.0, 31.0 / 255.0, 123.0 / 255.0, 1.0];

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
        let label = FontRenderer::new(graphics.as_mut(), font, "ped offset 0", 10.0);
        Box::new(SpritePlayer {
            graphics,
            quad,
            lines,
            sprites,
            cache,
            frame_offset: 0,
            background: [1.0, 1.0, 1.0, 1.0],
            camera_height: INITIAL_CAMERA_HEIGHT,
            texture_border: false,
            label,
        })
    });
    Ok(())
}

struct SpritePlayer {
    graphics: Box<dyn RenderingBackend>,
    quad: TexturedQuad,
    lines: Lines,
    sprites: G24Sprites,
    cache: SpriteCache,
    frame_offset: u16,
    background: [f32; 4],
    camera_height: f32,
    texture_border: bool,
    label: FontRenderer,
}

impl SpritePlayer {
    fn select_frame(&mut self, offset: u16) -> MainResult {
        let index = self.sprites.sprite_numbers.reindex(offset, SpriteType::Ped);
        self.cache
            .load(self.graphics.as_mut(), &self.sprites, index)?;

        self.label.set_text(
            self.graphics.as_mut(),
            &format!("ped offset {offset}"),
            10.0,
        );
        self.frame_offset = offset;
        window::schedule_update();
        Ok(())
    }
}

impl EventHandler for SpritePlayer {
    fn update(&mut self) {}

    fn draw(&mut self) {
        let (width, height) = window::screen_size();
        let width = width / window::dpi_scale();
        let height = height / window::dpi_scale();
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let viewport = [width, height];
        let graphics = self.graphics.as_mut();
        let [red, green, blue, alpha] = self.background;
        graphics.begin_default_pass(PassAction::clear_color(red, green, blue, alpha));
        self.quad.apply_pipeline(graphics);

        // The top-down sprite quad sits at a single depth, so perspective
        // reduces to a uniform scale and the clip planes apply to the whole quad.
        let depth = self.camera_height - PED_ELEVATION;
        if (NEAR_PLANE..=FAR_PLANE).contains(&depth) {
            let visible_world_height = 2.0 * depth * (VERTICAL_FOV.to_radians() / 2.0).tan();
            let scale = height / (visible_world_height * PIXELS_PER_WORLD_UNIT);
            let index = self
                .sprites
                .sprite_numbers
                .reindex(self.frame_offset, SpriteType::Ped);
            let sprite = self.cache.get(index).expect("selected frame is loaded");
            let sprite_width = sprite.size[0] * scale;
            let sprite_height = sprite.size[1] * scale;
            let rect = [
                (width - sprite_width) / 2.0,
                (height - sprite_height) / 2.0,
                sprite_width,
                sprite_height,
            ];
            self.quad.draw(graphics, sprite.texture, viewport, rect);
            if self.texture_border {
                self.lines
                    .draw_rect(graphics, viewport, rect, TEXTURE_BORDER_COLOR);
                self.quad.apply_pipeline(graphics);
            }
        }

        self.label.draw(graphics, &self.quad, viewport, 10.0);
        graphics.end_render_pass();
        graphics.commit_frame();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        window::schedule_update();
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, _repeat: bool) {
        let count = self.sprites.sprite_numbers.count_by_type(SpriteType::Ped);
        let offset = match key {
            KeyCode::Escape => {
                window::quit();
                return;
            }
            KeyCode::Tab => {
                let gray = 1.0 - self.background[0];
                self.background = [gray, gray, gray, 0.0];
                window::schedule_update();
                return;
            }
            KeyCode::F3 => {
                self.texture_border = !self.texture_border;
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
            KeyCode::Comma if self.frame_offset > 0 => self.frame_offset - 1,
            KeyCode::Period if self.frame_offset + 1 < count => self.frame_offset + 1,
            _ => return,
        };
        if let Err(error) = self.select_frame(offset) {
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
