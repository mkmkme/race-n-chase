use std::{collections::HashSet, f32::consts::TAU};

use glam::{Quat, Vec3};
use race_n_chase::{
    map::{Map, MapObject, MAP_HEIGHT},
    style::{SpriteType, Style, StyleError},
};

use super::{
    parked_car::ParkedCar,
    quad_mesh::{flat_quad, Quad, PIXELS_PER_BLOCK},
    sprite_atlas::SpriteAtlas,
};
use crate::{
    geometry::{Rect, Size},
    sprite_cache::SpriteIdentifier,
};

/// How far objects are above where the map puts them, in blocks, which keeps
/// them clear of the ground.
const ELEVATION: f32 = 0.05;
/// How far outlines are above their objects, in blocks, to be seen on them.
const OUTLINE_ELEVATION: f32 = 0.01;
/// The texture coordinates of an outline.
const WHOLE_AREA: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);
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
    /// The edges of the sprites.
    pub sprite_borders: Vec<Quad>,
    /// The bottoms and tops of the boxes that objects take up, whether they are
    /// visible or not.
    pub bounding_boxes: Vec<Quad>,
    pub parked_cars: Vec<ParkedCar>,
}

impl PlacedObjects {
    pub fn new(map: &Map, style: &Style) -> Result<Self, StyleError> {
        let (cars, objects): (Vec<_>, Vec<_>) =
            map.objects.iter().partition(|object| object.is_car());
        // NYC has some cars twice.
        let mut parking_spots = HashSet::new();
        let cars: Vec<_> = cars
            .into_iter()
            .filter(|car| parking_spots.insert((car.x, car.y)))
            .filter_map(|car| PlacedObject::car(car, style))
            .collect();
        let parked_cars = cars.iter().map(PlacedObject::parked_car).collect();
        let placed: Vec<_> = objects
            .into_iter()
            .filter_map(|object| PlacedObject::object(object, style))
            .chain(cars)
            .collect();

        let atlas = SpriteAtlas::new(style, placed.iter().filter_map(|object| object.sprite))?;
        let (sprites, sprite_borders) = placed
            .iter()
            .filter_map(|object| {
                let sprite = atlas.get(object.sprite?)?;
                Some((
                    object.quad(sprite.size, 0.0, sprite.area),
                    object.quad(sprite.size, OUTLINE_ELEVATION, WHOLE_AREA),
                ))
            })
            .unzip();
        let bounding_boxes = placed.iter().flat_map(PlacedObject::bounding_box).collect();
        Ok(Self {
            atlas,
            sprites,
            sprite_borders,
            bounding_boxes,
            parked_cars,
        })
    }
}

/// An object with what its style says about it.
struct PlacedObject {
    /// In blocks: x goes east, y up and z south.
    position: Vec3,
    rotation: Quat,
    /// `None` if the object is invisible.
    sprite: Option<SpriteIdentifier>,
    /// The size of the object, not of its sprite, in pixels.
    footprint: Size,
    /// In pixels.
    depth: f32,
}

impl PlacedObject {
    fn new(
        object: &MapObject,
        sprite: Option<SpriteIdentifier>,
        footprint: Size,
        depth: f32,
    ) -> Self {
        let [x, y, z] =
            [object.x, object.y, object.z].map(|position| f32::from(position) / PIXELS_PER_BLOCK);
        Self {
            position: Vec3::new(x, f32::from(MAP_HEIGHT) - z + ELEVATION, y),
            rotation: Quat::from_rotation_y(f32::from(object.rotation) / FULL_TURN * TAU),
            sprite,
            footprint,
            depth,
        }
    }

    fn object(object: &MapObject, style: &Style) -> Option<Self> {
        let Some(info) = style.objects.get(usize::from(object.kind)) else {
            warn!("The style has no object {}", object.kind);
            return None;
        };
        let sprite = info.is_visible().then(|| {
            SpriteIdentifier::base(
                style
                    .sprite_numbers
                    .reindex(info.sprite_number, SpriteType::Object),
            )
        });
        let footprint = Size {
            width: info.width as f32,
            height: info.height as f32,
        };
        Some(Self::new(object, sprite, footprint, info.depth as f32))
    }

    fn car(car: &MapObject, style: &Style) -> Option<Self> {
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
        let sprite = SpriteIdentifier {
            remap,
            ..SpriteIdentifier::base(index)
        };
        let footprint = Size {
            width: f32::from(info.width),
            height: f32::from(info.height),
        };
        Some(Self::new(
            car,
            Some(sprite),
            footprint,
            f32::from(info.depth),
        ))
    }

    /// A flat quad, centred on the object and turned with it. `size` is in
    /// pixels and `elevation` in blocks above the object; `uv` is what the
    /// texture coordinates of the quad cover.
    fn quad(&self, size: Size, elevation: f32, uv: Rect) -> Quad {
        let center = self.position + Vec3::Y * elevation;
        flat_quad(center, self.rotation, size, uv)
    }

    /// The object as something in the way of pedestrians.
    fn parked_car(&self) -> ParkedCar {
        let Size { width, height } = self.footprint;
        let size = Vec3::new(width, self.depth, height) / PIXELS_PER_BLOCK;
        ParkedCar::new(self.position, self.rotation, size)
    }

    /// The bottom and top of the object's box, which starts at the object and,
    /// as in OpenGTA, has only half its depth.
    fn bounding_box(&self) -> [Quad; 2] {
        [0.0, self.depth / 2.0 / PIXELS_PER_BLOCK]
            .map(|elevation| self.quad(self.footprint, OUTLINE_ELEVATION + elevation, WHOLE_AREA))
    }
}
