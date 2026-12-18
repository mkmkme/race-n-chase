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

#[derive(Debug)]
pub struct DeltaInfo {
    pub size: u16,
    /// Byte offset from the start of the sprite graphics section.
    pub offset: u32,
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
    fn bytes_before_sprite_info(&self) -> Result<u64, G24ParserError> {
        let tile_sizes = [self.side_size, self.lid_size, self.aux_size].map(u64::from);
        if tile_sizes.iter().any(|size| size % TILE_SIZE != 0) {
            return Err(G24ParserError::InvalidTileSizes);
        }

        // The three tile sections are padded together to four-tile pages.
        let tiles = tile_sizes
            .into_iter()
            .sum::<u64>()
            .next_multiple_of(4 * TILE_SIZE);
        let clut = u64::from(self.clut_size).next_multiple_of(CLUT_PAGE_SIZE);
        Ok(tiles
            + u64::from(self.animation_size)
            + clut
            + u64::from(self.palette_index_size)
            + u64::from(self.object_info_size)
            + u64::from(self.car_info_size))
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

    /// Read sprite records from a stream positioned at the G24 header.
    pub fn parse_sprite_info(&mut self) -> Result<Vec<SpriteInfo>, G24ParserError> {
        let header = self.parse_header()?;
        self.skip(header.bytes_before_sprite_info()?)?;
        let mut section = self.0.by_ref().take(u64::from(header.sprite_info_size));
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

    /// Read the sprite counts from a stream positioned at the G24 header.
    pub fn parse_sprite_numbers(&mut self) -> Result<SpriteNumbers, G24ParserError> {
        let header = self.parse_header()?;
        self.skip(
            header.bytes_before_sprite_info()?
                + u64::from(header.sprite_info_size)
                + u64::from(header.sprite_graphics_size),
        )?;

        let mut counts = [0; SPRITE_TYPE_COUNT];
        for count in &mut counts {
            let mut bytes = [0; 2];
            self.0.read_exact(&mut bytes)?;
            *count = u16::from_le_bytes(bytes);
        }
        Ok(SpriteNumbers(counts))
    }

    fn skip(&mut self, bytes: u64) -> io::Result<()> {
        let skipped = io::copy(&mut self.0.by_ref().take(bytes), &mut io::sink())?;
        if skipped != bytes {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    }
}
