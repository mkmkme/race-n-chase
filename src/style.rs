//! The parts that the G24 and GRY style formats share.

use std::{
    array,
    io::{self, Read},
};

use log::{debug, info, warn};
use thiserror::Error;

use crate::{
    g24parser::{G24Parser, G24_VERSION},
    gryparser::{GryParser, GRY_VERSION},
    tiles::{Tile, TileAnimation, TileKind, Tiles},
};

const TILE_SIZE: u64 = 4096;
const SPRITE_PAGE_SIDE: usize = 256;
const SPRITE_TYPE_COUNT: usize = 21;
pub(crate) const EXPECTED_SPRITE_NUMBER: u32 = (SPRITE_TYPE_COUNT * size_of::<u16>()) as u32;
const CAR_INFO_SIZE: usize = 174;
const HLS_REMAPS_OFFSET: usize = 22;
pub(crate) const GRY_REMAPS_OFFSET: usize = 94;
const DOOR_INFO_SIZE: usize = 8;
pub(crate) const OBJECT_INFO_SIZE: usize = 20;
const MAX_DOORS: i16 = 2;
const BARRIER_STATUS: i8 = 3;
/// How many alternative colours a style stores for each car.
pub const REMAPS_PER_CAR: u8 = 12;

/// Sprite categories in the order stored in a style file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SpriteType {
    Arrow,
    Digits,
    Boat,
    Box,
    Bus,
    Car,
    Object,
    Ped,
    Speedo,
    Tank,
    TrafficLights,
    Train,
    TrDoors,
    Bike,
    Tram,
    WBus,
    WCar,
    Ex,
    TumCar,
    TumTruck,
    Ferry,
}

impl SpriteType {
    pub const ALL: [SpriteType; SPRITE_TYPE_COUNT] = [
        SpriteType::Arrow,
        SpriteType::Digits,
        SpriteType::Boat,
        SpriteType::Box,
        SpriteType::Bus,
        SpriteType::Car,
        SpriteType::Object,
        SpriteType::Ped,
        SpriteType::Speedo,
        SpriteType::Tank,
        SpriteType::TrafficLights,
        SpriteType::Train,
        SpriteType::TrDoors,
        SpriteType::Bike,
        SpriteType::Tram,
        SpriteType::WBus,
        SpriteType::WCar,
        SpriteType::Ex,
        SpriteType::TumCar,
        SpriteType::TumTruck,
        SpriteType::Ferry,
    ];

    /// The category name OpenGTA shows in its labels.
    pub fn name(self) -> &'static str {
        match self {
            SpriteType::Arrow => "arrow",
            SpriteType::Digits => "digits",
            SpriteType::Boat => "boat",
            SpriteType::Box => "box",
            SpriteType::Bus => "bus",
            SpriteType::Car => "car",
            SpriteType::Object => "object",
            SpriteType::Ped => "ped",
            SpriteType::Speedo => "speedo",
            SpriteType::Tank => "tank",
            SpriteType::TrafficLights => "traffic_lights",
            SpriteType::Train => "train",
            SpriteType::TrDoors => "trdoors",
            SpriteType::Bike => "bike",
            SpriteType::Tram => "tram",
            SpriteType::WBus => "wbus",
            SpriteType::WCar => "wcar",
            SpriteType::Ex => "ex",
            SpriteType::TumCar => "tumcar",
            SpriteType::TumTruck => "tumtruck",
            SpriteType::Ferry => "ferry",
        }
    }
}

#[derive(Debug)]
pub struct SpriteNumbers([u16; SPRITE_TYPE_COUNT]);

impl SpriteNumbers {
    pub fn count_by_type(&self, sprite_type: SpriteType) -> u16 {
        self.0[sprite_type as usize]
    }

    /// Convert a category-relative offset to an index in the sprite table.
    pub fn reindex(&self, id: u16, sprite_type: SpriteType) -> u16 {
        self.0[..sprite_type as usize]
            .iter()
            .copied()
            .fold(id, u16::wrapping_add)
    }
}

#[derive(Debug)]
pub struct DeltaInfo {
    pub size: u16,
    /// Byte offset from the start of the sprite graphics section.
    pub offset: u32,
}

/// Which deltas to draw over a sprite.
///
/// As in OpenGTA, 0 to 19 are the sprite's own deltas, while 20 to 23 and 24
/// to 27 are deltas 6 to 9 and 11 to 14, the opening doors, mirrored to the
/// other side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DeltaSet(u32);

impl DeltaSet {
    /// How many deltas can be drawn without mirroring.
    pub const UNMIRRORED: u8 = 20;
    const END: u8 = 28;

    pub fn insert(&mut self, delta: u8) {
        assert!(delta < Self::END, "delta {delta} is out of range");
        self.0 |= 1 << delta;
    }

    pub fn remove(&mut self, delta: u8) {
        assert!(delta < Self::END, "delta {delta} is out of range");
        self.0 &= !(1 << delta);
    }

    pub fn contains(self, delta: u8) -> bool {
        delta < Self::END && self.0 & (1 << delta) != 0
    }

    /// The set as OpenGTA's bit mask.
    pub fn bits(self) -> u32 {
        self.0
    }

