use std::marker::PhantomData;

use miniquad::{
    Backend, BlendFactor, BlendState, BlendValue, BufferLayout, Equation, Pipeline, PipelineParams,
    RenderingBackend, ShaderId, ShaderMeta, ShaderSource, UniformBlockLayout, UniformDesc,
    UniformType, UniformsSource, VertexAttribute,
};

/// A shader in the languages of both of Miniquad's backends.
pub struct Shader {
    /// For the message if it does not compile.
    pub name: &'static str,
    pub glsl_vertex: &'static str,
    pub glsl_fragment: &'static str,
    pub metal: &'static str,
    /// The textures, as the GLSL version names them.
    pub textures: &'static [&'static str],
}

/// The uniforms of a shader. The type has to be `repr(C)`, since it is copied
/// to the graphics card as it is.
pub trait Uniforms {
    /// The fields in order, as the GLSL version names them.
    const FIELDS: &'static [(&'static str, UniformType)];
}

/// Mix what is drawn with what is behind it, by its alpha.
pub fn alpha_blending() -> BlendState {
    BlendState::new(
        Equation::Add,
        BlendFactor::Value(BlendValue::SourceAlpha),
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    )
}

/// A shader and how to draw with it.
pub struct ShaderPipeline<U> {
    shader: ShaderId,
    pipeline: Pipeline,
    uniforms: PhantomData<U>,
}

impl<U: Uniforms> ShaderPipeline<U> {
    pub fn new(
        graphics: &mut dyn RenderingBackend,
        shader: &Shader,
        attributes: &[VertexAttribute],
        params: PipelineParams,
    ) -> Self {
        let source = match graphics.info().backend {
            Backend::OpenGl => ShaderSource::Glsl {
                vertex: shader.glsl_vertex,
                fragment: shader.glsl_fragment,
            },
            Backend::Metal => ShaderSource::Msl {
                program: shader.metal,
            },
        };
        let meta = ShaderMeta {
            images: shader
                .textures
                .iter()
                .map(|&name| name.to_owned())
                .collect(),
            uniforms: UniformBlockLayout {
                uniforms: U::FIELDS
                    .iter()
                    .map(|&(name, uniform_type)| UniformDesc::new(name, uniform_type))
                    .collect(),
            },
        };
        let shader = graphics.new_shader(source, meta).unwrap_or_else(|error| {
            panic!("Failed to compile the {} shader: {error}", shader.name)
        });
        let pipeline =
            graphics.new_pipeline(&[BufferLayout::default()], attributes, shader, params);
        Self {
            shader,
            pipeline,
            uniforms: PhantomData,
        }
    }

    /// Use this pipeline for what is drawn next.
    pub fn apply(&self, graphics: &mut dyn RenderingBackend) {
        graphics.apply_pipeline(&self.pipeline);
    }

    /// Set the uniforms of what is drawn next. The pipeline has to be applied.
    pub fn set_uniforms(&self, graphics: &mut dyn RenderingBackend, uniforms: &U) {
        graphics.apply_uniforms(UniformsSource::table(uniforms));
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        graphics.delete_pipeline(self.pipeline);
        graphics.delete_shader(self.shader);
    }
}
