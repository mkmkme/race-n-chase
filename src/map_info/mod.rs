use std::io::{self, Write};

use main_error::MainResult;
use race_n_chase::map::{parse_map, Block, Directions, Map, MapObject, MAP_SIDE};

use crate::assets::Assets;

/// Print a summary of a map, or the blocks of the column at `position`.
pub fn run(map_filename: &str, position: Option<(u8, u8)>) -> MainResult {
    let map = parse_map(Assets::new()?.open(map_filename)?)?;
    let mut out = io::stdout().lock();
    match position {
        Some((x, y)) => print_column(&mut out, &map, x, y)?,
        None => print_summary(&mut out, &map)?,
    }
    Ok(())
}

fn print_summary(out: &mut impl Write, map: &Map) -> io::Result<()> {
    let placed: usize = (0..=u8::MAX)
        .flat_map(|y| (0..=u8::MAX).map(move |x| map.column_height(x, y)))
        .sum();
    let cars = map.objects.iter().filter(|object| object.is_car()).count();

    writeln!(out, "style:   {}", map.style_number)?;
    writeln!(out, "sample:  {}", map.sample_number)?;
    writeln!(out, "size:    {MAP_SIDE} x {MAP_SIDE} columns")?;
    writeln!(out, "blocks:  {placed}, {} distinct", map.blocks().len())?;
    writeln!(out, "objects: {}", map.objects.len() - cars)?;
    writeln!(out, "cars:    {cars}")?;
    writeln!(out, "routes:  {}", map.routes.len())?;

    writeln!(out, "locations:")?;
    for location in &map.locations {
        let position = location.position;
        writeln!(
            out,
            "  {} at {}, {}, {}",
            location.kind, position.x, position.y, position.z
        )?;
    }
    writeln!(out, "sectors:")?;
    for sector in &map.sectors {
        writeln!(
            out,
            "  {} at {}, {}, size {} x {}, sample {}",
            sector.name, sector.x, sector.y, sector.width, sector.height, sector.sample
        )?;
    }
    Ok(())
}

fn print_column(out: &mut impl Write, map: &Map, x: u8, y: u8) -> io::Result<()> {
    let sector = map.sector_at(x, y).map_or("(none)", |sector| &sector.name);
    writeln!(out, "column {x}, {y}")?;
    writeln!(out, "sector: {sector}")?;
    let blocks: Vec<_> = map.column(x, y).enumerate().collect();
    for (z, block) in blocks.into_iter().rev() {
        writeln!(out, "block {z}:")?;
        print_block(out, block)?;
    }
    for object in &map.objects {
        if object.x / MapObject::PIXELS_PER_BLOCK == u16::from(x)
            && object.y / MapObject::PIXELS_PER_BLOCK == u16::from(y)
        {
            writeln!(
                out,
                "{} {} at {}, {}, {}, rotation {}",
                if object.is_car() { "car" } else { "object" },
                object.kind,
                object.x,
                object.y,
                object.z,
                object.rotation
            )?;
        }
    }
    Ok(())
}

fn print_block(out: &mut impl Write, block: &Block) -> io::Result<()> {
    let faces = block.faces;
    writeln!(out, "  kind:       {}", block.kind)?;
    writeln!(out, "  directions: {}", direction_names(block.directions))?;
    writeln!(
        out,
        "  shape:      slope {}, flat {}",
        block.slope, block.flat
    )?;
    writeln!(
        out,
        "  tiles:      left {}, right {}, top {}, bottom {}, lid {}",
        faces.left, faces.right, faces.top, faces.bottom, faces.lid
    )?;
    writeln!(
        out,
        "  lid:        rotation {}, remap {}",
        block.lid_rotation, block.lid_remap
    )?;
    writeln!(
        out,
        "  flipped:    top-bottom {}, left-right {}",
        block.flip_top_bottom, block.flip_left_right
    )?;
    writeln!(
        out,
        "  feature:    {}, railway {}",
        block.feature, block.railway
    )
}

fn direction_names(directions: Directions) -> String {
    let names: Vec<_> = [
        (directions.up, "up"),
        (directions.down, "down"),
        (directions.left, "left"),
        (directions.right, "right"),
    ]
    .into_iter()
    .filter_map(|(allowed, name)| allowed.then_some(name))
    .collect();
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}
