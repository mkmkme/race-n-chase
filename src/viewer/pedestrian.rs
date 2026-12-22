use glam::{Mat4, Quat, Vec3};
use race_n_chase::{
    map::Map,
    style::{SpriteType, Style, StyleError},
};

use super::{
    quad_mesh::{flat_quad, Quad},
    sprite_atlas::SpriteAtlas,
};
use crate::sprite_cache::SpriteIdentifier;

/// The pedestrian sprite of someone who stands still.
const STANDING: u16 = 98;
/// How far pedestrians are above the ground, in blocks, as in OpenGTA.
const ELEVATION: f32 = 0.1;

pub struct Pedestrian {
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
}

impl Pedestrian {
    /// Stands on the ground below `position`.
    pub fn below(position: Vec3, map: &Map) -> Self {
        let ground = map.ground_below(position.x, position.z, position.y);
        Self {
            position: position.with_y(ground + ELEVATION),
        }
    }

    /// Moves the sprite to where the pedestrian is.
    pub fn transform(&self) -> Mat4 {
        Mat4::from_translation(self.position)
    }
}

/// How pedestrians look.
pub struct PedestrianSprites {
    pub atlas: SpriteAtlas,
    /// Around the origin.
    pub sprites: Vec<Quad>,
}

impl PedestrianSprites {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let standing =
            SpriteIdentifier::base(style.sprite_numbers.reindex(STANDING, SpriteType::Ped));
        let atlas = SpriteAtlas::new(style, [standing])?;
        let sprites = atlas
            .get(standing)
            .map(|sprite| flat_quad(Vec3::ZERO, Quat::IDENTITY, sprite.size, sprite.area))
            .into_iter()
            .collect();
        Ok(Self { atlas, sprites })
    }
}
