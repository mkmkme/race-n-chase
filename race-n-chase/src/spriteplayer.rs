use std::io;

use font_dump::{Font, FontParser};
use g24parser::{G24Parser, SpriteBitmap, SpriteType};
use main_error::MainResult;
use miniquad::{
    window, EventHandler, FilterMode, KeyCode, KeyMods, MipmapFilterMode, PassAction,
    RenderingBackend, TextureId,
};

use crate::{
    assets::Assets, font_renderer::FontRenderer, textured_quad::TexturedQuad, window::viewer_config,
};

const CAMERA_HEIGHT: f32 = 5.0;
const PED_ELEVATION: f32 = 0.01;
const VERTICAL_FOV: f32 = 60.0;
const PIXELS_PER_WORLD_UNIT: f32 = 64.0;

pub fn run(style_filename: &str) -> MainResult {
    let (bitmap, font) = {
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
        let bitmap = sprites.sprite_bitmap(usize::from(index))?;
        if bitmap.width == 0 || bitmap.height == 0 {
            return Err(
                io::Error::new(io::ErrorKind::InvalidData, "empty pedestrian sprite").into(),
            );
        }
        let font = Font::new(&mut FontParser::from_reader(assets.open("F_MTEXT.FON")?));
        (bitmap, font)
    };

    miniquad::start(viewer_config("Spriteplayer"), move || {
        let mut graphics = window::new_rendering_backend();
        let quad = TexturedQuad::new(graphics.as_mut());
        let pixels = scale2x(&bitmap);
        let sprite = graphics.new_texture_from_rgba8(
            u16::from(bitmap.width) * 2,
            u16::from(bitmap.height) * 2,
            pixels.as_flattened(),
        );
        graphics.texture_set_filter(sprite, FilterMode::Nearest, MipmapFilterMode::None);
        let label = FontRenderer::new(graphics.as_mut(), &font, "ped offset 0", 10.0);
        Box::new(SpritePlayer {
            graphics,
            quad,
            sprite,
            size: [f32::from(bitmap.width), f32::from(bitmap.height)],
            label,
        })
    });
    Ok(())
}

struct SpritePlayer {
    graphics: Box<dyn RenderingBackend>,
    quad: TexturedQuad,
    sprite: TextureId,
    size: [f32; 2],
    label: FontRenderer,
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
        // The initial camera looks straight down at the sprite. Its quad sits
        // at one depth, so perspective reduces to a uniform scale on screen.
        let visible_world_height =
            2.0 * (CAMERA_HEIGHT - PED_ELEVATION) * (VERTICAL_FOV.to_radians() / 2.0).tan();
        let scale = height / (visible_world_height * PIXELS_PER_WORLD_UNIT);
        let sprite_width = self.size[0] * scale;
        let sprite_height = self.size[1] * scale;
        let rect = [
            (width - sprite_width) / 2.0,
            (height - sprite_height) / 2.0,
            sprite_width,
            sprite_height,
        ];

        let graphics = self.graphics.as_mut();
        graphics.begin_default_pass(PassAction::clear_color(1.0, 1.0, 1.0, 1.0));
        self.quad.apply_pipeline(graphics);
        self.quad.draw(graphics, self.sprite, viewport, rect);
        self.label.draw(graphics, &self.quad, viewport, 10.0);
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

impl Drop for SpritePlayer {
    fn drop(&mut self) {
        self.graphics.delete_texture(self.sprite);
        self.label.delete(self.graphics.as_mut());
        self.quad.delete(self.graphics.as_mut());
    }
}

fn scale2x(bitmap: &SpriteBitmap) -> Vec<[u8; 4]> {
    let width = usize::from(bitmap.width);
    let height = usize::from(bitmap.height);
    let padded_width = width.next_power_of_two();
    let padded_height = height.next_power_of_two();
    // OpenGTA pads the source texture before scaling. The padding can affect
    // the edge pixels, but only the original sprite rectangle is drawn.
    let mut source = vec![[0; 4]; padded_width * padded_height];
    for (row, pixels) in source
        .chunks_exact_mut(padded_width)
        .zip(bitmap.pixels.as_chunks::<4>().0.chunks_exact(width))
    {
        row[..width].copy_from_slice(pixels);
    }

    let stride = width * 2;
    let mut scaled = vec![[0; 4]; stride * height * 2];
    for y in 0..height {
        for x in 0..width {
            let center = source[y * padded_width + x];
            let above = source[y.saturating_sub(1) * padded_width + x];
            let below = source[(y + 1).min(padded_height - 1) * padded_width + x];
            let left = source[y * padded_width + x.saturating_sub(1)];
            let right = source[y * padded_width + (x + 1).min(padded_width - 1)];
            let [top_left, top_right, bottom_left, bottom_right] =
                if above != below && left != right {
                    [
                        if left == above { left } else { center },
                        if right == above { right } else { center },
                        if left == below { left } else { center },
                        if right == below { right } else { center },
                    ]
                } else {
                    [center; 4]
                };
            let top = y * 2 * stride + x * 2;
            scaled[top..top + 2].copy_from_slice(&[top_left, top_right]);
            let bottom = top + stride;
            scaled[bottom..bottom + 2].copy_from_slice(&[bottom_left, bottom_right]);
        }
    }
    scaled
}
