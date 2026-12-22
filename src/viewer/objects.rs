use glam::Mat4;
use miniquad::{
    Comparison, CullFace, FilterMode, MipmapFilterMode, PipelineParams, RenderingBackend,
    TextureId, UniformType,
};

use super::{placed_objects::PlacedObjects, quad_mesh::QuadMesh};
use crate::shader_pipeline::{Shader, ShaderPipeline, Uniforms};

const SHADER: Shader = Shader {
    name: "object",
    glsl_vertex: include_str!("shaders/objects.vert"),
    glsl_fragment: include_str!("shaders/objects.frag"),
    metal: include_str!("shaders/objects.metal"),
    textures: &["atlas"],
};

#[repr(C)]
struct ObjectUniforms {
    view_projection: [f32; 16],
}

impl Uniforms for ObjectUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] =
        &[("view_projection", UniformType::Mat4)];
}

/// Draws the sprites of objects, which lie flat above the ground.
pub struct Objects {
    pipeline: ShaderPipeline<ObjectUniforms>,
    atlas: TextureId,
    sprites: QuadMesh,
}

impl Objects {
    pub fn new(graphics: &mut dyn RenderingBackend, placed: &PlacedObjects) -> Self {
        let pipeline = ShaderPipeline::new(
            graphics,
            &SHADER,
            &QuadMesh::vertex_attributes(),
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
            pipeline,
            atlas,
            sprites,
        }
    }

    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4) {
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &ObjectUniforms {
                view_projection: view_projection.to_cols_array(),
            },
        );
        self.sprites.draw(graphics, &[self.atlas]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.sprites.delete(graphics);
        graphics.delete_texture(self.atlas);
        self.pipeline.delete(graphics);
    }
}
