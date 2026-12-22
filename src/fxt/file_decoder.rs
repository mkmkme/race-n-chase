use std::{
    fs::File,
    io::{BufReader, Read},
};

pub trait Decoder {
    fn position(&self) -> usize;
}

/// A decoder that reads from a file byte by byte and decodes the bytes into characters.
pub struct FileDecoder<R = File> {
    reader: BufReader<R>,
    cur_char: u8,
    cur_pos: usize,
}

impl FileDecoder<File> {
    pub fn new(filename: &str) -> Result<Self, std::io::Error> {
        File::open(filename).map(Self::from_reader)
    }
}

impl<R: Read> FileDecoder<R> {
    pub fn from_reader(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            cur_char: 0,
            cur_pos: 0,
        }
    }

    /// Undo the encoding of the current byte.
    ///
    /// ## Decoding algorithm
    ///
    /// The encoding is a simple one-character shift. The first 8 bytes,
    /// however, are encoded with a different algorithm. The first byte is
    /// subtracted by 1, then the result is subtracted by 0x63 shifted by the
    /// current position.
    fn decode_byte(&mut self) -> u8 {
        let mut c = self.cur_char as i16;
        c -= 1;
        if self.cur_pos <= 7 {
            c -= 0x63 << self.cur_pos;
            while c < 0 {
                c += 256;
            }
        }
        self.cur_pos += 1;
        c as u8
    }

    fn next_byte(&mut self) -> Option<u8> {
        self.reader
            .read_exact(std::slice::from_mut(&mut self.cur_char))
            .map(|_| self.decode_byte())
            .ok()
    }
}

impl<R: Read> Iterator for FileDecoder<R> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        let byte = self.next_byte()?;
        // The decoded text is UTF-8, where these start all the two-byte
        // characters up to U+00FF. The game uses no others.
        let character = match byte {
            0xc2 | 0xc3 => char::from(byte << 6 | self.next_byte()? & 0x3f),
            _ => char::from(byte),
        };
        // The French file has the Windows-1252 code of this letter.
        Some(if character == '\u{9c}' {
            'œ'
        } else {
            character
        })
    }
}

impl<R> Decoder for FileDecoder<R> {
    fn position(&self) -> usize {
        self.cur_pos
    }
}
