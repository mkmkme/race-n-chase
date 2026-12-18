use std::collections::HashMap;

use font_dump::{mtext_glyph_index, Font, FontParser};
use main_error::MainResult;
use miniquad::{
    conf::{AppleGfxApi, Conf, Platform},
    window, Backend, BlendFactor, BlendState, BlendValue, BufferId, BufferLayout, BufferSource,
    BufferType, BufferUsage, Equation, EventHandler, KeyCode, KeyMods, PassAction, Pipeline,
    PipelineParams, RenderingBackend, ShaderId, ShaderMeta, ShaderSource, TextureId,
    UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute, VertexFormat,
};

use crate::assets::Assets;

const WIDTH: i32 = 640;
const HEIGHT: i32 = 480;
const TEXT: &str = "HELLO 1234567890 Hello !";
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

pub fn run() -> MainResult {
    let font = {
        let mut parser = FontParser::from_reader(Assets::new()?.open("F_MTEXT.FON")?);
        Font::new(&mut parser)
    };

    let config = Conf {
        window_title: "Display Font".to_owned(),
        window_width: WIDTH,
        window_height: HEIGHT,
        platform: Platform {
            apple_gfx_api: AppleGfxApi::Metal,
            blocking_event_loop: true,
            ..Platform::default()
        },
        ..Conf::default()
    };
    miniquad::start(config, move || Box::new(DisplayFont::new(font)));
    Ok(())
}

#[repr(C)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
}

struct Glyph {
    texture: TextureId,
    rect: [f32; 4],
}

struct DisplayFont {
    graphics: Box<dyn RenderingBackend>,
    shader: ShaderId,
    pipeline: Pipeline,
    vertices: BufferId,
    indices: BufferId,
    textures: HashMap<usize, TextureId>,
    glyphs: Vec<Glyph>,
}

impl DisplayFont {
    fn new(font: Font) -> Self {
        let mut graphics = window::new_rendering_backend();
        let source = match graphics.info().backend {
            Backend::OpenGl => ShaderSource::Glsl {
                vertex: GLSL_VERTEX,
                fragment: GLSL_FRAGMENT,
            },
            Backend::Metal => ShaderSource::Msl { program: MSL },
        };
        let shader = graphics
            .new_shader(
                source,
                ShaderMeta {
                    images: vec!["glyph".to_owned()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("rect", UniformType::Float4)],
                    },
                },
            )
            .expect("Failed to compile the display-font shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("in_position", VertexFormat::Float2),
                VertexAttribute::new("in_uv", VertexFormat::Float2),
            ],
            shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..PipelineParams::default()
            },
        );

        let mut textures = HashMap::new();
        let mut glyphs = Vec::new();
        // The reference label is positioned from the bottom-left of the window.
        let mut x = 5.0;
        let y = 50.0;
        let height = font.character_height();
        for character in TEXT.bytes() {
            let glyph = mtext_glyph_index(character);
            if character != b' ' {
                let width = font.character_width(glyph);
                let texture = *textures.entry(glyph).or_insert_with(|| {
                    graphics.new_texture_from_rgba8(
                        width.into(),
                        height.into(),
                        &font.character_bitmap(glyph),
                    )
                });
                glyphs.push(Glyph {
                    texture,
                    rect: [
                        2.0 * x / WIDTH as f32 - 1.0,
                        2.0 * y / HEIGHT as f32 - 1.0,
                        2.0 * f32::from(width) / WIDTH as f32,
                        2.0 * f32::from(height) / HEIGHT as f32,
                    ],
                });
            }
            x += font.character_advance(glyph);
        }

        let quad = [
            Vertex {
                position: [0.0, 1.0],
                uv: [0.0, 0.0],
            },
            Vertex {
                position: [0.0, 0.0],
                uv: [0.0, 1.0],
            },
            Vertex {
                position: [1.0, 0.0],
                uv: [1.0, 1.0],
            },
            Vertex {
                position: [1.0, 1.0],
                uv: [1.0, 0.0],
            },
        ];
        let vertices = graphics.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&quad),
        );
        let indices = graphics.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&QUAD_INDICES),
        );

        Self {
            graphics,
            shader,
            pipeline,
            vertices,
            indices,
            textures,
            glyphs,
        }
    }
}

impl EventHandler for DisplayFont {
    fn update(&mut self) {}

    fn draw(&mut self) {
        self.graphics
            .begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        self.graphics.apply_pipeline(&self.pipeline);
        for glyph in &self.glyphs {
            self.graphics.apply_bindings_from_slice(
                &[self.vertices],
                self.indices,
                &[glyph.texture],
            );
            self.graphics
                .apply_uniforms(UniformsSource::table(&glyph.rect));
            self.graphics.draw(0, QUAD_INDICES.len() as i32, 1);
        }
        self.graphics.end_render_pass();
        self.graphics.commit_frame();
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
        for &texture in self.textures.values() {
            self.graphics.delete_texture(texture);
        }
        self.graphics.delete_buffer(self.vertices);
        self.graphics.delete_buffer(self.indices);
        self.graphics.delete_pipeline(self.pipeline);
        self.graphics.delete_shader(self.shader);
    }
}

const GLSL_VERTEX: &str = include_str!("../shaders/font.vert");
const GLSL_FRAGMENT: &str = include_str!("../shaders/font.frag");
const MSL: &str = include_str!("../shaders/font.metal");