    /// The sprite's delta that `delta` draws, and whether it is mirrored.
    pub fn source(delta: u8) -> (u8, bool) {
        match delta {
            24.. => (delta - 24 + 11, true),
            20.. => (delta - 20 + 6, true),
            _ => (delta, false),
        }
    }

    fn iter(self) -> impl Iterator<Item = u8> {
        (0..Self::END).filter(move |&delta| self.contains(delta))
    }
}

#[derive(Debug)]
pub struct SpriteInfo {
    pub width: u8,
    pub height: u8,
    pub size: u16,
    pub clut: u16,
    pub x_offset: u8,
    pub y_offset: u8,
    pub page: u16,
    pub deltas: Vec<DeltaInfo>,
}

/// A door position, in pixels from the car's centre.
#[derive(Debug)]
pub struct DoorInfo {
    pub x: i16,
    pub y: i16,
    pub object: i16,
    pub delta: i16,
}

/// A vehicle model's record from the car info section. The names follow
/// OpenGTA; it does not say what the units are.
#[derive(Debug)]
pub struct CarInfo {
    pub width: i16,
    pub height: i16,
    pub depth: i16,
    /// Offset of the car's sprite within its vehicle type's category.
    pub sprite_number: u16,
    pub weight: i16,
    pub max_speed: i16,
    pub min_speed: i16,
    pub acceleration: i16,
    pub braking: i16,
    pub grip: i16,
    pub handling: i16,
    pub hls_remaps: [HlsRemap; REMAPS_PER_CAR as usize],
    /// Remap tables of the GRY styles, which G24 ones store as well.
    pub gry_remaps: [u8; REMAPS_PER_CAR as usize],
    pub vehicle_type: u8,
    pub model: u8,
    pub turning: u8,
    pub damageable: u8,
    pub value: [u16; 4],
    pub center_x: i8,
    pub center_y: i8,
    pub moment: u32,
    pub physics: CarPhysics,
    pub turn_ratio: i16,
    pub drive_wheel_offset: i16,
    pub steering_wheel_offset: i16,
    pub convertible: u8,
    pub engine: u8,
    pub radio: u8,
    pub horn: u8,
    pub sound_function: u8,
    pub fast_change: u8,
    /// The remaps that give the car its alternative colours in this style.
    pub remaps: [u16; REMAPS_PER_CAR as usize],
    pub doors: Vec<DoorInfo>,
}

impl CarInfo {
    /// OpenGTA's name for the vehicle type; empty for those it does not name.
    pub fn vehicle_type_name(&self) -> &'static str {
        match self.vehicle_type {
            0 => "bus",
            3 => "motorcycle",
            4 => "car",
            8 => "train",
            _ => "",
        }
    }

    /// The category that the car's sprite is in.
    pub fn sprite_type(&self) -> SpriteType {
        match self.vehicle_type {
            0 => SpriteType::Bus,
            3 => SpriteType::Bike,
            8 => SpriteType::Train,
            _ => SpriteType::Car,
        }
    }
}

/// The record of a kind of object that a map can place. The names follow
/// OpenGTA; it does not say what the status is or how `aux` is used. Objects
/// of status 3 are barriers.
#[derive(Debug)]
pub struct ObjectInfo {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    /// Offset of the object's sprite within the object category.
    pub sprite_number: u16,
    pub weight: u16,
    pub aux: u16,
    pub status: i8,
    /// How many objects this one breaks into; 0 in all the game's styles.
    pub into_count: u8,
}

impl ObjectInfo {
    fn new(record: &[u8; OBJECT_INFO_SIZE]) -> Self {
        let u16_at = |offset: usize| u16::from_le_bytes([record[offset], record[offset + 1]]);
        let u32_at =
            |offset: usize| u32::from_le_bytes([0, 1, 2, 3].map(|byte| record[offset + byte]));
        Self {
            width: u32_at(0),
            height: u32_at(4),
            depth: u32_at(8),
            sprite_number: u16_at(12),
            weight: u16_at(14),
            aux: u16_at(16),
            status: record[18].cast_signed(),
            into_count: record[19],
        }
    }

    /// Whether to draw objects of this kind. Barriers all have the sprite of a
    /// tyre, but are up to three blocks long and one block high.
    pub fn is_visible(&self) -> bool {
        self.status != BARRIER_STATUS
    }
}

/// How to change a car's hue, lightness and saturation.
#[derive(Debug)]
pub struct HlsRemap {
    pub hue: i16,
    pub lightness: i16,
    pub saturation: i16,
}

/// The values of a car record that are stored as 16.16 fixed point.
#[derive(Debug)]
pub struct CarPhysics {
    pub mass: f64,
    pub thrust: f64,
    pub tyre_adhesion_x: f64,
    pub tyre_adhesion_y: f64,
    pub hand_brake_friction: f64,
    pub foot_brake_friction: f64,
    pub front_brake_bias: f64,
    pub back_end_slide: f64,
    pub hand_brake_slide: f64,
}

/// How many colours a sprite can have.
pub const COLORS_PER_PALETTE: usize = 256;
/// The RGBA colour of each colour index.
pub type Palette = [[u8; 4]; COLORS_PER_PALETTE];

pub struct SpriteBitmap {
    pub width: u8,
    pub height: u8,
    /// RGBA pixels in top-to-bottom row order.
    pub pixels: Vec<u8>,
}

