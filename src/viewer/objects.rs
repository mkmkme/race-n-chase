use glam::Mat4;
use miniquad::{Comparison, CullFace, PipelineParams, RenderingBackend, TextureId, UniformType};

use super::{
    quad_mesh::{Quad, QuadMesh},
    sprite_atlas::SpriteAtlas,
};
use crate::{
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    texture::new_sharp_texture,
};

const SHADER: Shader = Shader {
    name: "object",
    glsl_vertex: QuadMesh::GLSL_VERTEX,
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
    groups: Vec<QuadMesh>,
}

impl Objects {
    /// Takes the sprites in groups, each of which is drawn on its own. Miniquad
    /// cannot draw a part of a mesh on Metal.
    pub fn new<'a>(
        graphics: &mut dyn RenderingBackend,
        atlas: &SpriteAtlas,
        groups: impl IntoIterator<Item = &'a [Quad]>,
    ) -> Self {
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

        let atlas = new_sharp_texture(graphics, atlas.size(), atlas.pixels());
        let groups = groups
            .into_iter()
            .map(|sprites| QuadMesh::new(graphics, sprites))
            .collect();
        Self {
            pipeline,
            atlas,
            groups,
        }
    }

    /// Draw the group with number `group`, counted from 0.
    pub fn draw(&self, graphics: &mut dyn RenderingBackend, view_projection: Mat4, group: usize) {
        let Some(sprites) = self.groups.get(group) else {
            return;
        };
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &ObjectUniforms {
                view_projection: view_projection.to_cols_array(),
            },
        );
        sprites.draw(graphics, &[self.atlas]);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        for sprites in &self.groups {
            sprites.delete(graphics);
        }
        graphics.delete_texture(self.atlas);
        self.pipeline.delete(graphics);
    }
}
