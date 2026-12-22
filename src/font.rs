use std::{
    fs::File,
    io::{BufReader, Read},
};

use log::info;

#[derive(Clone)]
pub struct Character {
    pub width: u8,
    pub data: Vec<u8>,
}

#[derive(Clone)]
struct Palette([u8; 256 * 3]);

#[derive(Clone)]
pub struct Font {
    char_height: u8,
    chars: Vec<Character>,
    palette: Palette,
}

pub struct FontParser<R = File>(BufReader<R>);

fn read_byte(parser: &mut FontParser<impl Read>) -> u8 {
    let mut buf = [0u8; 1];
    parser.0.read_exact(&mut buf).expect("Failed to read byte");
    buf[0]
}

impl Character {
    pub fn new(parser: &mut FontParser<impl Read>, height: u8) -> Self {
        let width = read_byte(parser);
        let length = height as usize * width as usize;
        let mut data = vec![0; length];
        parser
            .0
            .read_exact(&mut data)
            .expect("Failed to read character data");
        Self { width, data }
    }
}

impl Palette {
    fn new(parser: &mut FontParser<impl Read>) -> Self {
        let mut palette = [0; 256 * 3];
        parser
            .0
            .read_exact(&mut palette)
            .expect("Failed to read palette");
        Self(palette)
    }

    fn apply(&self, data: &Vec<u8>) -> Vec<u8> {
        let mut result = Vec::with_capacity(data.len() * 4);
        for &idx in data {
            let idx = idx as usize * 3;
            result.push(self.0[idx]);
            result.push(self.0[idx + 1]);
            result.push(self.0[idx + 2]);
            if idx == 0 {
                result.push(0);
            } else {
                result.push(0xff);
            }
        }
        result
    }
}

impl Font {
    pub fn new(parser: &mut FontParser<impl Read>) -> Self {
        let num_chars = read_byte(parser);
        let char_height = read_byte(parser);
        info!("Font contains {num_chars} characters of height {char_height}");
        let mut chars = Vec::with_capacity(num_chars as usize);
        let mut total_width = 0u32;
        let mut largest_width = 0;
        for _ in 0..num_chars {
            let character = Character::new(parser, char_height);
            total_width += u32::from(character.width);
            largest_width = largest_width.max(character.width);
            chars.push(character);
        }
        info!("total width {total_width} largest width {largest_width}");
        Self {
            char_height,
            chars,
            palette: Palette::new(parser),
        }
    }

    pub fn character_height(&self) -> u8 {
        self.char_height
    }

    pub fn character_width(&self, idx: usize) -> u8 {
        self.chars[idx].width
    }

    pub fn character_advance(&self, idx: usize) -> f32 {
        f32::from(self.character_width(idx)) * 1.1
    }

    pub fn character_bitmap(&self, idx: usize) -> Vec<u8> {
        let char = &self.chars[idx];
        self.palette.apply(&char.data)
    }
}

/// OpenGTA's character map for F_MTEXT.FON. Unmapped bytes use glyph zero.
pub fn mtext_glyph_index(character: u8) -> usize {
    match character {
        b'"' => 1,
        b'#' => 2,
        b'$' => 3,
        b'%' => 4,
        b'\'' => 6,
        b'(' => 7,
        b')' => 8,
        169 => 9,
        b','..=b'9' | b':'..=b'?' | b'A'..=b'Z' | b'\\' | b'a'..=b'z' => {
            usize::from(character - 33)
        }
        _ => 0,
    }
}

impl FontParser<File> {
    pub fn new(filename: &str) -> Result<Self, std::io::Error> {
        File::open(filename).map(Self::from_reader)
    }
}

impl<R: Read> FontParser<R> {
    pub fn from_reader(reader: R) -> Self {
        Self(BufReader::new(reader))
    }
}