pub struct TileBitmap {
    /// `TILE_SIDE` rows of as many colour indices.
    pub pixels: Vec<u8>,
    pub palette: Palette,
}

/// How a style file turns colour indices into colours.
pub(crate) trait StyleColors {
    /// The RGB value of each colour index, for a sprite with the given clut.
    fn sprite_colors(&self, clut: u16, remap: Option<u16>) -> Option<[[u8; 3]; 256]>;

    /// The RGB value of each colour index, for the tile at `position` among
    /// the tiles of all kinds.
    fn tile_colors(&self, tile: Tile, position: usize, remap: u8) -> Option<[[u8; 3]; 256]>;
}

/// A style file: what a city and everything in it look like.
pub struct Style {
    pub sprite_numbers: SpriteNumbers,
    pub cars: Vec<CarInfo>,
    pub objects: Vec<ObjectInfo>,
    /// The remaps that give pedestrians other clothes.
    pub clothes: Vec<u16>,
    pub animations: Vec<TileAnimation>,
    pub(crate) tiles: Tiles,
    pub(crate) sprite_info: Vec<SpriteInfo>,
    pub(crate) sprite_graphics: Vec<u8>,
    pub(crate) colors: Box<dyn StyleColors>,
}

impl Style {
    pub fn find_car_by_model(&self, model: u8) -> Option<&CarInfo> {
        self.cars.iter().find(|car| car.model == model)
    }

    /// How many deltas a sprite has; none if there is no such sprite.
    pub fn delta_count(&self, id: usize) -> usize {
        self.sprite_info.get(id).map_or(0, |info| info.deltas.len())
    }

    pub fn tile_count(&self, kind: TileKind) -> usize {
        self.tiles.count(kind)
    }

    /// Decode a tile. `remap`, 0 to 3, changes its colours. The pixels that are
    /// see-through in a flat block have an alpha of 0; other blocks show their
    /// colours too.
    pub fn tile_bitmap(&self, tile: Tile, remap: u8) -> Result<TileBitmap, StyleError> {
        let position = self
            .tiles
            .position(tile)
            .ok_or(StyleError::InvalidTile(tile))?;
        let colors = self
            .colors
            .tile_colors(tile, position, remap)
            .ok_or(StyleError::InvalidTilePalette { tile, remap })?;
        Ok(TileBitmap {
            pixels: self.tiles.indices(position).collect(),
            palette: array::from_fn(|index| rgba(&colors, index as u8)),
        })
    }

    /// Decode a sprite with `deltas` drawn over it, skipping those it lacks.
    /// `remap`, one of a car's remaps or of the clothes, changes its colours.
    pub fn sprite_bitmap(
        &self,
        id: usize,
        remap: Option<u16>,
        deltas: DeltaSet,
    ) -> Result<SpriteBitmap, StyleError> {
        let palette = self.sprite_palette(id, remap)?;
        self.sprite_bitmap_in(id, &palette, deltas)
    }

    /// The colours of a sprite, or of `remap` if there is one.
    pub fn sprite_palette(&self, id: usize, remap: Option<u16>) -> Result<Palette, StyleError> {
        let info = self
            .sprite_info
            .get(id)
            .ok_or(StyleError::InvalidSpriteIndex(id))?;
        let colors = self
            .colors
            .sprite_colors(info.clut, remap)
            .ok_or(StyleError::InvalidSpritePalette(id))?;
        Ok(array::from_fn(|index| rgba(&colors, index as u8)))
    }

    /// Decode a sprite like [`Self::sprite_bitmap`], but in other colours.
    pub fn sprite_bitmap_in(
        &self,
        id: usize,
        palette: &Palette,
        deltas: DeltaSet,
    ) -> Result<SpriteBitmap, StyleError> {
        let info = self
            .sprite_info
            .get(id)
            .ok_or(StyleError::InvalidSpriteIndex(id))?;
        let x = usize::from(info.x_offset);
        let y = usize::from(info.y_offset);
        let width = usize::from(info.width);
        let height = usize::from(info.height);
        if x + width > SPRITE_PAGE_SIDE || y + height > SPRITE_PAGE_SIDE {
            return Err(StyleError::InvalidSpritePage(id));
        }

        let mut indices = Vec::with_capacity(width * height);
        for row in y..y + height {
            let row = usize::from(info.page) * SPRITE_PAGE_SIDE + row;
            let start = row * SPRITE_PAGE_SIDE + x;
            let pixels = self
                .sprite_graphics
                .get(start..start + width)
                .ok_or(StyleError::InvalidSpritePage(id))?;
            indices.extend_from_slice(pixels);
        }
        for delta in deltas.iter() {
            let (delta, mirror) = DeltaSet::source(delta);
            if let Some(delta) = info.deltas.get(usize::from(delta)) {
                self.apply_delta(delta, &mut indices, width, mirror)
                    .ok_or(StyleError::InvalidSpriteDelta(id))?;
            }
        }

        let mut pixels = Vec::with_capacity(width * height * 4);
        for index in indices {
            pixels.extend_from_slice(&palette[usize::from(index)]);
        }

        Ok(SpriteBitmap {
            width: info.width,
            height: info.height,
            pixels,
        })
    }

