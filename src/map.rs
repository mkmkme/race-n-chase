//! CMP files, which hold a city: its blocks, objects, routes and districts.

use std::{
    fmt,
    io::{self, Read},
};

use log::debug;
use thiserror::Error;

use crate::{
    slope::{Side, Slope},
    style::read_section,
};

const MAP_VERSION: u32 = 331;
const HEADER_SIZE: usize = 28;
const BLOCK_SIZE: usize = 8;
const OBJECT_SIZE: usize = 14;
const SECTOR_SIZE: usize = 35;
const LOCATIONS_PER_KIND: usize = 6;

/// How many columns of blocks a map has along each side.
pub const MAP_SIDE: usize = 256;
/// How many blocks fit on top of each other.
pub const MAP_HEIGHT: u8 = 6;

/// A city. In all its positions x grows to the east, y to the south, and z
/// down from the top of the map.
pub struct Map {
    pub style_number: u8,
    pub sample_number: u8,
    pub objects: Vec<MapObject>,
    pub routes: Vec<Route>,
    pub locations: Vec<Location>,
    pub sectors: Vec<Sector>,
    blocks: Vec<Block>,
    columns: Columns,
}

impl Map {
    /// The distinct blocks; columns share them.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The blocks of a column, from the lowest one up.
    pub fn column(&self, x: u8, y: u8) -> impl DoubleEndedIterator<Item = &Block> + '_ {
        self.columns
            .block_ids(x, y)
            .iter()
            .rev()
            .map(|&id| &self.blocks[usize::from(id)])
    }

    /// How many blocks a column has.
    pub fn column_height(&self, x: u8, y: u8) -> usize {
        self.columns.block_ids(x, y).len()
    }

    /// How high the ground is below a point, or around it if the point is
    /// inside something solid. Unlike elsewhere in a map, heights are counted
    /// from its bottom up. Outside of the map, the ground is at its bottom.
    pub fn ground_below(&self, x: f32, y: f32, height: f32) -> f32 {
        let in_map = 0.0..MAP_SIDE as f32;
        if !in_map.contains(&x) || !in_map.contains(&y) {
            return 0.0;
        }
        let mut ground = 0.0;
        for (level, block) in (0u8..).map(f32::from).zip(self.column(x as u8, y as u8)) {
            // Blocks above the point only matter if there is no gap below them.
            if level > height && level > ground {
                break;
            }
            if let Some(block_ground) = block.ground_at(x.fract(), y.fract()) {
                ground = level + block_ground;
            }
        }
        ground
    }

    /// The smallest sector that covers a column.
    pub fn sector_at(&self, x: u8, y: u8) -> Option<&Sector> {
        self.sectors
            .iter()
            .filter(|sector| sector.contains(x, y))
            .min_by_key(|sector| sector.area())
    }
}

/// Which blocks are in each column. Reading checks everything, so that looking
/// up a column cannot fail.
struct Columns {
    /// Where each column starts in `data`, row by row.
    starts: Vec<usize>,
    /// Each column is the number of empty blocks at its top, followed by the
    /// ids of the others from the highest one down.
    data: Vec<u16>,
}

