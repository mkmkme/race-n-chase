use std::{
    fmt,
    fs::File,
    io::{self, BufReader, Read},
};
use thiserror::Error;

use log::{debug, info, warn};

const HEADER_GRAPHICS_VERSION: u32 = 336;
const TILE_SIZE: u64 = 4096;
const CLUT_PAGE_SIZE: usize = 65536;
const CLUTS_PER_PAGE: usize = 64;
const SPRITE_PAGE_SIDE: usize = 256;
const SPRITE_TYPE_COUNT: usize = 21;
const EXPECTED_SPRITE_NUMBER: u32 = (SPRITE_TYPE_COUNT * size_of::<u16>()) as u32;
const CAR_INFO_SIZE: usize = 174;
const DOOR_INFO_SIZE: usize = 8;
const MAX_DOORS: i16 = 2;
/// How many alternative palettes a style stores for each car.
pub const REMAPS_PER_CAR: u8 = 12;

pub struct G24Parser<R = File>(BufReader<R>);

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
}

/// A vehicle model's record from the car info section.
#[derive(Debug)]
pub struct CarInfo {
    pub width: i16,
    pub height: i16,
    pub depth: i16,
    /// Offset of the car's sprite within its vehicle type's category.
    pub sprite_number: u16,
    pub vehicle_type: u8,
    pub model: u8,
    /// Index of the first of the car's `REMAPS_PER_CAR` remaps.
    pub first_remap: u16,
    pub doors: Vec<DoorInfo>,
}

pub struct SpriteBitmap {
    pub width: u8,
    pub height: u8,
    /// RGBA pixels in top-to-bottom row order.
    pub pixels: Vec<u8>,
}

pub struct G24Style {
    pub sprite_numbers: SpriteNumbers,
    pub cars: Vec<CarInfo>,
    sprite_info: Vec<SpriteInfo>,
    sprite_graphics: Vec<u8>,
    clut: Vec<u8>,
    palette_indices: Vec<u16>,
    tile_clut_count: usize,
    sprite_clut_count: usize,
}

impl G24Style {
    pub fn find_car_by_model(&self, model: u8) -> Option<&CarInfo> {
        self.cars.iter().find(|car| car.model == model)
    }

    /// How many deltas a sprite has; none if there is no such sprite.
    pub fn delta_count(&self, id: usize) -> usize {
        self.sprite_info.get(id).map_or(0, |info| info.deltas.len())
    }

