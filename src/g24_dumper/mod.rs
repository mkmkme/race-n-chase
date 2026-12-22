use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

use main_error::MainResult;
use race_n_chase::{
    g24parser::G24Parser,
    style::{DeltaSet, SpriteBitmap},
};

use crate::assets::Assets;

pub fn run(file: &str, index: usize, output: &Path) -> MainResult {
    let sprites = G24Parser::from_reader(Assets::new()?.open(file)?).parse_style()?;
    let bitmap = sprites.sprite_bitmap(index, None, DeltaSet::default())?;
    write_bmp(output, &bitmap)?;
    Ok(())
}

fn write_bmp(path: &Path, bitmap: &SpriteBitmap) -> io::Result<()> {
    let width = u32::from(bitmap.width);
    let height = u32::from(bitmap.height);
    if width == 0 || height == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "cannot export an empty sprite",
        ));
    }

    const FILE_HEADER_SIZE: u32 = 14;
    const V4_HEADER_SIZE: u32 = 108;
    let pixel_offset = FILE_HEADER_SIZE + V4_HEADER_SIZE;
    let image_size = width * height * 4;
    let mut output = BufWriter::new(File::create(path)?);

    output.write_all(b"BM")?;
    output.write_all(&(pixel_offset + image_size).to_le_bytes())?;
    output.write_all(&0u32.to_le_bytes())?; // reserved
    for field in [pixel_offset, V4_HEADER_SIZE, width, height] {
        output.write_all(&field.to_le_bytes())?;
    }
    output.write_all(&1u16.to_le_bytes())?; // color planes
    output.write_all(&32u16.to_le_bytes())?; // bits per pixel
    for field in [3, image_size, 0, 0, 0, 0] {
        // BI_BITFIELDS, image size, resolution, and palette fields.
        output.write_all(&field.to_le_bytes())?;
    }
    for mask in [0x00ff0000u32, 0x0000ff00, 0x000000ff, 0xff000000] {
        output.write_all(&mask.to_le_bytes())?;
    }
    output.write_all(&0x73524742u32.to_le_bytes())?; // sRGB
    output.write_all(&[0; 48])?; // color space endpoints and gamma

    // BMP stores rows bottom-up and pixels in BGRA order with these masks.
    for row in bitmap.pixels.rchunks_exact(width as usize * 4) {
        for &[red, green, blue, alpha] in row.as_chunks::<4>().0 {
            output.write_all(&[blue, green, red, alpha])?;
        }
    }
    output.flush()
}
