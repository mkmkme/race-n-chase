use std::{
    array,
    io::{self, BufReader, Read},
    ops::Range,
};

use log::info;

use crate::style::{
    read_car_info, read_object_info, read_section, read_sprite_info, read_sprite_numbers,
    tile_bytes, SpritePlace, SpriteType, Style, StyleColors, StyleError, EXPECTED_SPRITE_NUMBER,
};
use crate::tiles::{read_animations, Tile, TileKind, Tiles, REMAPS_PER_TILE};

pub(crate) const GRY_VERSION: u32 = 325;
const COLOR_COUNT: usize = 256;
const PALETTE_SIZE: usize = COLOR_COUNT * 3;
const REMAP_TABLES_SIZE: usize = COLOR_COUNT * COLOR_COUNT;
/// The remaps for pedestrians that OpenGTA uses.
const CLOTHES: Range<u16> = 131..187;
const TILE_SIZE: u32 = 4096;
const TILE_PAGE_SIZE: u64 = 65536;

/// Parses the 8-bit styles, whose sprites all share one palette.
pub struct GryParser<R>(BufReader<R>);

struct GryHeader {
    side_size: u32,
    lid_size: u32,
    aux_size: u32,
    animation_size: u32,
    palette_size: u32,
    remap_tables_size: u32,
    remap_index_size: u32,
    object_info_size: u32,
    car_info_size: u32,
    sprite_info_size: u32,
    sprite_graphics_size: u32,
    sprite_numbers_size: u32,
}

struct GryColors {
    palette: [[u8; 3]; COLOR_COUNT],
    /// `COLOR_COUNT` tables that replace each colour index with another.
    remap_tables: Vec<u8>,
    /// Which tables each lid's remaps use.
    lid_remaps: Vec<[u8; REMAPS_PER_TILE as usize]>,
}

impl StyleColors for GryColors {
    fn sprite_colors(&self, _clut: u16, remap: Option<u16>) -> Option<[[u8; 3]; COLOR_COUNT]> {
        let Some(remap) = remap else {
            return Some(self.palette);
        };
        let tables = self.remap_tables.as_chunks::<COLOR_COUNT>().0;
        let table = tables.get(usize::from(remap))?;
        Some(table.map(|index| self.palette[usize::from(index)]))
    }

    fn tile_colors(
        &self,
        tile: Tile,
        _position: usize,
        remap: u8,
    ) -> Option<[[u8; 3]; COLOR_COUNT]> {
        let table = match tile.kind {
            TileKind::Lid if remap != 0 => {
                let tables = self.lid_remaps.get(usize::from(tile.number))?;
                Some(u16::from(*tables.get(usize::from(remap))?))
            }
            // The other tiles have no remaps in this format.
            _ => None,
        };
        self.sprite_colors(0, table)
    }
}

impl<R: Read> GryParser<R> {
    pub fn from_reader(reader: R) -> Self {
        Self(BufReader::new(reader))
    }