    /// Draw a delta over a sprite's colour indices, or return `None` if it
    /// does not fit. A delta is a list of runs: how far to skip from the end
    /// of the previous run, a length, and that many colour indices. Skips
    /// count pixels of the whole sprite page, not of the sprite.
    fn apply_delta(
        &self,
        delta: &DeltaInfo,
        indices: &mut [u8],
        width: usize,
        mirror: bool,
    ) -> Option<()> {
        let mut data = self
            .sprite_graphics
            .get(delta.offset as usize..)?
            .get(..usize::from(delta.size))?;
        let mut position = 0;
        while !data.is_empty() {
            let (&[skip_low, skip_high, length], rest) = data.split_first_chunk()?;
            let (run, rest) = rest.split_at_checked(usize::from(length))?;
            position += usize::from(u16::from_le_bytes([skip_low, skip_high]));
            for &index in run {
                let (row, column) = (position / SPRITE_PAGE_SIDE, position % SPRITE_PAGE_SIDE);
                if column >= width {
                    return None;
                }
                let column = if mirror { width - 1 - column } else { column };
                *indices.get_mut(row * width + column)? = index;
                position += 1;
            }
            data = rest;
        }
        Some(())
    }
}

/// Look up a pixel's colour; colour index 0 is transparent.
fn rgba(colors: &[[u8; 3]; 256], index: u8) -> [u8; 4] {
    let [red, green, blue] = colors[usize::from(index)];
    let alpha = if index == 0 { 0 } else { 255 };
    [red, green, blue, alpha]
}

#[derive(Debug, Error)]
pub enum StyleError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Invalid header magic version, expected {expected}, got {version}")]
    InvalidHeaderMagicVersion { expected: u32, version: u32 },
    #[error("Unknown style version {0}, expected 325 (GRY) or 336 (G24)")]
    UnknownVersion(u32),
    #[error("Invalid sprite number, expected 42, got {0}")]
    InvalidSpriteNumber(u32),
    #[error("Tile texture section sizes must be multiples of 4096")]
    InvalidTileSizes,
    #[error("Invalid animation kind {0}, expected 0 (side) or 1 (lid)")]
    InvalidAnimationKind(u8),
    #[error("There is no tile {} of kind {:?}", .0.number, .0.kind)]
    InvalidTile(Tile),
    #[error("Tile {} of kind {:?} has no valid palette {remap}", tile.number, tile.kind)]
    InvalidTilePalette { tile: Tile, remap: u8 },
    #[error("Sprite info size mismatch: {width}x{height} != {size}")]
    InvalidSpriteSize { width: u8, height: u8, size: u16 },
    #[error("Invalid sprite delta count {0}, expected at most 32")]
    InvalidDeltaCount(u8),
    #[error("Object info section size {0} is not a multiple of 20")]
    InvalidObjectInfoSize(u32),
    #[error("Car info has {0} doors (at most 2 expected)")]
    InvalidDoorCount(i16),
    #[error("Palette index section size must be a multiple of 2")]
    InvalidPaletteIndexSize,
    #[error("Palette and remap sizes are {palette} and {remap_tables}, expected 768 and 65536")]
    InvalidPaletteSizes { palette: u32, remap_tables: u32 },
    #[error("Sprite index {0} is out of range")]
    InvalidSpriteIndex(usize),
    #[error("Sprite {0} has an invalid graphics page or rectangle")]
    InvalidSpritePage(usize),
    #[error("Sprite {0} has an invalid palette")]
    InvalidSpritePalette(usize),
    #[error("Sprite {0} has a delta that does not fit it")]
    InvalidSpriteDelta(usize),
}

/// Read a style in either format, telling them apart by the version number
/// they start with.
pub fn parse_style(mut reader: impl Read) -> Result<Style, StyleError> {
    let mut version = [0; 4];
    reader.read_exact(&mut version)?;
    // The parsers read the version themselves, so put it back.
    let whole = version.as_slice().chain(reader);
    match u32::from_le_bytes(version) {
        G24_VERSION => G24Parser::from_reader(whole).parse_style(),
        GRY_VERSION => GryParser::from_reader(whole).parse_style(),
        version => Err(StyleError::UnknownVersion(version)),
    }
}

/// The size of the side, lid and aux tile sections, which are padded together
/// to four-tile pages.
pub(crate) fn tile_bytes(sizes: [u32; 3]) -> Result<u64, StyleError> {
    let sizes = sizes.map(u64::from);
    if sizes.iter().any(|size| size % TILE_SIZE != 0) {
        return Err(StyleError::InvalidTileSizes);
    }
    let tiles = sizes.iter().sum::<u64>();
    let padded = tiles.next_multiple_of(4 * TILE_SIZE);
    if padded != tiles {
        info!("adjusting aux-block by {}", padded - tiles);
    }
    Ok(padded)
}

/// Where a sprite's pixels are and which clut colours them.
pub(crate) struct SpritePlace {
    pub page: u16,
    pub x_offset: u8,
    pub y_offset: u8,
    pub clut: u16,
}

