use std::{
    collections::HashMap,
    io::{self, Read},
};

use file_decoder::Decoder;
use log::{debug, warn};
use thiserror::Error;

pub mod file_decoder;

#[derive(Debug, Error)]
pub enum FXTError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Unexpected null byte at position {0}")]
    UnexpectedNull(usize),
}

#[derive(Debug)]
enum FXTToken {
    Key(String),
    Value(String),
    End,
}

#[derive(PartialEq, Eq)]
enum State {
    NewToken,
    ParsingKey,
    ParsingValue,
}

struct Parser<T: Decoder> {
    state: State,
    decoder: T,
}

/// Parses a FXT file and returns a HashMap with the keys and values.
pub fn parse_fxt(filename: &str) -> Result<HashMap<String, String>, FXTError> {
    parse_fxt_impl(file_decoder::FileDecoder::new(filename)?)
}

/// Parses FXT data from an open reader.
pub fn parse_fxt_reader(reader: impl Read) -> Result<HashMap<String, String>, FXTError> {
    parse_fxt_impl(file_decoder::FileDecoder::from_reader(reader))
}

fn parse_fxt_impl<T: Decoder + Iterator<Item = io::Result<char>>>(
    decoder: T,
) -> Result<HashMap<String, String>, FXTError> {
    let mut ret = HashMap::new();
    let mut cur_key = None;
    let mut parser = Parser::new(decoder);
    loop {
        let token = parser.parse_token()?;
        debug!("Got token: {:?}", token);
        match token {
            FXTToken::Key(key) => {
                if cur_key.is_some() {
                    warn!(
                        "Got key '{key}' without value at position {pos}",
                        pos = parser.get_position()
                    );
                }
                cur_key = Some(FXTToken::Key(key));
            }
            FXTToken::Value(value) => {
                if let Some(FXTToken::Key(key)) = cur_key.take() {
                    ret.insert(key, value);
                } else {
                    warn!(
                        "Got value '{value}' without key at position {pos}",
                        pos = parser.get_position()
                    );
                }
            }
            FXTToken::End => {
                // The game's files all end with an empty key.
                match cur_key {
                    Some(FXTToken::Key(key)) if !key.is_empty() => warn!(
                        "Got key without value at the end: {key}, position {pos}",
                        pos = parser.get_position()
                    ),
                    _ => {}
                }
                return Ok(ret);
            }
        }
    }
}

impl<T: Decoder + Iterator<Item = io::Result<char>>> Parser<T> {
    fn new(decoder: T) -> Self {
        Parser {
            state: State::NewToken,
            decoder,
        }
    }

    fn get_position(&self) -> usize {
        self.decoder.position()
    }

    fn parse_token(&mut self) -> Result<FXTToken, FXTError> {
        let mut internal = String::new();
        for c in self.decoder.by_ref() {
            let c = c?;
            match c {
                '[' => {
                    if self.state == State::ParsingValue {
                        internal.push(c);
                    } else {
                        // The French file has a stray bracket before a key.
                        self.state = State::ParsingKey;
                        internal.clear();
                    }
                }
                ']' => {
                    if self.state == State::ParsingKey {
                        self.state = State::ParsingValue;
                        return Ok(FXTToken::Key(internal));
                    } else {
                        internal.push(c);
                    }
                }
                // Values end with null byte
                '\u{0}' => {
                    if self.state != State::ParsingValue {
                        return Err(FXTError::UnexpectedNull(self.decoder.position()));
                    }
                    self.state = State::NewToken;
                    return Ok(FXTToken::Value(internal));
                }
                _ => {
                    internal.push(c);
                }
            }
        }
        Ok(FXTToken::End)
    }
}

#[cfg(test)]
mod tests {
    use env_logger::Env;

    use super::*;

    const CONST_STR: &str =
        "[1001]Hello, world!\u{0}[1002]Yes, it works!\u{0}[1003]One-word\u{0}[1004]tschüss\u{0}\
        [1005]Message with closing bracket] inside\u{0}\
        []\u{0}[]\u{0}";
    struct MockDecoder(usize);

    impl MockDecoder {
        fn new() -> MockDecoder {
            MockDecoder(0)
        }
    }

    impl Decoder for MockDecoder {
        fn position(&self) -> usize {
            self.0
        }
    }

    impl Iterator for MockDecoder {
        type Item = io::Result<char>;
        fn next(&mut self) -> Option<Self::Item> {
            let pos = self.0;
            self.0 += 1;
            CONST_STR.chars().nth(pos).map(Ok)
        }
    }

    #[test]
    fn mock_works() {
        let decoder = MockDecoder::new();
        let first_six: String = decoder.take(6).collect::<io::Result<_>>().unwrap();
        assert_eq!(first_six, "[1001]");
    }

    #[test]
    fn parsing_works() {
        env_logger::Builder::from_env(Env::default().default_filter_or("debug")).init();
        let decoder = MockDecoder::new();
        let map = parse_fxt_impl(decoder).unwrap();
        assert_eq!(map.get("1001").unwrap(), "Hello, world!");
        assert_eq!(map.get("1002").unwrap(), "Yes, it works!");
        assert_eq!(map.get("1003").unwrap(), "One-word");
        assert_eq!(map.get("1004").unwrap(), "tschüss");
        assert_eq!(
            map.get("1005").unwrap(),
            "Message with closing bracket] inside"
        );
    }

    /// Encodes text the way FXT files store it, the inverse of
    /// `FileDecoder::decode_byte`.
    fn encode(text: &str) -> Vec<u8> {
        text.bytes()
            .enumerate()
            .map(|(position, byte)| {
                let shift = if position <= 7 { 0x63 << position } else { 0 };
                ((u32::from(byte) + 1 + shift) % 256) as u8
            })
            .collect()
    }

    #[test]
    fn decoder_undoes_the_header_shift() {
        // 0x5b ('[') + 1 + 0x63, and 0x31 ('1') + 1 + (0x63 << 1), mod 256.
        let decoded: String = file_decoder::FileDecoder::from_reader(&[0xbf, 0xf8][..])
            .collect::<io::Result<_>>()
            .unwrap();
        assert_eq!(decoded, "[1");
    }

    #[test]
    fn decoder_shifts_later_bytes_by_one() {
        let mut bytes = encode("[1001]He");
        bytes.extend_from_slice(b"mmp");
        let decoded: String = file_decoder::FileDecoder::from_reader(&bytes[..])
            .collect::<io::Result<_>>()
            .unwrap();
        assert_eq!(decoded, "[1001]Hello");
    }

    #[test]
    fn decoder_reads_accented_letters() {
        // The first letter spans the end of the header shift.
        let bytes = encode("[1001]aéÄß s\u{9c}ur");
        let decoded: String = file_decoder::FileDecoder::from_reader(&bytes[..])
            .collect::<io::Result<_>>()
            .unwrap();
        assert_eq!(decoded, "[1001]aéÄß sœur");
    }

    #[test]
    fn parse_fxt_reader_reads_encoded_messages() {
        let map = parse_fxt_reader(&encode("[car0]Beast GTS\0[car1]Bug\0")[..]).unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map["car0"], "Beast GTS");
        assert_eq!(map["car1"], "Bug");
    }

    #[test]
    fn parse_fxt_reader_rejects_a_misplaced_null() {
        // Where a key should start, and in the middle of one.
        for (text, position) in [("\0[1]a\0", 1), ("[1]a\0[2\0", 8)] {
            assert!(matches!(
                parse_fxt_reader(&encode(text)[..]),
                Err(FXTError::UnexpectedNull(at)) if at == position
            ));
        }
    }
}