    /// Decode a sprite with `deltas` drawn over it, skipping those it lacks.
    /// `remap` replaces its palette with one from the car remap table.
    pub fn sprite_bitmap(
        &self,
        id: usize,
        remap: Option<u16>,
        deltas: DeltaSet,
    ) -> Result<SpriteBitmap, G24ParserError> {
        let info = self
            .sprite_info
            .get(id)
            .ok_or(G24ParserError::InvalidSpriteIndex(id))?;
        let x = usize::from(info.x_offset);
        let y = usize::from(info.y_offset);
        let width = usize::from(info.width);
        let height = usize::from(info.height);
        if x + width > SPRITE_PAGE_SIDE || y + height > SPRITE_PAGE_SIDE {
            return Err(G24ParserError::InvalidSpritePage(id));
        }
        let page = self
            .sprite_graphics
            .as_chunks::<{ SPRITE_PAGE_SIDE * SPRITE_PAGE_SIDE }>()
            .0
            .get(usize::from(info.page))
            .ok_or(G24ParserError::InvalidSpritePage(id))?;

        let mut indices = Vec::with_capacity(width * height);
        for row in &page.as_chunks::<SPRITE_PAGE_SIDE>().0[y..y + height] {
            indices.extend_from_slice(&row[x..x + width]);
        }
        for delta in deltas.iter() {
            let (delta, mirror) = DeltaSet::source(delta);
            if let Some(delta) = info.deltas.get(usize::from(delta)) {
                self.apply_delta(delta, &mut indices, width, mirror)
                    .ok_or(G24ParserError::InvalidSpriteDelta(id))?;
            }
        }

        // The car remaps follow the sprites' own palettes.
        let palette_index = self.tile_clut_count
            + remap.map_or(usize::from(info.clut), |remap| {
                self.sprite_clut_count + usize::from(remap)
            });
        let palette = usize::from(
            *self
                .palette_indices
                .get(palette_index)
                .ok_or(G24ParserError::InvalidSpritePalette(id))?,
        );
        let colors = self
            .clut
            .as_chunks::<CLUT_PAGE_SIZE>()
            .0
            .get(palette / CLUTS_PER_PAGE)
            .ok_or(G24ParserError::InvalidSpritePalette(id))?;
        let palette_offset = (palette % CLUTS_PER_PAGE) * 4;

        let mut pixels = Vec::with_capacity(width * height * 4);
        for index in indices {
            let color = usize::from(index) * CLUTS_PER_PAGE * 4 + palette_offset;
            let alpha = if index == 0 { 0 } else { 255 };
            pixels.extend_from_slice(&[colors[color + 2], colors[color + 1], colors[color], alpha]);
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

pub struct G24Header {
    side_size: u32,
    lid_size: u32,
    aux_size: u32,
    animation_size: u32,
    clut_size: u32,
    tile_clut_size: u32,
    sprite_clut_size: u32,
    new_car_clut_size: u32,
    font_clut_size: u32,
    palette_index_size: u32,
    object_info_size: u32,
    car_info_size: u32,
    sprite_info_size: u32,
    sprite_graphics_size: u32,
    sprite_numbers_size: u32,
}

impl G24Header {
    fn bytes_before_clut(&self) -> Result<u64, G24ParserError> {
        let tile_sizes = [self.side_size, self.lid_size, self.aux_size].map(u64::from);
        if tile_sizes.iter().any(|size| size % TILE_SIZE != 0) {
            return Err(G24ParserError::InvalidTileSizes);
        }

        // The three tile sections are padded together to four-tile pages.
        let tiles = tile_sizes
            .into_iter()
            .sum::<u64>()
            .next_multiple_of(4 * TILE_SIZE);
        Ok(tiles + u64::from(self.animation_size))
    }
}

impl fmt::Display for G24Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "G24Header {{ ")?;
        writeln!(f, "  side_size:            {}, ", self.side_size)?;
        writeln!(f, "  lid_size:             {}, ", self.lid_size)?;
        writeln!(f, "  aux_size:             {}, ", self.aux_size)?;
        writeln!(f, "  animation_size:       {}, ", self.animation_size)?;
        writeln!(f, "  clut_size:            {}, ", self.clut_size)?;
        writeln!(f, "  tile_clut_size:       {}, ", self.tile_clut_size)?;
        writeln!(f, "  sprite_clut_size:     {}, ", self.sprite_clut_size)?;
        writeln!(f, "  new_car_clut_size:    {}, ", self.new_car_clut_size)?;
        writeln!(f, "  font_clut_size:       {}, ", self.font_clut_size)?;
        writeln!(f, "  palette_index_size:   {}, ", self.palette_index_size)?;
        writeln!(f, "  object_info_size:     {}, ", self.object_info_size)?;
        writeln!(f, "  car_info_size:        {}, ", self.car_info_size)?;
        writeln!(f, "  sprite_info_size:     {}, ", self.sprite_info_size)?;
        writeln!(f, "  sprite_graphics_size: {}, ", self.sprite_graphics_size)?;
        writeln!(f, "  sprite_numbers_size:  {} ", self.sprite_numbers_size)?;
        write!(f, "}}")
    }
}

#[derive(Debug, Error)]
pub enum G24ParserError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Invalid header magic version, expected 336, got {0}")]
    InvalidHeaderMagicVersion(u32),
    #[error("Invalid sprite number, expected 42, got {0}")]
    InvalidSpriteNumber(u32),
    #[error("Tile texture section sizes must be multiples of 4096")]
    InvalidTileSizes,
    #[error("Sprite info size mismatch: {width}x{height} != {size}")]
    InvalidSpriteSize { width: u8, height: u8, size: u16 },
    #[error("Invalid sprite delta count {0}, expected at most 32")]
    InvalidDeltaCount(u8),
    #[error("Car info has {0} doors (at most 2 expected)")]
    InvalidDoorCount(i16),
    #[error("Palette index section size must be a multiple of 2")]
    InvalidPaletteIndexSize,
    #[error("Sprite index {0} is out of range")]
    InvalidSpriteIndex(usize),
    #[error("Sprite {0} has an invalid graphics page or rectangle")]
    InvalidSpritePage(usize),
    #[error("Sprite {0} has an invalid palette")]
    InvalidSpritePalette(usize),
    #[error("Sprite {0} has a delta that does not fit it")]
    InvalidSpriteDelta(usize),
}