    /// Read a whole style from a stream positioned at the GRY header.
    pub fn parse_style(&mut self) -> Result<Style, StyleError> {
        let reader = &mut self.0;
        let header = read_header(reader)?;
        header.log_tiles();
        let tile_sizes = [header.side_size, header.lid_size, header.aux_size];
        let tile_bytes = tile_bytes(tile_sizes)?;
        header.log_sections();

        let tiles = Tiles::new(tile_sizes, read_section(reader, tile_bytes)?);
        let animations = read_animations(&read_section(reader, header.animation_size.into())?)?;
        let palette = read_section(reader, header.palette_size.into())?;
        let remap_tables = read_section(reader, header.remap_tables_size.into())?;
        if palette.len() != PALETTE_SIZE || remap_tables.len() != REMAP_TABLES_SIZE {
            return Err(StyleError::InvalidPaletteSizes {
                palette: header.palette_size,
                remap_tables: header.remap_tables_size,
            });
        }
        let lid_remaps = read_section(reader, header.remap_index_size.into())?
            .as_chunks()
            .0
            .to_vec();
        let objects = read_object_info(reader, header.object_info_size)?;
        let cars = read_car_info(reader, header.car_info_size, |_, remaps| {
            remaps.map(u16::from)
        })?;
        let sprite_info = read_sprite_info(reader, header.sprite_info_size, sprite_place)?;
        let sprite_graphics = read_section(reader, header.sprite_graphics_size.into())?;
        let sprite_numbers = read_sprite_numbers(reader)?;

        // Without the padding that `tile_bytes` includes.
        let graphics_size: u64 = tile_sizes.map(u64::from).iter().sum();
        info!("* graphics info *");
        info!(
            "{graphics_size} bytes in {} pages {} images",
            graphics_size / TILE_PAGE_SIZE,
            graphics_size / u64::from(TILE_SIZE)
        );
        info!(
            "{} sprites ({}) total: {} bytes",
            sprite_info.len(),
            header.sprite_info_size,
            header.sprite_graphics_size
        );
        info!("sprite numbers:");
        for sprite_type in SpriteType::ALL {
            info!(
                "{} sprites of type {}",
                sprite_numbers.count_by_type(sprite_type),
                sprite_type.name()
            );
        }
        info!("#object-info: {} #car-info: {}", objects.len(), cars.len());

        let colors = palette.as_chunks::<3>().0;
        Ok(Style {
            sprite_numbers,
            cars,
            objects,
            clothes: CLOTHES.collect(),
            animations,
            tiles,
            sprite_info,
            sprite_graphics,
            colors: Box::new(GryColors {
                palette: array::from_fn(|index| colors[index].map(expand_channel)),
                remap_tables,
                lid_remaps,
            }),
        })
    }
}

fn read_header(reader: &mut impl Read) -> Result<GryHeader, StyleError> {
    let mut read_u32 = || -> io::Result<u32> {
        let mut bytes = [0; 4];
        reader.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    };
    let version = read_u32()?;
    if version != GRY_VERSION {
        return Err(StyleError::InvalidHeaderMagicVersion {
            expected: GRY_VERSION,
            version,
        });
    }
    let header = GryHeader {
        side_size: read_u32()?,
        lid_size: read_u32()?,
        aux_size: read_u32()?,
        animation_size: read_u32()?,
        palette_size: read_u32()?,
        remap_tables_size: read_u32()?,
        remap_index_size: read_u32()?,
        object_info_size: read_u32()?,
        car_info_size: read_u32()?,
        sprite_info_size: read_u32()?,
        sprite_graphics_size: read_u32()?,
        sprite_numbers_size: read_u32()?,
    };
    if header.sprite_numbers_size != EXPECTED_SPRITE_NUMBER {
        return Err(StyleError::InvalidSpriteNumber(header.sprite_numbers_size));
    }
    Ok(header)
}

impl GryHeader {
    fn log_tiles(&self) {
        info!(
            "Block textures: S {} L {} A {}",
            self.side_size / TILE_SIZE,
            self.lid_size / TILE_SIZE,
            self.aux_size / TILE_SIZE
        );
    }

    fn log_sections(&self) {
        info!(
            "Anim size: {} palette size: {} remap size: {} remap-index size: {}",
            self.animation_size, self.palette_size, self.remap_tables_size, self.remap_index_size
        );
        info!(
            "Obj-info size: {} car-size: {} sprite-info size: {} graphic size: {} numbers s: {}",
            self.object_info_size,
            self.car_info_size,
            self.sprite_info_size,
            self.sprite_graphics_size,
            self.sprite_numbers_size
        );
    }
}

/// Scale a 6-bit VGA colour channel to 8 bits. OpenGTA uses the stored values
/// as they are, which makes everything about four times too dark.
fn expand_channel(value: u8) -> u8 {
    let value = value & 0x3f;
    value << 2 | value >> 4
}