impl Columns {
    fn new(offsets: &[u8], data: &[u8], block_count: usize) -> Result<Self, MapError> {
        let data: Vec<_> = data
            .as_chunks()
            .0
            .iter()
            .map(|&bytes| u16::from_le_bytes(bytes))
            .collect();
        let starts = offsets
            .as_chunks()
            .0
            .iter()
            .enumerate()
            .map(|(index, &bytes)| {
                Self::check(u32::from_le_bytes(bytes), &data, block_count).ok_or(
                    MapError::InvalidColumn {
                        x: index % MAP_SIDE,
                        y: index / MAP_SIDE,
                    },
                )
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { starts, data })
    }

    /// Turn a column's byte offset into its start, if the column is valid.
    fn check(offset: u32, data: &[u16], block_count: usize) -> Option<usize> {
        let offset = usize::try_from(offset).ok()?;
        if offset % size_of::<u16>() != 0 {
            return None;
        }
        let start = offset / size_of::<u16>();
        let (&empty, ids) = data.get(start..)?.split_first()?;
        let height = u16::from(MAP_HEIGHT).checked_sub(empty)?;
        ids.get(..usize::from(height))?
            .iter()
            .all(|&id| usize::from(id) < block_count)
            .then_some(start)
    }

    fn block_ids(&self, x: u8, y: u8) -> &[u16] {
        let start = self.starts[usize::from(y) * MAP_SIDE + usize::from(x)];
        let height = u16::from(MAP_HEIGHT) - self.data[start];
        &self.data[start + 1..][..usize::from(height)]
    }
}

/// A cube of the city, which may have a slope for a top.
#[derive(Debug)]
pub struct Block {
    pub kind: BlockKind,
    /// The ways traffic may go.
    pub directions: Directions,
    /// The style's tile for each face; 0 for none.
    pub faces: Faces,
    /// Whether the faces have holes. The left tile of such a block is a fence
    /// seen from both sides if the right one is the same or missing. The top
    /// and bottom ones likewise make a fence at the top.
    pub flat: bool,
    /// The shape of the top.
    pub slope: Slope,
    /// How many quarter turns to rotate the lid tile clockwise.
    pub lid_rotation: u8,
    /// Which of the style's four palettes to colour the lid tile with.
    pub lid_remap: u8,
    /// Whether the top and bottom tiles are mirrored.
    pub flip_top_bottom: bool,
    /// Whether the left and right tiles are mirrored.
    pub flip_left_right: bool,
    pub feature: BlockFeature,
    pub railway: bool,
}

impl Block {
    fn new(record: &[u8; BLOCK_SIZE]) -> Result<Self, MapError> {
        let &[type_low, type_high, extra, left, right, top, bottom, lid] = record;
        let slope = type_high & 0x3f;
        Ok(Self {
            kind: BlockKind::new((type_low >> 4) & 7),
            directions: Directions {
                up: type_low & 1 != 0,
                down: type_low & 2 != 0,
                left: type_low & 4 != 0,
                right: type_low & 8 != 0,
            },
            faces: Faces {
                left,
                right,
                top,
                bottom,
                lid,
            },
            flat: type_low & 0x80 != 0,
            slope: Slope::new(slope).ok_or(MapError::InvalidSlope(slope))?,
            lid_rotation: type_high >> 6,
            lid_remap: (extra >> 3) & 3,
            flip_top_bottom: extra & 0x20 != 0,
            flip_left_right: extra & 0x40 != 0,
            feature: BlockFeature::new(extra & 7),
            railway: extra & 0x80 != 0,
        })
    }

    /// The style's tile for the wall that stands on an edge of the block, if there
    /// is one. Both sides of a fence count.
    pub fn wall(&self, side: Side) -> Option<u8> {
        let Faces {
            left,
            right,
            top,
            bottom,
            ..
        } = self.faces;
        let tile = match side {
            Side::North => top,
            Side::West => left,
            // The second side of a fence stands where the first one does.
            Side::South if self.flat && bottom == top => 0,
            Side::East if self.flat && right == left => 0,
            Side::South => bottom,
            Side::East => right,
        };
        (tile != 0).then_some(tile)
    }

    /// How high above the bottom of the block one stands at a point of it, all
    /// from 0 to 1. Blocks of water, road, pavement or field are the space above
    /// a surface, which is the lid of the block below, unless they are slopes.
    pub fn ground_at(&self, x: f32, y: f32) -> Option<f32> {
        match self.kind {
            BlockKind::Air if self.faces.lid == 0 || self.flat => None,
            BlockKind::Water | BlockKind::Road | BlockKind::Pavement | BlockKind::Field
                if self.slope.is_flat() =>
            {
                Some(0.0)
            }
            _ => Some(self.slope.height_at(x, y)),
        }
    }
}

/// The directions as seen from above: up is north.
#[derive(Clone, Copy, Debug)]
pub struct Directions {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

/// The tile of each face. The walls are named as seen from above, so the top
/// one is to the north. The lid is what covers the block.
#[derive(Clone, Copy, Debug)]
pub struct Faces {
    pub left: u8,
    pub right: u8,
    pub top: u8,
    pub bottom: u8,
    pub lid: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Air,
    Water,
    Road,
    Pavement,
    Field,
    Building,
    Unknown(u8),
}

impl BlockKind {
    fn new(value: u8) -> Self {
        match value {
            0 => Self::Air,
            1 => Self::Water,
            2 => Self::Road,
            3 => Self::Pavement,
            4 => Self::Field,
            5 => Self::Building,
            _ => Self::Unknown(value),
        }
    }
}

impl fmt::Display for BlockKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Air => f.write_str("air"),
            Self::Water => f.write_str("water"),
            Self::Road => f.write_str("road"),
            Self::Pavement => f.write_str("pavement"),
            Self::Field => f.write_str("field"),
            Self::Building => f.write_str("building"),
            Self::Unknown(value) => write!(f, "unknown ({value})"),
        }
    }
}