impl G24Parser<File> {
    pub fn new(filename: &str) -> Result<Self, std::io::Error> {
        File::open(filename).map(Self::from_reader)
    }
}

impl<R: Read> G24Parser<R> {
    pub fn from_reader(reader: R) -> Self {
        Self(BufReader::new(reader))
    }

    pub fn parse_header(&mut self) -> Result<G24Header, G24ParserError> {
        let mut buf_u32 = [0u8; 4];
        let mut read_u32 = || -> io::Result<u32> {
            self.0.read_exact(&mut buf_u32)?;
            Ok(u32::from_le_bytes(buf_u32))
        };

        let version = read_u32()?;
        if version != HEADER_GRAPHICS_VERSION {
            return Err(G24ParserError::InvalidHeaderMagicVersion(version));
        }

        let side_size = read_u32()?;
        let lid_size = read_u32()?;
        let aux_size = read_u32()?;
        let animation_size = read_u32()?;
        let clut_size = read_u32()?;
        let tile_clut_size = read_u32()?;
        let sprite_clut_size = read_u32()?;
        let new_car_clut_size = read_u32()?;
        let font_clut_size = read_u32()?;
        let palette_index_size = read_u32()?;
        let object_info_size = read_u32()?;
        let car_info_size = read_u32()?;
        let sprite_info_size = read_u32()?;
        let sprite_graphics_size = read_u32()?;
        let sprite_numbers_size = read_u32()?;

        if side_size % 4096 != 0 {
            warn!("Side-Block texture size is not a multiple of 4096 ({side_size}), this might be a bug");
        }

        if lid_size % 4096 != 0 {
            warn!("Lid-Block texture size is not a multiple of 4096 ({lid_size}), this might be a bug");
        }

        if aux_size % 4096 != 0 {
            warn!("Aux-Block texture size is not a multiple of 4096 ({aux_size}), this might be a bug");
        }

        if sprite_numbers_size != EXPECTED_SPRITE_NUMBER {
            return Err(G24ParserError::InvalidSpriteNumber(sprite_numbers_size));
        }

        Ok(G24Header {
            side_size,
            lid_size,
            aux_size,
            animation_size,
            clut_size,
            tile_clut_size,
            sprite_clut_size,
            new_car_clut_size,
            font_clut_size,
            palette_index_size,
            object_info_size,
            car_info_size,
            sprite_info_size,
            sprite_graphics_size,
            sprite_numbers_size,
        })
    }

    /// Read the sprite and car sections from a stream positioned at the G24
    /// header.
    pub fn parse_style(&mut self) -> Result<G24Style, G24ParserError> {
        let header = self.parse_header()?;
        let bytes_before_clut = header.bytes_before_clut()?;
        info!("Anim size: {}", header.animation_size);
        info!(
            "Obj-info size: {} car-size: {} sprite-info size: {} graphic size: {} numbers s: {}",
            header.object_info_size,
            header.car_info_size,
            header.sprite_info_size,
            header.sprite_graphics_size,
            header.sprite_numbers_size,
        );
        info!(
            "clut: {} tileclut: {} spriteclut: {} newcar: {} fontclut: {}",
            header.clut_size,
            header.tile_clut_size,
            header.sprite_clut_size,
            header.new_car_clut_size,
            header.font_clut_size,
        );
        info!("pal-index size: {}", header.palette_index_size);

        self.skip(bytes_before_clut)?;
        let clut =
            self.read_section(u64::from(header.clut_size).next_multiple_of(CLUT_PAGE_SIZE as u64))?;
        if header.palette_index_size % 2 != 0 {
            return Err(G24ParserError::InvalidPaletteIndexSize);
        }
        let palette_indices = self
            .read_section(u64::from(header.palette_index_size))?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        self.skip(u64::from(header.object_info_size))?;
        let cars = self.read_car_info(header.car_info_size)?;
        let sprite_info = self.read_sprite_info(header.sprite_info_size)?;
        let sprite_graphics = self.read_section(u64::from(header.sprite_graphics_size))?;
        let sprite_numbers = self.read_sprite_numbers()?;

        Ok(G24Style {
            sprite_numbers,
            cars,
            sprite_info,
            sprite_graphics,
            clut,
            palette_indices,
            tile_clut_count: (header.tile_clut_size / 1024) as usize,
            sprite_clut_count: (header.sprite_clut_size / 1024) as usize,
        })
    }

