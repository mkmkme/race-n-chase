use std::{iter, ops::Range};

use glam::{Mat4, Quat, Vec3};
use miniquad::KeyCode;
use race_n_chase::{
    map::Map,
    style::{SpriteType, Style, StyleError},
};

use super::{
    obstacles,
    parked_car::ParkedCar,
    quad_mesh::{flat_quad, Quad},
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::{
    geometry::{Rect, Size},
    sprite_cache::SpriteIdentifier,
};

/// The pedestrian sprite of someone who stands still.
const STANDING: u16 = 98;
/// The pedestrian sprites of someone who walks. OpenGTA leaves out the last one
/// here and below, although the second half mirrors the first.
const WALKING: Range<u16> = 0..8;
/// The pedestrian sprites of someone who runs.
const RUNNING: Range<u16> = 8..16;
/// How many sprites are shown per second, as in OpenGTA.
const ANIMATION_SPEED: f32 = 7.0;
/// How far pedestrians are above the ground, in blocks, as in OpenGTA.
pub const ELEVATION: f32 = 0.1;
/// How far above a pedestrian the ground can be, in blocks. In a long frame, a
/// step at the top of a slope can end below the bridge that the slope leads to.
const STEP_UP: f32 = 0.1;
/// How far down pedestrians step without falling, in blocks, as in OpenGTA.
const STEP_DOWN: f32 = 0.2;
/// How fast a fall gets faster, in blocks per second squared. In OpenGTA this
/// depends on the frame rate: at 60 fps it is the same.
const GRAVITY: f32 = 30.0;
/// In blocks per second, as in OpenGTA.
const WALKING_SPEED: f32 = 1.0;
/// In blocks per second, as in OpenGTA.
const RUNNING_SPEED: f32 = 1.5;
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
    /// Whether they run when they go forwards. Nobody runs backwards.
    runs: bool,
    /// Which of the outfits in [`PedestrianSprites`] they wear.
    pub outfit: usize,
    /// For how many seconds they have walked or run without standing still. Walking
    /// backwards takes time off again.
    walked: f32,
    /// In blocks per second, while they fall.
    fall_speed: Option<f32>,
}

impl Pedestrian {
    /// Stands on the ground below `position`.
    pub fn below(position: Vec3, map: &Map, outfit: usize) -> Self {
        Self {
            position: position.with_y(standing_height(position, map)),
            rotation: 0.0,
            walk: None,
            turn: None,
            runs: false,
            outfit,
            walked: 0.0,
            fall_speed: None,
        }
    }

    pub fn key_down(&mut self, key: KeyCode, repeat: bool) {
        if matches!(key, KeyCode::LeftShift | KeyCode::RightShift) && !repeat {
            self.runs = !self.runs;
        }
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

    /// Walk, turn and fall for some seconds. Returns whether there was any of that.
    pub fn advance(&mut self, seconds: f32, map: &Map, cars: &[ParkedCar]) -> bool {
        let angle = seconds * TURNING_SPEED;
        match self.turn {
            Some(Turn::Left) => self.rotation += angle,
            Some(Turn::Right) => self.rotation -= angle,
            None => {}
        }
        if let Some(walk) = self.walk {
            let forwards = match walk {
                Walk::Forwards => seconds,
                Walk::Backwards => -seconds,
            };
            self.walked += forwards;
            let speed = if self.is_running() {
                RUNNING_SPEED
            } else {
                WALKING_SPEED
            };
            // As in OpenGTA, they move their legs in the air but get nowhere.
            if self.fall_speed.is_none() {
                let step = self.heading() * forwards * speed;
                self.position = obstacles::walk(map, cars, self.position, step);
            }
        } else {
            self.walked = 0.0;
        }
        self.follow_ground(seconds, map);
        self.walk.is_some() || self.turn.is_some() || self.fall_speed.is_some()
    }

    /// Stay on the ground, or fall for some seconds if it is too far below.
    fn follow_ground(&mut self, seconds: f32, map: &Map) {
        let standing_height = standing_height(self.position, map);
        if self.fall_speed.is_none() && self.position.y - standing_height <= STEP_DOWN {
            self.position.y = standing_height;
            return;
        }
        let speed_before = self.fall_speed.unwrap_or(0.0);
        let speed = speed_before + seconds * GRAVITY;
        self.position.y -= seconds * (speed_before + speed) / 2.0;
        if self.position.y > standing_height {
            self.fall_speed = Some(speed);
        } else {
            self.position.y = standing_height;
            self.fall_speed = None;
        }
    }

    /// Turns [`PedestrianSprites::pixel`] into a sprite of `size` pixels where the
    /// pedestrian is.
    pub fn transform(&self, size: Size) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::new(size.width, 1.0, size.height),
            Quat::from_rotation_y(self.rotation),
            self.position,
        )
    }

    /// Which sprite of an outfit shows what they do.
    pub fn sprite(&self) -> usize {
        if self.walk.is_none() {
            return 0;
        }
        let (first, frames) = if self.is_running() {
            (1 + WALKING.len(), RUNNING.len())
        } else {
            (1, WALKING.len())
        };
        let frame = (self.walked * ANIMATION_SPEED).floor() as i32;
        first + frame.rem_euclid(frames as i32) as usize
    }

    fn is_running(&self) -> bool {
        self.runs && self.walk == Some(Walk::Forwards)
    }

    fn heading(&self) -> Vec3 {
        Vec3::new(self.rotation.sin(), 0.0, self.rotation.cos())
    }
}

/// How high somebody is who stands on the ground below `position`.
fn standing_height(position: Vec3, map: &Map) -> f32 {
    map.ground_below(position.x, position.z, position.y + STEP_UP) + ELEVATION
}

/// How pedestrians look.
pub struct PedestrianSprites {
    pub atlas: SpriteAtlas,
    /// The sprites of each outfit: standing first, then walking, then running.
    pub outfits: Vec<Vec<AtlasSprite>>,
}

impl PedestrianSprites {
    pub fn new(style: &Style) -> Result<Self, StyleError> {
        let base_ids: Vec<_> = iter::once(STANDING)
            .chain(WALKING)
            .chain(RUNNING)
            .map(|number| {
                SpriteIdentifier::base(style.sprite_numbers.reindex(number, SpriteType::Ped))
            })
            .collect();
        let dressed = |remap| {
            base_ids.iter().map(move |&id| SpriteIdentifier {
                remap: Some(remap),
                ..id
            })
        };
        let atlas = SpriteAtlas::new(style, style.clothes.iter().copied().flat_map(dressed))?;
        let outfits = style
            .clothes
            .iter()
            .map(|&remap| dressed(remap).filter_map(|id| atlas.get(id)).collect())
            .collect();
        Ok(Self { atlas, outfits })
    }

    /// A quad of one pixel around the origin, to draw any of the sprites with.
    pub fn pixel() -> Quad {
        let size = Size {
            width: 1.0,
            height: 1.0,
        };
        flat_quad(
            Vec3::ZERO,
            Quat::IDENTITY,
            size,
            Rect::new(0.0, 0.0, 1.0, 1.0),
        )
    }
}
