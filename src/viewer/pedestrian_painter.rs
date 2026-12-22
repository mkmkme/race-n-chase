use glam::{Mat4, Quat};
use miniquad::RenderingBackend;

use super::{
    pedestrian::Pedestrian,
    sprite_painter::{SpritePainter, SpriteSet},
};

/// Draws pedestrians. The palettes of their sprites are their outfits.
pub struct PedestrianPainter(SpritePainter);

impl PedestrianPainter {
    pub fn new(graphics: &mut dyn RenderingBackend, sprites: SpriteSet) -> Self {
        Self(SpritePainter::new(graphics, sprites))
    }

    pub fn outfit_count(&self) -> usize {
        self.0.palette_count()
    }

    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        view_projection: Mat4,
        pedestrian: &Pedestrian,
    ) {
        self.0.draw_with_palette(
            graphics,
            view_projection,
            pedestrian.sprite(),
            pedestrian.outfit,
            pedestrian.position,
            Quat::from_rotation_y(pedestrian.rotation),
        );
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.0.delete(graphics);
    }
}
