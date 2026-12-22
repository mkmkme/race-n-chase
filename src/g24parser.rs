use std::{
    fmt,
    fs::File,
    io::{self, BufReader, Read},
};

use log::{info, warn};

use crate::style::{
    read_car_info, read_object_info, read_section, read_sprite_info, read_sprite_numbers,
    tile_bytes, SpritePlace, Style, StyleColors, StyleError, EXPECTED_SPRITE_NUMBER,
    REMAPS_PER_CAR,
};
use crate::tiles::{read_animations, Tile, Tiles, REMAPS_PER_TILE};

pub(crate) const G24_VERSION: u32 = 336;
const CLUT_PAGE_SIZE: usize = 65536;
const CLUTS_PER_PAGE: usize = 64;

/// How many remaps for pedestrians OpenGTA uses, of the 64 in the styles.
const CLOTHES_COUNT: usize = 56;

pub struct G24Parser<R = File>(BufReader<R>);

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

struct G24Colors {
    clut: Vec<u8>,
    palette_indices: Vec<u16>,
    tile_clut_count: usize,
    sprite_clut_count: usize,
}

impl G24Colors {
    fn palette(&self, palette_index: usize) -> Option<[[u8; 3]; 256]> {
        let palette = usize::from(*self.palette_indices.get(palette_index)?);
        let page = self
            .clut
            .as_chunks::<CLUT_PAGE_SIZE>()
            .0
            .get(palette / CLUTS_PER_PAGE)?;
        // Each colour index takes one row of 64 palettes, stored as BGRA.
        let (rows, _) = page.as_chunks::<{ CLUTS_PER_PAGE * 4 }>();
        let offset = (palette % CLUTS_PER_PAGE) * 4;
        Some(std::array::from_fn(|index| {
            let row = &rows[index];
            [row[offset + 2], row[offset + 1], row[offset]]
        }))
    }
}

impl StyleColors for G24Colors {
    fn sprite_colors(&self, clut: u16, remap: Option<u16>) -> Option<[[u8; 3]; 256]> {
        // The remaps follow the sprites' own palettes.
        self.palette(
            self.tile_clut_count
                + remap.map_or(usize::from(clut), |remap| {
                    self.sprite_clut_count + usize::from(remap)
                }),
        )
    }

    fn tile_colors(&self, _tile: Tile, position: usize, remap: u8) -> Option<[[u8; 3]; 256]> {
        if remap >= REMAPS_PER_TILE {
            return None;
        }
        self.palette(position * usize::from(REMAPS_PER_TILE) + usize::from(remap))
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

impl G24Parser<File> {
    pub fn new(filename: &str) -> Result<Self, std::io::Error> {
        File::open(filename).map(Self::from_reader)
    }
}

impl<R: Read> G24Parser<R> {
    pub fn from_reader(reader: R) -> Self {
        Self(BufReader::new(reader))
    }

    pub fn parse_header(&mut self) -> Result<G24Header, StyleError> {
        let mut buf_u32 = [0u8; 4];
        let mut read_u32 = || -> io::Result<u32> {
            self.0.read_exact(&mut buf_u32)?;
            Ok(u32::from_le_bytes(buf_u32))
        };

        let version = read_u32()?;
        if version != G24_VERSION {
            return Err(StyleError::InvalidHeaderMagicVersion {
                expected: G24_VERSION,
                version,
            });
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
            return Err(StyleError::InvalidSpriteNumber(sprite_numbers_size));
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

    /// Read a whole style from a stream positioned at the G24 header.
    pub fn parse_style(&mut self) -> Result<Style, StyleError> {
        let header = self.parse_header()?;
        let tile_sizes = [header.side_size, header.lid_size, header.aux_size];
        let tile_bytes = tile_bytes(tile_sizes)?;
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

        let tiles = Tiles::new(tile_sizes, read_section(&mut self.0, tile_bytes)?);
        let animations = read_animations(&read_section(
            &mut self.0,
            u64::from(header.animation_size),
        )?)?;
        let clut = read_section(
            &mut self.0,
            u64::from(header.clut_size).next_multiple_of(CLUT_PAGE_SIZE as u64),
        )?;
        if header.palette_index_size % 2 != 0 {
            return Err(StyleError::InvalidPaletteIndexSize);
        }
        let palette_indices = read_section(&mut self.0, u64::from(header.palette_index_size))?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let objects = read_object_info(&mut self.0, header.object_info_size)?;
        let cars = read_car_info(&mut self.0, header.car_info_size, |car, _| {
            let first_remap = car * usize::from(REMAPS_PER_CAR);
            std::array::from_fn(|remap| (first_remap + remap) as u16)
        })?;
        // The remaps of the pedestrians follow those of the cars.
        let first_clothes = cars.len() * usize::from(REMAPS_PER_CAR);
        let clothes = (first_clothes..first_clothes + CLOTHES_COUNT)
            .map(|remap| remap as u16)
            .collect();
        let sprite_info = read_sprite_info(&mut self.0, header.sprite_info_size, sprite_place)?;
        let sprite_graphics = read_section(&mut self.0, u64::from(header.sprite_graphics_size))?;
        let sprite_numbers = read_sprite_numbers(&mut self.0)?;

        Ok(Style {
            sprite_numbers,
            cars,
            objects,
            clothes,
            animations,
            tiles,
            sprite_info,
            sprite_graphics,
            colors: Box::new(G24Colors {
                clut,
                palette_indices,
                tile_clut_count: (header.tile_clut_size / 1024) as usize,
                sprite_clut_count: (header.sprite_clut_size / 1024) as usize,
            }),
        })
    }
}

fn sprite_place(record: &[u8; 12]) -> SpritePlace {
    SpritePlace {
        clut: u16::from_le_bytes([record[6], record[7]]),
        x_offset: record[8],
        y_offset: record[9],
        page: u16::from_le_bytes([record[10], record[11]]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_place_reads_the_end_of_the_record() {
        let place = sprite_place(&[0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6]);
        assert_eq!((place.clut, place.page), (0x0201, 0x0605));
        assert_eq!((place.x_offset, place.y_offset), (3, 4));
    }

    /// One tile palette, one sprite palette and one car remap, which use
    /// palettes 0, 65 (the second one on clut page 1) and 1.
    fn colors() -> G24Colors {
        let mut clut = vec![0; 2 * CLUT_PAGE_SIZE];
        // Colour index 5, as BGRA.
        let row = 5 * CLUTS_PER_PAGE * 4;
        clut[CLUT_PAGE_SIZE + row + 4..][..3].copy_from_slice(&[10, 20, 30]);
        clut[row + 4..][..3].copy_from_slice(&[40, 50, 60]);
        G24Colors {
            clut,
            palette_indices: vec![0, 65, 1],
            tile_clut_count: 1,
            sprite_clut_count: 1,
        }
    }

    #[test]
    fn colors_come_from_the_sprite_palette() {
        let colors = colors().sprite_colors(0, None).unwrap();
        assert_eq!(colors[5], [30, 20, 10]);
        assert_eq!(colors[4], [0, 0, 0]);
    }

    #[test]
    fn colors_come_from_the_remap_palette() {
        assert_eq!(colors().sprite_colors(0, Some(0)).unwrap()[5], [60, 50, 40]);
    }

    #[test]
    fn colors_reject_missing_palettes() {
        assert!(colors().sprite_colors(2, None).is_none());
        assert!(colors().sprite_colors(0, Some(1)).is_none());
        let mut colors = colors();
        colors.palette_indices[1] = 128;
        assert!(colors.sprite_colors(0, None).is_none());
    }
}
