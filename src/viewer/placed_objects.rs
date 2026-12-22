use std::{collections::HashSet, f32::consts::TAU};

use glam::{Quat, Vec3};
use race_n_chase::{
    map::{Map, MapObject, MAP_HEIGHT},
    style::{SpriteType, Style, StyleError},
};

use super::{
    quad_mesh::{Quad, Vertex},
    sprite_atlas::{AtlasSprite, SpriteAtlas},
};
use crate::sprite_cache::SpriteIdentifier;

const PIXELS_PER_BLOCK: f32 = MapObject::PIXELS_PER_BLOCK as f32;
/// How far objects are above where the map puts them, in blocks, which keeps
/// them clear of the ground.
const ELEVATION: f32 = 0.05;
/// What a full turn is in the map.
const FULL_TURN: f32 = 1024.0;
/// The `remap` of a car that keeps the colours of its sprite. The numbers after
/// it stand for the remaps of its model.
const PLAIN_CAR: u8 = 128;

/// The objects and parked cars of a city.
pub struct PlacedObjects {
    pub atlas: SpriteAtlas,
    /// From the topmost of those at the same height: objects cover cars.
    pub sprites: Vec<Quad>,
}

impl PlacedObjects {
    pub fn new(map: &Map, style: &Style) -> Result<Self, StyleError> {
        let (cars, objects): (Vec<_>, Vec<_>) =
            map.objects.iter().partition(|object| object.is_car());
        // NYC has some cars twice.
        let mut parking_spots = HashSet::new();
        let cars = cars
            .into_iter()
            .filter(|car| parking_spots.insert((car.x, car.y)))
            .filter_map(|car| Some((car, car_sprite(car, style)?)));
        let objects = objects
            .into_iter()
            .filter_map(|object| Some((object, object_sprite(object, style)?)));
        let placed: Vec<_> = objects.chain(cars).collect();

        let atlas = SpriteAtlas::new(style, placed.iter().map(|&(_, sprite)| sprite))?;
        let sprites = placed
            .iter()
            .filter_map(|&(object, sprite)| Some(sprite_quad(object, atlas.get(sprite)?)))
            .collect();
        Ok(Self { atlas, sprites })
    }
}

/// Lay an object's sprite flat, centred on where the map puts the object.
fn sprite_quad(object: &MapObject, sprite: AtlasSprite) -> Quad {
    let [x, y, z] =
        [object.x, object.y, object.z].map(|position| f32::from(position) / PIXELS_PER_BLOCK);
    let center = Vec3::new(x, f32::from(MAP_HEIGHT) - z + ELEVATION, y);
    let turn = Quat::from_rotation_y(f32::from(object.rotation) / FULL_TURN * TAU);
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|[right, down]| {
        let from_center = Vec3::new(
            (right - 0.5) * sprite.size.width,
            0.0,
            (down - 0.5) * sprite.size.height,
        ) / PIXELS_PER_BLOCK;
        Vertex {
            position: (center + turn * from_center).to_array(),
            uv: [
                sprite.area.x + right * sprite.area.width,
                sprite.area.y + down * sprite.area.height,
            ],
        }
    })
}

/// The sprite of an object, unless it is invisible.
fn object_sprite(object: &MapObject, style: &Style) -> Option<SpriteIdentifier> {
    let Some(info) = style.objects.get(usize::from(object.kind)) else {
        warn!("The style has no object {}", object.kind);
        return None;
    };
    info.is_visible().then(|| {
        SpriteIdentifier::base(
            style
                .sprite_numbers
                .reindex(info.sprite_number, SpriteType::Object),
        )
    })
}

fn car_sprite(car: &MapObject, style: &Style) -> Option<SpriteIdentifier> {
    let Some(info) = style.find_car_by_model(car.kind) else {
        warn!("The style has no car model {}", car.kind);
        return None;
    };
    let index = style
        .sprite_numbers
        .reindex(info.sprite_number, info.sprite_type());
    let remap = car
        .remap
        .checked_sub(PLAIN_CAR + 1)
        .and_then(|remap| info.remaps.get(usize::from(remap)).copied());
    Some(SpriteIdentifier {
        remap,
        ..SpriteIdentifier::base(index)
    })
}
