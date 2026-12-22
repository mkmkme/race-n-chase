use std::{
    fs::File,
    io::{self, BufReader, Read},
};

use log::info;
use thiserror::Error;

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

#[derive(Debug, Error)]
pub enum FontError {
    #[error("Could not read the font's {section}: {source}")]
    Read {
        section: &'static str,
        source: io::Error,
    },
    #[error("The font has no character {0}")]
    MissingCharacter(usize),
}

impl Character {
    pub fn new(parser: &mut FontParser<impl Read>, height: u8) -> Result<Self, FontError> {
        let mut width = [0];
        parser.read(&mut width, "character width")?;
        let [width] = width;
        let mut data = vec![0; usize::from(height) * usize::from(width)];
        parser.read(&mut data, "character data")?;
        Ok(Self { width, data })
    }

    pub fn advance(&self) -> f32 {
        f32::from(self.width) * 1.1
    }
}

impl Palette {
    fn new(parser: &mut FontParser<impl Read>) -> Result<Self, FontError> {
        let mut palette = [0; 256 * 3];
        parser.read(&mut palette, "palette")?;
        Ok(Self(palette))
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
    pub fn new(parser: &mut FontParser<impl Read>) -> Result<Self, FontError> {
        let mut header = [0; 2];
        parser.read(&mut header, "header")?;
        let [num_chars, char_height] = header;
        info!("Font contains {num_chars} characters of height {char_height}");
        let mut chars = Vec::with_capacity(num_chars as usize);
        let mut total_width = 0u32;
        let mut largest_width = 0;
        for _ in 0..num_chars {
            let character = Character::new(parser, char_height)?;
            total_width += u32::from(character.width);
            largest_width = largest_width.max(character.width);
            chars.push(character);
        }
        info!("total width {total_width} largest width {largest_width}");
        Ok(Self {
            char_height,
            chars,
            palette: Palette::new(parser)?,
        })
    }

    pub fn character_height(&self) -> u8 {
        self.char_height
    }

    pub fn character(&self, idx: usize) -> Option<&Character> {
        self.chars.get(idx)
    }

    pub fn bitmap(&self, character: &Character) -> Vec<u8> {
        self.palette.apply(&character.data)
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

    fn read(&mut self, buffer: &mut [u8], section: &'static str) -> Result<(), FontError> {
        self.0
            .read_exact(buffer)
            .map_err(|source| FontError::Read { section, source })
    }
}
