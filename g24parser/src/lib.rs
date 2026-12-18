use std::{
    fmt,
    fs::File,
    io::{self, BufReader, Read},
};
use thiserror::Error;

#[macro_use]
extern crate log;

const HEADER_GRAPHICS_VERSION: u32 = 336;
const TILE_SIZE: u64 = 4096;
const CLUT_PAGE_SIZE: u64 = 65536;
const SPRITE_TYPE_COUNT: usize = 21;
const EXPECTED_SPRITE_NUMBER: u32 = (SPRITE_TYPE_COUNT * size_of::<u16>()) as u32;

pub struct G24Parser<R = File>(BufReader<R>);

/// Sprite categories in the order stored in a style file.
#[derive(Clone, Copy, Debug)]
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

    /// Read the sprite counts from a stream positioned at the G24 header.
    pub fn parse_sprite_numbers(&mut self) -> Result<SpriteNumbers, G24ParserError> {
        let header = self.parse_header()?;
        let tile_sizes = [header.side_size, header.lid_size, header.aux_size].map(u64::from);
        if tile_sizes.iter().any(|size| size % TILE_SIZE != 0) {
            return Err(G24ParserError::InvalidTileSizes);
        }

        // The three tile sections are padded together to four-tile pages.
        let tiles = tile_sizes
            .into_iter()
            .sum::<u64>()
            .next_multiple_of(4 * TILE_SIZE);
        let clut = u64::from(header.clut_size).next_multiple_of(CLUT_PAGE_SIZE);
        let bytes_to_skip = tiles
            + u64::from(header.animation_size)
            + clut
            + u64::from(header.palette_index_size)
            + u64::from(header.object_info_size)
            + u64::from(header.car_info_size)
            + u64::from(header.sprite_info_size)
            + u64::from(header.sprite_graphics_size);

        let skipped = io::copy(&mut self.0.by_ref().take(bytes_to_skip), &mut io::sink())?;
        if skipped != bytes_to_skip {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }

        let mut counts = [0; SPRITE_TYPE_COUNT];
        for count in &mut counts {
            let mut bytes = [0; 2];
            self.0.read_exact(&mut bytes)?;
            *count = u16::from_le_bytes(bytes);
        }
        Ok(SpriteNumbers(counts))
    }
}