/// Read sprite records of `N` bytes and their deltas. The formats differ only
/// in the bytes after the first six, which `place` reads.
pub(crate) fn read_sprite_info<const N: usize>(
    reader: &mut impl Read,
    size: u32,
    place: impl Fn(&[u8; N]) -> SpritePlace,
) -> Result<Vec<SpriteInfo>, StyleError> {
    let mut section = reader.by_ref().take(u64::from(size));
    let mut sprites = Vec::new();

    while section.limit() != 0 {
        let mut record = [0; N];
        section.read_exact(&mut record)?;
        let [width, height, delta_count, compression] = [0, 1, 2, 3].map(|offset| record[offset]);
        let size = u16::from_le_bytes([record[4], record[5]]);

        if compression != 0 {
            warn!("Compression flag active in sprite!");
        }
        if u16::from(width) * u16::from(height) != size {
            return Err(StyleError::InvalidSpriteSize {
                width,
                height,
                size,
            });
        }
        if delta_count > 32 {
            return Err(StyleError::InvalidDeltaCount(delta_count));
        }

        let mut deltas = Vec::with_capacity(usize::from(delta_count));
        for _ in 0..delta_count {
            let mut delta = [0; 6];
            section.read_exact(&mut delta)?;
            deltas.push(DeltaInfo {
                size: u16::from_le_bytes([delta[0], delta[1]]),
                offset: u32::from_le_bytes([delta[2], delta[3], delta[4], delta[5]]),
            });
        }

        let SpritePlace {
            page,
            x_offset,
            y_offset,
            clut,
        } = place(&record);
        sprites.push(SpriteInfo {
            width,
            height,
            size,
            clut,
            x_offset,
            y_offset,
            page,
            deltas,
        });
    }

    Ok(sprites)
}

pub(crate) fn read_object_info(
    reader: &mut impl Read,
    size: u32,
) -> Result<Vec<ObjectInfo>, StyleError> {
    let bytes = read_section(reader, u64::from(size))?;
    let (records, rest) = bytes.as_chunks();
    if !rest.is_empty() {
        return Err(StyleError::InvalidObjectInfoSize(size));
    }
    Ok(records.iter().map(ObjectInfo::new).collect())
}

/// Read the car records. `remaps` gives a car's remaps from its position in
/// the section and its GRY remaps.
pub(crate) fn read_car_info(
    reader: &mut impl Read,
    size: u32,
    remaps: impl Fn(usize, &[u8; REMAPS_PER_CAR as usize]) -> [u16; REMAPS_PER_CAR as usize],
) -> Result<Vec<CarInfo>, StyleError> {
    let mut section = reader.by_ref().take(u64::from(size));
    let mut cars = Vec::new();

    while section.limit() != 0 {
        let mut record = [0; CAR_INFO_SIZE];
        section.read_exact(&mut record)?;
        let i16_at = |offset: usize| i16::from_le_bytes([record[offset], record[offset + 1]]);
        let u16_at = |offset: usize| i16_at(offset).cast_unsigned();
        let i32_at =
            |offset: usize| i32::from_le_bytes([0, 1, 2, 3].map(|byte| record[offset + byte]));
        let fixed_at = |offset: usize| f64::from(i32_at(offset)) / 65536.0;
        let door_count = i16_at(172);
        // OpenGTA warns and ignores the doors, which leaves it reading
        // the rest of the section from the wrong place.
        if !(0..=MAX_DOORS).contains(&door_count) {
            warn!("num-doors: {door_count} > 2 ???");
            return Err(StyleError::InvalidDoorCount(door_count));
        }
        let mut doors = Vec::with_capacity(door_count as usize);
        for _ in 0..door_count {
            let mut door = [0; DOOR_INFO_SIZE];
            section.read_exact(&mut door)?;
            doors.push(DoorInfo {
                y: i16::from_le_bytes([door[0], door[1]]),
                x: i16::from_le_bytes([door[2], door[3]]),
                object: i16::from_le_bytes([door[4], door[5]]),
                delta: i16::from_le_bytes([door[6], door[7]]),
            });
        }
        debug!(
            "car of size {} is read ({door_count} doors)",
            CAR_INFO_SIZE + doors.len() * DOOR_INFO_SIZE
        );

        let gry_remaps = array::from_fn(|remap| record[GRY_REMAPS_OFFSET + remap]);
        cars.push(CarInfo {
            width: i16_at(0),
            height: i16_at(2),
            depth: i16_at(4),
            sprite_number: u16_at(6),
            weight: i16_at(8),
            max_speed: i16_at(10),
            min_speed: i16_at(12),
            acceleration: i16_at(14),
            braking: i16_at(16),
            grip: i16_at(18),
            handling: i16_at(20),
            hls_remaps: array::from_fn(|remap| {
                let offset = HLS_REMAPS_OFFSET + 6 * remap;
                HlsRemap {
                    hue: i16_at(offset),
                    lightness: i16_at(offset + 2),
                    saturation: i16_at(offset + 4),
                }
            }),
            vehicle_type: record[106],
            model: record[107],
            turning: record[108],
            damageable: record[109],
            value: [110, 112, 114, 116].map(u16_at),
            center_x: record[118].cast_signed(),
            center_y: record[119].cast_signed(),
            moment: i32_at(120).cast_unsigned(),
            physics: CarPhysics {
                mass: fixed_at(124),
                thrust: fixed_at(128),
                tyre_adhesion_x: fixed_at(132),
                tyre_adhesion_y: fixed_at(136),
                hand_brake_friction: fixed_at(140),
                foot_brake_friction: fixed_at(144),
                front_brake_bias: fixed_at(148),
                back_end_slide: fixed_at(158),
                hand_brake_slide: fixed_at(162),
            },
            turn_ratio: i16_at(152),
            drive_wheel_offset: i16_at(154),
            steering_wheel_offset: i16_at(156),
            convertible: record[166],
            engine: record[167],
            radio: record[168],
            horn: record[169],
            sound_function: record[170],
            fast_change: record[171],
            remaps: remaps(cars.len(), &gry_remaps),
            gry_remaps,
            doors,
        });
    }

    Ok(cars)
}