/// What else is on a block. OpenGTA took the meanings from a map editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockFeature {
    None,
    TrafficLights,
    RailwayEndTurn,
    RailwayStartTurn,
    RailwayStation,
    RailwayStationTrain,
    Unknown(u8),
}

impl BlockFeature {
    fn new(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::TrafficLights,
            4 => Self::RailwayEndTurn,
            5 => Self::RailwayStartTurn,
            6 => Self::RailwayStation,
            7 => Self::RailwayStationTrain,
            _ => Self::Unknown(value),
        }
    }
}

impl fmt::Display for BlockFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("none"),
            Self::TrafficLights => f.write_str("traffic lights"),
            Self::RailwayEndTurn => f.write_str("railway end turn"),
            Self::RailwayStartTurn => f.write_str("railway start turn"),
            Self::RailwayStation => f.write_str("railway station"),
            Self::RailwayStationTrain => f.write_str("railway station train"),
            Self::Unknown(value) => write!(f, "unknown ({value})"),
        }
    }
}

/// An object or a parked car. Positions are in pixels.
#[derive(Debug)]
pub struct MapObject {
    pub x: u16,
    pub y: u16,
    pub z: u16,
    /// A car's model, or else the number of the style's object record.
    pub kind: u8,
    pub remap: u8,
    /// 1024 is a full turn, as for pitch and roll.
    pub rotation: u16,
    pub pitch: u16,
    pub roll: u16,
}

impl MapObject {
    pub const PIXELS_PER_BLOCK: u16 = 64;

    fn new(record: &[u8; OBJECT_SIZE]) -> Self {
        let u16_at = |offset: usize| u16::from_le_bytes([record[offset], record[offset + 1]]);
        Self {
            x: u16_at(0),
            y: u16_at(2),
            z: u16_at(4),
            kind: record[6],
            remap: record[7],
            rotation: u16_at(8),
            pitch: u16_at(10),
            roll: u16_at(12),
        }
    }

    pub fn is_car(&self) -> bool {
        self.remap >= 128
    }
}

/// A position in blocks. The highest one a column can have is at z 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockPosition {
    pub x: u8,
    pub y: u8,
    pub z: u8,
}

impl BlockPosition {
    fn new([x, y, z]: [u8; 3]) -> Self {
        Self { x, y, z }
    }
}

/// A path through the city. OpenGTA does not say what the kinds are.
#[derive(Debug)]
pub struct Route {
    pub kind: u8,
    pub vertices: Vec<BlockPosition>,
}

#[derive(Debug)]
pub struct Location {
    pub kind: LocationKind,
    pub position: BlockPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationKind {
    Police,
    Hospital,
    Fire,
    Unknown(u8),
}

impl LocationKind {
    /// The kinds in the order stored in a map.
    const ALL: [Self; 6] = [
        Self::Police,
        Self::Hospital,
        Self::Unknown(2),
        Self::Unknown(3),
        Self::Fire,
        Self::Unknown(5),
    ];
}

impl fmt::Display for LocationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Police => f.write_str("police"),
            Self::Hospital => f.write_str("hospital"),
            Self::Fire => f.write_str("fire"),
            Self::Unknown(value) => write!(f, "unknown ({value})"),
        }
    }
}

/// A district of the city.
#[derive(Debug)]
pub struct Sector {
    pub x: u8,
    pub y: u8,
    pub width: u8,
    pub height: u8,
    /// The number of a sound sample and of the FXT message with the district's
    /// name.
    pub sample: u8,
    /// The name in the map itself, which the game does not show.
    pub name: String,
}

impl Sector {
    fn new(record: &[u8; SECTOR_SIZE]) -> Self {
        let &[x, y, width, height, sample, ref name @ ..] = record;
        // What follows the null byte is left over from longer names.
        let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
        Self {
            x,
            y,
            width,
            height,
            sample,
            name: String::from_utf8_lossy(name).into_owned(),
        }
    }

    pub fn contains(&self, x: u8, y: u8) -> bool {
        // As in OpenGTA, a sector includes the column after its last one.
        let covers = |start: u8, length: u8, position: u8| {
            position
                .checked_sub(start)
                .is_some_and(|offset| offset <= length)
        };
        covers(self.x, self.width, x) && covers(self.y, self.height, y)
    }