fn sprite_place(record: &[u8; 10]) -> SpritePlace {
    // The offset of the first pixel: x, y and page, from the lowest byte.
    let [x_offset, y_offset, page_low, page_high] = [6, 7, 8, 9].map(|byte| record[byte]);
    SpritePlace {
        page: u16::from_le_bytes([page_low, page_high]),
        x_offset,
        y_offset,
        clut: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{GRY_REMAPS_OFFSET, OBJECT_INFO_SIZE};

    #[test]
    fn channels_expand_to_the_full_range() {
        assert_eq!([0, 1, 32, 63].map(expand_channel), [0, 4, 130, 255]);
    }

    #[test]
    fn sprite_place_splits_the_pixel_offset() {
        let place = sprite_place(&[0, 0, 0, 0, 0, 0, 1, 2, 3, 4]);
        assert_eq!((place.x_offset, place.y_offset), (1, 2));
        assert_eq!(place.page, 0x0403);
    }

    #[test]
    fn remaps_replace_colour_indices() {
        let mut colors = GryColors {
            palette: array::from_fn(|index| [index as u8; 3]),
            remap_tables: vec![0; REMAP_TABLES_SIZE],
            lid_remaps: Vec::new(),
        };
        // Table 2 turns colour index 5 into 7.
        colors.remap_tables[2 * COLOR_COUNT + 5] = 7;
        assert_eq!(colors.sprite_colors(0, None).unwrap()[5], [5; 3]);
        assert_eq!(colors.sprite_colors(0, Some(2)).unwrap()[5], [7; 3]);
        assert!(colors.sprite_colors(0, Some(256)).is_none());
    }

    /// A whole style file with one car and one 2x1 sprite.
    fn style_file() -> Vec<u8> {
        let mut car = vec![0; 174];
        car[GRY_REMAPS_OFFSET..][..12].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        let sprite = [2, 1, 0, 0, 2, 0, 0, 0, 0, 0];
        let mut palette = vec![0; PALETTE_SIZE];
        palette[3..6].copy_from_slice(&[63, 0, 63]);
        let sizes = [
            TILE_SIZE,
            0,
            0,
            1,
            PALETTE_SIZE as u32,
            REMAP_TABLES_SIZE as u32,
            2,
            OBJECT_INFO_SIZE as u32,
            car.len() as u32,
            sprite.len() as u32,
            2,
            EXPECTED_SPRITE_NUMBER,
        ];

        let mut file = GRY_VERSION.to_le_bytes().to_vec();
        file.extend(sizes.iter().flat_map(|size| size.to_le_bytes()));
        // One tile padded to four, then the animation byte.
        file.extend(vec![0xff; 4 * TILE_SIZE as usize + 1]);
        file.extend(palette);
        file.extend(vec![0; REMAP_TABLES_SIZE]);
        file.extend(vec![0xff; 2 + OBJECT_INFO_SIZE]);
        file.extend(car);
        file.extend(sprite);
        file.extend([0, 1]);
        file.extend([1, 0]);
        file.extend(vec![0; EXPECTED_SPRITE_NUMBER as usize - 2]);
        file
    }

    #[test]
    fn parse_style_finds_every_section() {
        let style = crate::style::parse_style(&style_file()[..]).unwrap();
        assert_eq!(style.sprite_numbers.count_by_type(SpriteType::Arrow), 1);
        assert_eq!(style.cars.len(), 1);
        assert_eq!(
            style.cars[0].remaps,
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
        );
        let bitmap = style.sprite_bitmap(0, None, Default::default()).unwrap();
        assert_eq!(bitmap.pixels, [0, 0, 0, 0, 255, 0, 255, 255]);
    }

    #[test]
    fn parse_style_rejects_unknown_versions() {
        let mut file = style_file();
        file[0] = 0;
        assert!(matches!(
            crate::style::parse_style(&file[..]),
            Err(StyleError::UnknownVersion(0x100))
        ));
    }
}
