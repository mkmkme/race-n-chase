use glam::Mat4;
use miniquad::{Comparison, CullFace, PipelineParams, RenderingBackend, TextureId, UniformType};

use super::{
    quad_mesh::{Quad, QuadMesh},
    sprite_atlas::SpriteAtlas,
};
use crate::{
    geometry::Rect,
    shader_pipeline::{Shader, ShaderPipeline, Uniforms},
    texture::new_sharp_texture,
};

const SHADER: Shader = Shader {
    name: "object",
    glsl_vertex: include_str!("shaders/objects.vert"),
    glsl_fragment: include_str!("shaders/objects.frag"),
    metal: include_str!("shaders/objects.metal"),
    textures: &["atlas"],
};

/// For sprites whose texture coordinates are those of the atlas.
pub const WHOLE_ATLAS: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

#[repr(C)]
struct ObjectUniforms {
    view_projection: [f32; 16],
    /// The left and top edge, the width and the height.
    atlas_area: [f32; 4],
}

impl Uniforms for ObjectUniforms {
    const FIELDS: &'static [(&'static str, UniformType)] = &[
        ("view_projection", UniformType::Mat4),
        ("atlas_area", UniformType::Float4),
    ];
}

/// Draws the sprites of objects, which lie flat above the ground.
pub struct Objects {
    pipeline: ShaderPipeline<ObjectUniforms>,
    atlas: TextureId,
    sprites: QuadMesh,
}

impl Objects {
    pub fn new(graphics: &mut dyn RenderingBackend, atlas: &SpriteAtlas, sprites: &[Quad]) -> Self {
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
        Self {
            pipeline,
            atlas,
            sprites: QuadMesh::new(graphics, sprites),
        }
    }

    /// `atlas_area` is the part of the atlas that the texture coordinates of the
    /// sprites cover.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        atlas_area: Rect,
    ) {
        self.pipeline.apply(graphics);
        self.pipeline.set_uniforms(
            graphics,
            &ObjectUniforms {
                view_projection: view_projection.to_cols_array(),
                atlas_area: [
                    atlas_area.x,
                    atlas_area.y,
                    atlas_area.width,
                    atlas_area.height,
                ],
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
