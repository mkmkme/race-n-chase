use glam::Mat4;
use miniquad::{
    Backend, BufferLayout, Comparison, CullFace, FilterMode, MipmapFilterMode, Pipeline,
    PipelineParams, RenderingBackend, ShaderId, ShaderMeta, ShaderSource, TextureId,
    UniformBlockLayout, UniformDesc, UniformType, UniformsSource,
};

use super::{placed_objects::PlacedObjects, quad_mesh::QuadMesh};

const GLSL_VERTEX: &str = include_str!("shaders/objects.vert");
const GLSL_FRAGMENT: &str = include_str!("shaders/objects.frag");
const MSL: &str = include_str!("shaders/objects.metal");

#[repr(C)]
struct Uniforms {
    view_projection: [f32; 16],
}

/// Draws the sprites of objects, which lie flat above the ground.
pub struct Objects {
    shader: ShaderId,
    pipeline: Pipeline,
    atlas: TextureId,
    sprites: QuadMesh,
}

impl Objects {
    pub fn new(graphics: &mut dyn RenderingBackend, placed: &PlacedObjects) -> Self {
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
                    images: vec!["atlas".to_owned()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![UniformDesc::new("view_projection", UniformType::Mat4)],
                    },
                },
            )
            .expect("Failed to compile the object shader");
        let pipeline = graphics.new_pipeline(
            &[BufferLayout::default()],
            &QuadMesh::vertex_attributes(),
            shader,
            PipelineParams {
                // Miniquad ignores this on Metal, so that shader does it.
                cull_face: CullFace::Back,
                // As in OpenGTA, so that the first of two sprites at the same
                // height covers the other.
                depth_test: Comparison::Less,
                depth_write: true,
                ..PipelineParams::default()
            },
        );

        let [width, height] = placed.atlas.size();
        let atlas =
            graphics.new_texture_from_rgba8(width as u16, height as u16, placed.atlas.pixels());
        graphics.texture_set_filter(atlas, FilterMode::Nearest, MipmapFilterMode::None);
        let sprites = QuadMesh::new(graphics, &placed.sprites);
        Self {
            shader,
            pipeline,
            atlas,
            sprites,
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        graphics.apply_pipeline(&self.pipeline);
        graphics.apply_uniforms(UniformsSource::table(&Uniforms {
            view_projection: view_projection.to_cols_array(),
        }));
        self.sprites.draw(graphics, &[self.atlas]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.sprites.delete(graphics);
        graphics.delete_texture(self.atlas);
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}
