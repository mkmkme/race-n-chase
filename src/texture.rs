use miniquad::{FilterMode, MipmapFilterMode, RenderingBackend, TextureId};

/// A texture of RGBA pixels that stay sharp when they are drawn larger.
pub fn new_sharp_texture(
    graphics: &mut dyn RenderingBackend,
    [width, height]: [usize; 2],
    pixels: &[u8],
) -> TextureId {
    let texture = graphics.new_texture_from_rgba8(width as u16, height as u16, pixels);
    graphics.texture_set_filter(texture, FilterMode::Nearest, MipmapFilterMode::None);
    texture
}