pub(crate) fn read_sprite_numbers(reader: &mut impl Read) -> io::Result<SpriteNumbers> {
    let mut counts = [0; SPRITE_TYPE_COUNT];
    for count in &mut counts {
        let mut bytes = [0; 2];
        reader.read_exact(&mut bytes)?;
        *count = u16::from_le_bytes(bytes);
    }
    Ok(SpriteNumbers(counts))
}

pub(crate) fn read_section(reader: &mut impl Read, size: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut section = reader.by_ref().take(size);
    section.read_to_end(&mut bytes)?;
    if section.limit() != 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite_numbers(counts: &[(SpriteType, u16)]) -> SpriteNumbers {
        let mut numbers = [0; SPRITE_TYPE_COUNT];
        for &(sprite_type, count) in counts {
            numbers[sprite_type as usize] = count;
        }
        SpriteNumbers(numbers)
    }

    #[test]
    fn reindex_adds_the_counts_of_earlier_categories() {
        let numbers = sprite_numbers(&[
            (SpriteType::Arrow, 1),
            (SpriteType::Car, 10),
            (SpriteType::Object, 100),
            (SpriteType::Ped, 1000),
            (SpriteType::Tank, 10000),
        ]);
        assert_eq!(numbers.reindex(0, SpriteType::Arrow), 0);
        assert_eq!(numbers.reindex(3, SpriteType::Car), 4);
        assert_eq!(numbers.reindex(0, SpriteType::Ped), 111);
        // Later and empty categories do not count.
        assert_eq!(numbers.reindex(2, SpriteType::Tank), 1113);
    }

    #[test]
    fn reindex_wraps_like_opengta() {
        let numbers = sprite_numbers(&[(SpriteType::Arrow, u16::MAX), (SpriteType::Digits, 2)]);
        assert_eq!(numbers.reindex(1, SpriteType::Boat), 2);
    }

    #[test]
    fn count_by_type_reads_the_category() {
        let numbers = sprite_numbers(&[(SpriteType::Ped, 1), (SpriteType::Ferry, 2)]);
        assert_eq!(numbers.count_by_type(SpriteType::Ped), 1);
        assert_eq!(numbers.count_by_type(SpriteType::Ferry), 2);
        assert_eq!(numbers.count_by_type(SpriteType::Speedo), 0);
    }

    // Made-up values whose bytes all differ, so that mixed-up fields or bytes
    // fail the tests.
    const CAR_WIDTH: i16 = 0x0102;
    const CAR_HEIGHT: i16 = 0x0304;
    const CAR_DEPTH: i16 = 0x0506;
    const CAR_SPRITE_NUMBER: u16 = 0x0708;

    /// Encodes a car record with only the fields the parser reads; doors are
    /// given as `(x, y)`.
    fn car_record(model: u8, vehicle_type: u8, doors: &[(i16, i16)]) -> Vec<u8> {
        let mut record = vec![0; CAR_INFO_SIZE];
        record[0..2].copy_from_slice(&CAR_WIDTH.to_le_bytes());
        record[2..4].copy_from_slice(&CAR_HEIGHT.to_le_bytes());
        record[4..6].copy_from_slice(&CAR_DEPTH.to_le_bytes());
        record[6..8].copy_from_slice(&CAR_SPRITE_NUMBER.to_le_bytes());
        record[106] = vehicle_type;
        record[107] = model;
        record[172..174].copy_from_slice(&(doors.len() as i16).to_le_bytes());
        for &(x, y) in doors {
            // Doors store y before x.
            for value in [y, x, 0, 0] {
                record.extend_from_slice(&value.to_le_bytes());
            }
        }
        record
    }

    fn read_car_info(section: &[u8]) -> Result<Vec<CarInfo>, StyleError> {
        super::read_car_info(&mut &section[..], section.len() as u32, |car, _| {
            [car as u16; REMAPS_PER_CAR as usize]
        })
    }

    #[test]
    fn car_info_reads_every_record() {
        let mut section = car_record(1, 2, &[]);
        section.extend(car_record(3, 4, &[(5, -6), (-7, 8)]));
        let cars = read_car_info(&section).unwrap();

        assert_eq!(cars.len(), 2);
        let car = &cars[0];
        assert_eq!((car.model, car.vehicle_type), (1, 2));
        assert!(car.doors.is_empty());
        assert_eq!(car.remaps, [0; 12]);
        let car = &cars[1];
        assert_eq!(
            (car.width, car.height, car.depth),
            (CAR_WIDTH, CAR_HEIGHT, CAR_DEPTH)
        );
        assert_eq!(car.sprite_number, CAR_SPRITE_NUMBER);
        assert_eq!(car.remaps, [1; 12]);
        assert_eq!((car.model, car.vehicle_type), (3, 4));
        let doors: Vec<_> = car.doors.iter().map(|door| (door.x, door.y)).collect();
        assert_eq!(doors, [(5, -6), (-7, 8)]);
    }

    #[test]
    fn car_info_rejects_more_than_two_doors() {
        let section = car_record(1, 2, &[(0, 0); 3]);
        assert!(matches!(
            read_car_info(&section),
            Err(StyleError::InvalidDoorCount(3))
        ));
    }

    #[test]
    fn car_info_rejects_a_negative_door_count() {
        let mut section = car_record(1, 2, &[]);
        section[172..174].copy_from_slice(&(-1i16).to_le_bytes());
        assert!(matches!(
            read_car_info(&section),
            Err(StyleError::InvalidDoorCount(-1))
        ));
    }

    #[test]
    fn car_info_rejects_a_truncated_record() {
        let section = car_record(1, 2, &[(3, 4)]);
        // The section ends in the middle of the door.
        let result = read_car_info(&section[..section.len() - 2]);
        assert!(matches!(
            result,
            Err(StyleError::Io(error)) if error.kind() == io::ErrorKind::UnexpectedEof
        ));
    }

    /// A sprite info record with `deltas` given as `(size, offset)`.
    fn sprite_record(width: u8, height: u8, size: u16, deltas: &[(u16, u32)]) -> Vec<u8> {
        let mut record = vec![width, height, deltas.len() as u8, 0];
        record.extend_from_slice(&size.to_le_bytes());
        record.extend_from_slice(&[1, 2, 3, 4]); // place
        for &(size, offset) in deltas {
            record.extend_from_slice(&size.to_le_bytes());
            record.extend_from_slice(&offset.to_le_bytes());
        }
        record
    }

    fn read_sprite_info(section: &[u8]) -> Result<Vec<SpriteInfo>, StyleError> {
        super::read_sprite_info(
            &mut &section[..],
            section.len() as u32,
            |record: &[u8; 10]| SpritePlace {
                page: record[6].into(),
                x_offset: record[7],
                y_offset: record[8],
                clut: record[9].into(),
            },
        )
    }

    #[test]
    fn sprite_info_reads_records_and_deltas() {
        let mut section = sprite_record(2, 3, 6, &[(10, 100), (20, 200)]);
        section.extend(sprite_record(4, 1, 4, &[]));
        let sprites = read_sprite_info(&section).unwrap();

        assert_eq!(sprites.len(), 2);
        let sprite = &sprites[0];
        assert_eq!((sprite.width, sprite.height, sprite.size), (2, 3, 6));
        assert_eq!((sprite.clut, sprite.page), (4, 1));
        assert_eq!((sprite.x_offset, sprite.y_offset), (2, 3));
        let deltas: Vec<_> = sprite
            .deltas
            .iter()
            .map(|delta| (delta.size, delta.offset))
            .collect();
        assert_eq!(deltas, [(10, 100), (20, 200)]);
        assert!(sprites[1].deltas.is_empty());
    }

    #[test]
    fn sprite_info_rejects_a_size_that_does_not_match() {
        let section = sprite_record(2, 3, 7, &[]);
        assert!(matches!(
            read_sprite_info(&section),
            Err(StyleError::InvalidSpriteSize {
                width: 2,
                height: 3,
                size: 7
            })
        ));
    }

    #[test]
    fn sprite_info_rejects_more_than_32_deltas() {
        let section = sprite_record(1, 1, 1, &[(0, 0); 33]);
        assert!(matches!(
            read_sprite_info(&section),
            Err(StyleError::InvalidDeltaCount(33))
        ));
    }

    /// Turns colour index `n` into `[n, n + 1, n + 2]`, adding `remap` to all
    /// of them, and knows only clut 0 and remaps up to 100.
    struct TestColors;

    impl StyleColors for TestColors {
        fn sprite_colors(&self, clut: u16, remap: Option<u16>) -> Option<[[u8; 3]; 256]> {
            let remap = u8::try_from(remap.unwrap_or(0)).ok()?;
            (clut == 0 && remap <= 100).then(|| {
                std::array::from_fn(|index| {
                    [0, 1, 2].map(|channel| (index as u8).wrapping_add(channel + remap))
                })
            })
        }

        fn tile_colors(&self, _tile: Tile, _position: usize, _remap: u8) -> Option<[[u8; 3]; 256]> {
            None
        }
    }

    /// A style whose only sprite is two pixels wide at (1, 2) on page 1, with
    /// colour indices 0 and 5.
    fn style_with_sprite() -> Style {
        let mut sprite_graphics = vec![0; 2 * SPRITE_PAGE_SIDE * SPRITE_PAGE_SIDE];
        sprite_graphics[(SPRITE_PAGE_SIDE + 2) * SPRITE_PAGE_SIDE + 1..][..2]
            .copy_from_slice(&[0, 5]);
        Style {
            sprite_numbers: SpriteNumbers([0; SPRITE_TYPE_COUNT]),
            cars: Vec::new(),
            objects: Vec::new(),
            clothes: Vec::new(),
            animations: Vec::new(),
            tiles: Tiles::new([0; 3], Vec::new()),
            sprite_info: vec![SpriteInfo {
                width: 2,
                height: 1,
                size: 2,
                clut: 0,
                x_offset: 1,
                y_offset: 2,
                page: 1,
                deltas: Vec::new(),
            }],
            sprite_graphics,
            colors: Box::new(TestColors),
        }
    }

    #[test]
    fn sprite_bitmap_looks_up_colours_and_makes_index_zero_transparent() {
        let bitmap = style_with_sprite()
            .sprite_bitmap(0, None, DeltaSet::default())
            .unwrap();
        assert_eq!((bitmap.width, bitmap.height), (2, 1));
        assert_eq!(bitmap.pixels, [0, 1, 2, 0, 5, 6, 7, 255]);
    }

    #[test]
    fn sprite_bitmap_rejects_a_missing_sprite() {
        assert!(matches!(
            style_with_sprite().sprite_bitmap(1, None, DeltaSet::default()),
            Err(StyleError::InvalidSpriteIndex(1))
        ));
    }

    #[test]
    fn sprite_bitmap_rejects_a_sprite_outside_its_page() {
        let mut style = style_with_sprite();
        style.sprite_info[0].x_offset = 255;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(StyleError::InvalidSpritePage(0))
        ));

        let mut style = style_with_sprite();
        style.sprite_info[0].page = 2;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(StyleError::InvalidSpritePage(0))
        ));
    }

    #[test]
    fn sprite_bitmap_rejects_a_missing_palette() {
        let mut style = style_with_sprite();
        style.sprite_info[0].clut = 1;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(StyleError::InvalidSpritePalette(0))
        ));
    }

    fn delta_set(deltas: &[u8]) -> DeltaSet {
        let mut set = DeltaSet::default();
        for &delta in deltas {
            set.insert(delta);
        }
        set
    }

    /// A style whose only sprite is 3x2 pixels of colour index 1, with the
    /// given delta data stored right after its page.
    fn style_with_delta(position: usize, data: &[u8]) -> Style {
        let mut style = style_with_sprite();
        style.sprite_graphics = vec![1; SPRITE_PAGE_SIDE * SPRITE_PAGE_SIDE];
        let delta = DeltaInfo {
            size: data.len() as u16,
            offset: style.sprite_graphics.len() as u32,
        };
        style.sprite_graphics.extend_from_slice(data);
        let info = &mut style.sprite_info[0];
        (info.width, info.height, info.size, info.page) = (3, 2, 6, 0);
        info.deltas = (0..position)
            .map(|_| DeltaInfo { size: 0, offset: 0 })
            .chain([delta])
            .collect();
        style
    }

    /// The red values, which `TestColors` makes equal to the colour indices.
    fn red(bitmap: &SpriteBitmap) -> Vec<u8> {
        bitmap.pixels.iter().copied().step_by(4).collect()
    }

    // Skip one pixel and set two, then set the first pixel of the next row.
    const DELTA: &[u8] = &[1, 0, 2, 7, 8, 253, 0, 1, 9];

    #[test]
    fn sprite_bitmap_draws_deltas() {
        let style = style_with_delta(0, DELTA);
        let base = style.sprite_bitmap(0, None, delta_set(&[])).unwrap();
        assert_eq!(red(&base), [1, 1, 1, 1, 1, 1]);
        let changed = style.sprite_bitmap(0, None, delta_set(&[0])).unwrap();
        assert_eq!(red(&changed), [1, 7, 8, 9, 1, 1]);
    }

    #[test]
    fn sprite_bitmap_mirrors_door_deltas() {
        for (own, mirrored) in [(6, 20), (9, 23), (11, 24), (14, 27)] {
            let style = style_with_delta(own, DELTA);
            let set = delta_set(&[mirrored]);
            let bitmap = style.sprite_bitmap(0, None, set).unwrap();
            assert_eq!(red(&bitmap), [8, 7, 1, 1, 1, 9]);
        }
    }

    #[test]
    fn sprite_bitmap_skips_missing_deltas() {
        let style = style_with_delta(0, DELTA);
        let bitmap = style.sprite_bitmap(0, None, delta_set(&[1, 20])).unwrap();
        assert_eq!(red(&bitmap), [1, 1, 1, 1, 1, 1]);
    }

    #[test]
    fn sprite_bitmap_rejects_deltas_that_do_not_fit() {
        // Past the right edge, past the bottom, and a run cut short.
        for data in [&[2, 0, 2, 7, 8][..], &[0, 2, 1, 7], &[0, 0, 2, 7]] {
            let style = style_with_delta(0, data);
            assert!(matches!(
                style.sprite_bitmap(0, None, delta_set(&[0])),
                Err(StyleError::InvalidSpriteDelta(0))
            ));
        }
    }

    #[test]
    fn sprite_bitmap_uses_the_remap() {
        let style = style_with_delta(0, DELTA);
        let bitmap = style.sprite_bitmap(0, Some(100), delta_set(&[])).unwrap();
        assert_eq!(red(&bitmap), [101; 6]);
        assert!(matches!(
            style.sprite_bitmap(0, Some(101), delta_set(&[])),
            Err(StyleError::InvalidSpritePalette(0))
        ));
    }
}
