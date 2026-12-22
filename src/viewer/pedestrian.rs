use glam::{Mat4, Quat, Vec3};
use miniquad::KeyCode;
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
/// In blocks per second, as in OpenGTA.
const WALKING_SPEED: f32 = 1.0;
/// In radians per second, as in OpenGTA.
const TURNING_SPEED: f32 = 200.0_f32.to_radians();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walk {
    Forwards,
    Backwards,
}

impl Walk {
    fn for_key(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::I => Some(Self::Forwards),
            KeyCode::K => Some(Self::Backwards),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Left,
    Right,
}

impl Turn {
    fn for_key(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::J => Some(Self::Left),
            KeyCode::L => Some(Self::Right),
            _ => None,
        }
    }
}

pub struct Pedestrian {
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
    /// Counterclockwise from south, as seen from above, in radians.
    rotation: f32,
    walk: Option<Walk>,
    turn: Option<Turn>,
}

impl Pedestrian {
    /// Stands on the ground below `position`.
    pub fn below(position: Vec3, map: &Map) -> Self {
        Self {
            position: on_ground(position, map),
            rotation: 0.0,
            walk: None,
            turn: None,
        }
    }

    pub fn key_down(&mut self, key: KeyCode) {
        self.walk = Walk::for_key(key).or(self.walk);
        self.turn = Turn::for_key(key).or(self.turn);
    }

    /// Releasing a key does not stop what another one has started since.
    pub fn key_up(&mut self, key: KeyCode) {
        if self.walk == Walk::for_key(key) {
            self.walk = None;
        }
        if self.turn == Turn::for_key(key) {
            self.turn = None;
        }
    }

    pub fn stop(&mut self) {
        self.walk = None;
        self.turn = None;
    }

    /// Walk and turn for some seconds. Returns whether there was any of that.
    pub fn advance(&mut self, seconds: f32, map: &Map) -> bool {
        let angle = seconds * TURNING_SPEED;
        match self.turn {
            Some(Turn::Left) => self.rotation += angle,
            Some(Turn::Right) => self.rotation -= angle,
            None => {}
        }
        if let Some(walk) = self.walk {
            let step = self.heading() * seconds * WALKING_SPEED;
            let position = match walk {
                Walk::Forwards => self.position + step,
                Walk::Backwards => self.position - step,
            };
            self.position = on_ground(position, map);
        }
        self.walk.is_some() || self.turn.is_some()
    }

    /// Moves the sprite to where the pedestrian is.
    pub fn transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.rotation), self.position)
    }

    fn heading(&self) -> Vec3 {
        Vec3::new(self.rotation.sin(), 0.0, self.rotation.cos())
    }
}

/// Where somebody stands on the ground below `position`.
fn on_ground(position: Vec3, map: &Map) -> Vec3 {
    let ground = map.ground_below(position.x, position.z, position.y);
    position.with_y(ground + ELEVATION)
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
