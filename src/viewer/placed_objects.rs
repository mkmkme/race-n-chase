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
    sprite_painter::SpriteSet,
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
/// The object sprite of a tree.
const TREE: u16 = 174;
/// How much higher than other objects trees are drawn, in blocks: above people on
/// the same ground.
const TREE_ELEVATION: f32 = 0.2;
/// The texture coordinates of an outline.
const WHOLE_AREA: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);
/// What a full turn is in the map.
const FULL_TURN: f32 = 1024.0;
/// The `remap` of a car that keeps the colours of its sprite. The numbers after
/// it stand for the remaps of its model.
const PLAIN_CAR: u8 = 128;
/// The sprites of burnt-out buses, motorcycles and other cars. That they belong to
/// these is a guess from their looks. OpenGTA has the last one for all cars.
const BUS_WRECK: u16 = 3;
const MOTORCYCLE_WRECK: u16 = 5;
const CAR_WRECK: u16 = 0;

/// The objects and parked cars of a city.
pub struct PlacedObjects {
    /// The sprites of the objects, without the cars.
    pub atlas: SpriteAtlas,
    /// Where those are, from the topmost of those at the same height.
    pub sprites: Vec<Quad>,
    /// One for each car, then one for the wreck of each.
    pub car_sprites: SpriteSet,
    /// The edges of the sprites, including the cars.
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
        let (cars, parked_cars): (Vec<_>, Vec<_>) = cars
            .into_iter()
            .filter(|car| parking_spots.insert((car.x, car.y)))
            .filter_map(|car| PlacedObject::car(car, style))
            .unzip();
        let objects: Vec<_> = objects
            .into_iter()
            .filter_map(|object| PlacedObject::object(object, style))
            .collect();

        let atlas = SpriteAtlas::new(style, objects.iter().filter_map(|object| object.sprite))?;
        let (sprites, mut sprite_borders): (Vec<_>, Vec<_>) = objects
            .iter()
            .filter_map(|object| {
                let sprite = atlas.get(object.sprite?)?;
                Some((
                    object.quad(sprite.size, object.sprite_elevation, sprite.area),
                    object.border(sprite.size),
                ))
            })
            .unzip();
        let wrecks = cars.iter().filter_map(|car| car.wreck);
        let car_sprites = cars.iter().filter_map(|car| car.sprite).chain(wrecks);
        let car_sprites = SpriteSet::new(style, car_sprites)?;
        let car_borders = cars.iter().zip(car_sprites.sprites());
        sprite_borders.extend(car_borders.map(|(car, sprite)| car.border(sprite.size)));
        let bounding_boxes = objects
            .iter()
            .chain(&cars)
            .flat_map(PlacedObject::bounding_box)
            .collect();
        Ok(Self {
            atlas,
            sprites,
            sprite_borders,
            bounding_boxes,
            car_sprites,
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
    /// What is left once it explodes, if it is a car.
    wreck: Option<SpriteIdentifier>,
    /// How far the sprite is above the object, in blocks.
    sprite_elevation: f32,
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
            wreck: None,
            sprite_elevation: 0.0,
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
        let sprite_elevation = if info.sprite_number == TREE {
            TREE_ELEVATION
        } else {
            0.0
        };
        Some(Self {
            sprite_elevation,
            ..Self::new(object, sprite, footprint, info.depth as f32)
        })
    }

    /// A car, also as something in the way of pedestrians and bullets.
    fn car(car: &MapObject, style: &Style) -> Option<(Self, ParkedCar)> {
        let Some(info) = style.find_car_by_model(car.kind) else {
            warn!("The style has no car model {}", car.kind);
            return None;
        };
        let sprite_type = info.sprite_type();
        let index = style
            .sprite_numbers
            .reindex(info.sprite_number, sprite_type);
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
        let wreck = match sprite_type {
            SpriteType::Bus => BUS_WRECK,
            SpriteType::Bike => MOTORCYCLE_WRECK,
            _ => CAR_WRECK,
        };
        let wreck = SpriteIdentifier::base(style.sprite_numbers.reindex(wreck, SpriteType::WCar));
        let car = Self {
            wreck: Some(wreck),
            ..Self::new(car, Some(sprite), footprint, f32::from(info.depth))
        };
        let parked_car = car.parked_car(info.damageable);
        Some((car, parked_car))
    }

    /// A flat quad, centred on the object and turned with it. `size` is in
    /// pixels and `elevation` in blocks above the object; `uv` is what the
    /// texture coordinates of the quad cover.
    fn quad(&self, size: Size, elevation: f32, uv: Rect) -> Quad {
        let center = self.position + Vec3::Y * elevation;
        flat_quad(center, self.rotation, size, uv)
    }

    /// The edges of the object's sprite, whose `size` is in pixels.
    fn border(&self, size: Size) -> Quad {
        self.quad(size, self.sprite_elevation + OUTLINE_ELEVATION, WHOLE_AREA)
    }

    fn parked_car(&self, health: u8) -> ParkedCar {
        let Size { width, height } = self.footprint;
        let size = Vec3::new(width, self.depth, height) / PIXELS_PER_BLOCK;
        ParkedCar::new(self.position, self.rotation, size, health)
    }

    /// The bottom and top of the object's box, which starts at the object and,
    /// as in OpenGTA, has only half its depth.
    fn bounding_box(&self) -> [Quad; 2] {
        [0.0, self.depth / 2.0 / PIXELS_PER_BLOCK]
            .map(|elevation| self.quad(self.footprint, OUTLINE_ELEVATION + elevation, WHOLE_AREA))
    }
}
