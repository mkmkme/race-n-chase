use main_error::MainResult;
use race_n_chase::font::{Font, FontParser};

use crate::assets::Assets;

pub fn run(filename: &str) -> MainResult {
    info!("Parsing font file: {filename}");
    let mut parser = FontParser::from_reader(Assets::new()?.open(filename)?);
    let font = Font::new(&mut parser);
    let char_bitmap = font.character_bitmap(0);
    print_bitmap(&char_bitmap);
    Ok(())
}

fn print_bitmap(bitmap: &[u8]) {
    for (index, &[red, green, blue, alpha]) in bitmap.as_chunks::<4>().0.iter().enumerate() {
        println!("bitmap[{index}] = {red}, {green}, {blue}, {alpha}");
    }
}