    fn read_sprite_info(&mut self, size: u32) -> Result<Vec<SpriteInfo>, G24ParserError> {
        let mut section = self.0.by_ref().take(u64::from(size));
        let mut sprites = Vec::new();

        while section.limit() != 0 {
            let mut record = [0; 12];
            section.read_exact(&mut record)?;
            let [width, height, delta_count, compression, ..] = record;
            let size = u16::from_le_bytes([record[4], record[5]]);

            if compression != 0 {
                warn!("Compression flag active in sprite!");
            }
            if u16::from(width) * u16::from(height) != size {
                return Err(G24ParserError::InvalidSpriteSize {
                    width,
                    height,
                    size,
                });
            }
            if delta_count > 32 {
                return Err(G24ParserError::InvalidDeltaCount(delta_count));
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

            sprites.push(SpriteInfo {
                width,
                height,
                size,
                clut: u16::from_le_bytes([record[6], record[7]]),
                x_offset: record[8],
                y_offset: record[9],
                page: u16::from_le_bytes([record[10], record[11]]),
                deltas,
            });
        }

        Ok(sprites)
    }

    fn read_car_info(&mut self, size: u32) -> Result<Vec<CarInfo>, G24ParserError> {
        let mut section = self.0.by_ref().take(u64::from(size));
        let mut cars = Vec::new();

        while section.limit() != 0 {
            let mut record = [0; CAR_INFO_SIZE];
            section.read_exact(&mut record)?;
            let i16_at = |offset: usize| i16::from_le_bytes([record[offset], record[offset + 1]]);
            let door_count = i16_at(172);
            // OpenGTA warns and ignores the doors, which leaves it reading
            // the rest of the section from the wrong place.
            if !(0..=MAX_DOORS).contains(&door_count) {
                warn!("num-doors: {door_count} > 2 ???");
                return Err(G24ParserError::InvalidDoorCount(door_count));
            }
            let mut doors = Vec::with_capacity(door_count as usize);
            for _ in 0..door_count {
                let mut door = [0; DOOR_INFO_SIZE];
                section.read_exact(&mut door)?;
                doors.push(DoorInfo {
                    y: i16::from_le_bytes([door[0], door[1]]),
                    x: i16::from_le_bytes([door[2], door[3]]),
                });
            }
            debug!(
                "car of size {} is read ({door_count} doors)",
                CAR_INFO_SIZE + doors.len() * DOOR_INFO_SIZE
            );

            cars.push(CarInfo {
                width: i16_at(0),
                height: i16_at(2),
                depth: i16_at(4),
                sprite_number: u16::from_le_bytes([record[6], record[7]]),
                vehicle_type: record[106],
                model: record[107],
                first_remap: cars.len() as u16 * u16::from(REMAPS_PER_CAR),
                doors,
            });
        }

        Ok(cars)
    }

    fn read_sprite_numbers(&mut self) -> io::Result<SpriteNumbers> {
        let mut counts = [0; SPRITE_TYPE_COUNT];
        for count in &mut counts {
            let mut bytes = [0; 2];
            self.0.read_exact(&mut bytes)?;
            *count = u16::from_le_bytes(bytes);
        }
        Ok(SpriteNumbers(counts))
    }

    fn read_section(&mut self, size: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut section = self.0.by_ref().take(size);
        section.read_to_end(&mut bytes)?;
        if section.limit() != 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(bytes)
    }

    fn skip(&mut self, bytes: u64) -> io::Result<()> {
        let skipped = io::copy(&mut self.0.by_ref().take(bytes), &mut io::sink())?;
        if skipped != bytes {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    }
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

    fn read_car_info(section: &[u8]) -> Result<Vec<CarInfo>, G24ParserError> {
        G24Parser::from_reader(section).read_car_info(section.len() as u32)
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
        assert_eq!(car.first_remap, 0);
        let car = &cars[1];
        assert_eq!(
            (car.width, car.height, car.depth),
            (CAR_WIDTH, CAR_HEIGHT, CAR_DEPTH)
        );
        assert_eq!(car.sprite_number, CAR_SPRITE_NUMBER);
        assert_eq!(car.first_remap, 12);
        assert_eq!((car.model, car.vehicle_type), (3, 4));
        let doors: Vec<_> = car.doors.iter().map(|door| (door.x, door.y)).collect();
        assert_eq!(doors, [(5, -6), (-7, 8)]);
    }

    #[test]
    fn car_info_rejects_more_than_two_doors() {
        let section = car_record(1, 2, &[(0, 0); 3]);
        assert!(matches!(
            read_car_info(&section),
            Err(G24ParserError::InvalidDoorCount(3))
        ));
    }

    #[test]
    fn car_info_rejects_a_negative_door_count() {
        let mut section = car_record(1, 2, &[]);
        section[172..174].copy_from_slice(&(-1i16).to_le_bytes());
        assert!(matches!(
            read_car_info(&section),
            Err(G24ParserError::InvalidDoorCount(-1))
        ));
    }

    #[test]
    fn car_info_rejects_a_truncated_record() {
        let section = car_record(1, 2, &[(3, 4)]);
        // The section ends in the middle of the door.
        let result = G24Parser::from_reader(&section[..]).read_car_info(section.len() as u32 - 2);
        assert!(matches!(
            result,
            Err(G24ParserError::Io(error)) if error.kind() == io::ErrorKind::UnexpectedEof
        ));
    }

    /// A sprite info record with `deltas` given as `(size, offset)`.
    fn sprite_record(width: u8, height: u8, size: u16, deltas: &[(u16, u32)]) -> Vec<u8> {
        let mut record = vec![width, height, deltas.len() as u8, 0];
        record.extend_from_slice(&size.to_le_bytes());
        record.extend_from_slice(&3u16.to_le_bytes()); // clut
        record.extend_from_slice(&[5, 6]); // x and y offsets
        record.extend_from_slice(&1u16.to_le_bytes()); // page
        for &(size, offset) in deltas {
            record.extend_from_slice(&size.to_le_bytes());
            record.extend_from_slice(&offset.to_le_bytes());
        }
        record
    }

    fn read_sprite_info(section: &[u8]) -> Result<Vec<SpriteInfo>, G24ParserError> {
        G24Parser::from_reader(section).read_sprite_info(section.len() as u32)
    }

    #[test]
    fn sprite_info_reads_records_and_deltas() {
        let mut section = sprite_record(2, 3, 6, &[(10, 100), (20, 200)]);
        section.extend(sprite_record(4, 1, 4, &[]));
        let sprites = read_sprite_info(&section).unwrap();

        assert_eq!(sprites.len(), 2);
        let sprite = &sprites[0];
        assert_eq!((sprite.width, sprite.height, sprite.size), (2, 3, 6));
        assert_eq!((sprite.clut, sprite.page), (3, 1));
        assert_eq!((sprite.x_offset, sprite.y_offset), (5, 6));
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
            Err(G24ParserError::InvalidSpriteSize {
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
            Err(G24ParserError::InvalidDeltaCount(33))
        ));
    }

    const BLUE: u8 = 10;
    const GREEN: u8 = 20;
    const RED: u8 = 30;

    /// A style whose only sprite is two pixels wide at (1, 2) on page 0,
    /// with colour indices 0 and 5. Its clut follows one tile clut, and the
    /// palette index sends it to palette 65, the second one on clut page 1.
    fn style_with_sprite() -> G24Style {
        let mut sprite_graphics = vec![0; SPRITE_PAGE_SIDE * SPRITE_PAGE_SIDE];
        sprite_graphics[2 * SPRITE_PAGE_SIDE + 1..][..2].copy_from_slice(&[0, 5]);
        let mut clut = vec![0; 2 * CLUT_PAGE_SIZE];
        // Each colour index takes one row of 64 palettes, stored as BGRA.
        let color = CLUT_PAGE_SIZE + 5 * CLUTS_PER_PAGE * 4 + 4;
        clut[color..color + 3].copy_from_slice(&[BLUE, GREEN, RED]);
        G24Style {
            sprite_numbers: SpriteNumbers([0; SPRITE_TYPE_COUNT]),
            cars: Vec::new(),
            sprite_info: vec![SpriteInfo {
                width: 2,
                height: 1,
                size: 2,
                clut: 0,
                x_offset: 1,
                y_offset: 2,
                page: 0,
                deltas: Vec::new(),
            }],
            sprite_graphics,
            clut,
            palette_indices: vec![0, 65],
            tile_clut_count: 1,
            sprite_clut_count: 1,
        }
    }

    #[test]
    fn sprite_bitmap_looks_up_colours_and_makes_index_zero_transparent() {
        let bitmap = style_with_sprite()
            .sprite_bitmap(0, None, DeltaSet::default())
            .unwrap();
        assert_eq!((bitmap.width, bitmap.height), (2, 1));
        assert_eq!(bitmap.pixels, [0, 0, 0, 0, RED, GREEN, BLUE, 255]);
    }

    #[test]
    fn sprite_bitmap_rejects_a_missing_sprite() {
        assert!(matches!(
            style_with_sprite().sprite_bitmap(1, None, DeltaSet::default()),
            Err(G24ParserError::InvalidSpriteIndex(1))
        ));
    }

    #[test]
    fn sprite_bitmap_rejects_a_sprite_outside_its_page() {
        let mut style = style_with_sprite();
        style.sprite_info[0].x_offset = 255;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(G24ParserError::InvalidSpritePage(0))
        ));

        let mut style = style_with_sprite();
        style.sprite_info[0].page = 1;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(G24ParserError::InvalidSpritePage(0))
        ));
    }

    #[test]
    fn sprite_bitmap_rejects_a_missing_palette() {
        let mut style = style_with_sprite();
        style.sprite_info[0].clut = 1;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(G24ParserError::InvalidSpritePalette(0))
        ));

        let mut style = style_with_sprite();
        style.palette_indices[1] = 128;
        assert!(matches!(
            style.sprite_bitmap(0, None, DeltaSet::default()),
            Err(G24ParserError::InvalidSpritePalette(0))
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
    /// given delta data stored right after its page. A colour index's red
    /// value is the index itself, plus 100 in the remapped palette.
    fn style_with_delta(position: usize, data: &[u8]) -> G24Style {
        let mut style = style_with_sprite();
        style.sprite_graphics = vec![1; SPRITE_PAGE_SIDE * SPRITE_PAGE_SIDE];
        let delta = DeltaInfo {
            size: data.len() as u16,
            offset: style.sprite_graphics.len() as u32,
        };
        style.sprite_graphics.extend_from_slice(data);
        for index in 0..100 {
            let color = usize::from(index) * CLUTS_PER_PAGE * 4;
            style.clut[color + 2] = index;
            style.clut[color + 4 + 2] = index + 100;
        }
        // One tile palette, one sprite palette, then the car remaps.
        style.palette_indices = vec![9, 0, 9, 1];
        let info = &mut style.sprite_info[0];
        (info.width, info.height, info.size) = (3, 2, 6);
        info.deltas = (0..position)
            .map(|_| DeltaInfo { size: 0, offset: 0 })
            .chain([delta])
            .collect();
        style
    }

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
                Err(G24ParserError::InvalidSpriteDelta(0))
            ));
        }
    }

    #[test]
    fn sprite_bitmap_uses_the_remap_palette() {
        let style = style_with_delta(0, DELTA);
        let bitmap = style.sprite_bitmap(0, Some(1), delta_set(&[])).unwrap();
        assert_eq!(red(&bitmap), [101; 6]);
        assert!(matches!(
            style.sprite_bitmap(0, Some(2), delta_set(&[])),
            Err(G24ParserError::InvalidSpritePalette(0))
        ));
    }
}