    /// The key of the FXT message for the part of the district that a column is
    /// in, such as `ne` for the northeast. The parts divide it into nine.
    pub fn part_key(&self, x: u8, y: u8) -> &'static str {
        let third = |start: u8, length: u8, position: u8| {
            let offset = u16::from(position.saturating_sub(start));
            let length = u16::from(length);
            if offset * 3 <= length {
                0
            } else if offset * 3 < length * 2 {
                1
            } else {
                2
            }
        };
        [["nw", "n", "ne"], ["w", "c", "e"], ["sw", "s", "se"]][third(self.y, self.height, y)]
            [third(self.x, self.width, x)]
    }

    fn area(&self) -> u16 {
        u16::from(self.width) * u16::from(self.height)
    }
}

#[derive(Debug, Error)]
pub enum MapError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Unknown map version {0}, expected {MAP_VERSION}")]
    UnknownVersion(u32),
    #[error("The {section} section is {size} bytes, which is not a multiple of {record}")]
    InvalidSectionSize {
        section: &'static str,
        size: u32,
        record: usize,
    },
    #[error("Unknown slope {0}, expected at most 44")]
    InvalidSlope(u8),
    #[error("The column at {x}, {y} is invalid")]
    InvalidColumn { x: usize, y: usize },
}

pub fn parse_map(mut reader: impl Read) -> Result<Map, MapError> {
    let mut header = [0; HEADER_SIZE];
    reader.read_exact(&mut header)?;
    let u32_at = |offset: usize| u32::from_le_bytes([0, 1, 2, 3].map(|byte| header[offset + byte]));

    let version = u32_at(0);
    if version != MAP_VERSION {
        return Err(MapError::UnknownVersion(version));
    }
    let [route_size, object_size, column_size, block_size, sector_size] =
        [8, 12, 16, 20, 24].map(u32_at);

    let offsets = read_section(&mut reader, (MAP_SIDE * MAP_SIDE * size_of::<u32>()) as u64)?;
    check_size("column", column_size, size_of::<u16>())?;
    let columns = read_section(&mut reader, u64::from(column_size))?;
    let blocks = read_records(&mut reader, "block", block_size, Block::new)?
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let objects = read_records(&mut reader, "object", object_size, MapObject::new)?;
    let routes = read_routes(&mut reader, route_size)?;
    let locations = read_locations(&mut reader)?;
    let mut sectors = read_records(&mut reader, "sector", sector_size, Sector::new)?;

    // NYC.CMP starts with a few of these.
    let sector_count = sectors.len();
    sectors.retain(|sector| sector.area() != 0);
    if sectors.len() != sector_count {
        debug!("skipped {} empty sectors", sector_count - sectors.len());
    }

    Ok(Map {
        style_number: header[4],
        sample_number: header[5],
        objects,
        routes,
        locations,
        sectors,
        columns: Columns::new(&offsets, &columns, blocks.len())?,
        blocks,
    })
}

fn check_size(section: &'static str, size: u32, record: usize) -> Result<(), MapError> {
    if !(size as usize).is_multiple_of(record) {
        return Err(MapError::InvalidSectionSize {
            section,
            size,
            record,
        });
    }
    Ok(())
}

fn read_records<const N: usize, T>(
    reader: &mut impl Read,
    section: &'static str,
    size: u32,
    parse: impl Fn(&[u8; N]) -> T,
) -> Result<Vec<T>, MapError> {
    check_size(section, size, N)?;
    let bytes = read_section(reader, u64::from(size))?;
    Ok(bytes.as_chunks().0.iter().map(parse).collect())
}

fn read_routes(reader: &mut impl Read, size: u32) -> io::Result<Vec<Route>> {
    let mut section = reader.by_ref().take(u64::from(size));
    let mut routes = Vec::new();
    while section.limit() != 0 {
        let mut start = [0; 2];
        section.read_exact(&mut start)?;
        let [vertex_count, kind] = start;
        let mut vertices = Vec::with_capacity(usize::from(vertex_count));
        for _ in 0..vertex_count {
            vertices.push(read_position(&mut section)?);
        }
        routes.push(Route { kind, vertices });
    }
    Ok(routes)
}

fn read_locations(reader: &mut impl Read) -> io::Result<Vec<Location>> {
    let mut locations = Vec::new();
    for kind in LocationKind::ALL {
        for _ in 0..LOCATIONS_PER_KIND {
            let position = read_position(reader)?;
            // Unused entries are all zeros.
            if position != BlockPosition::new([0; 3]) {
                locations.push(Location { kind, position });
            }
        }
    }
    Ok(locations)
}

fn read_position(reader: &mut impl Read) -> io::Result<BlockPosition> {
    let mut position = [0; 3];
    reader.read_exact(&mut position)?;
    Ok(BlockPosition::new(position))
}
