use std::io::{self, BufRead, BufReader, Read};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum MissionError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("no mission starts in {0}")]
    NoStart(String),
    #[error("invalid position: {0}")]
    InvalidPosition(String),
}

/// Reads a MISSION.INI up to where the player starts in the first mission on a map.
/// Returns that column of the map, counted from the west and from the north.
///
/// Each mission starts with a line like `[1]`. The next one that is not empty names
/// it and its map: `Easy Liberty City NEW, 22, nyc.cmp, 0,`. Then come its objects,
/// such as `294 1 (105,119,4) PLAYER 293 256`.
pub fn parse_start(reader: impl Read, map_filename: &str) -> Result<[u8; 2], MissionError> {
    let mut is_title_next = false;
    let mut is_on_map = false;
    for line in BufReader::new(reader).lines() {
        let line = line?;
        let line = line.trim();
        if line.starts_with('[') {
            is_title_next = true;
        } else if is_title_next && !line.is_empty() {
            is_title_next = false;
            is_on_map = line
                .split(',')
                .nth(2)
                .is_some_and(|map| map.trim().eq_ignore_ascii_case(map_filename));
        } else if is_on_map {
            if let Some(position) = player_position(line) {
                return parse_column(position)
                    .ok_or_else(|| MissionError::InvalidPosition(position.to_owned()));
            }
        }
    }
    Err(MissionError::NoStart(map_filename.to_owned()))
}

/// The word before `PLAYER`, if the line has it.
fn player_position(line: &str) -> Option<&str> {
    let words = line.split_whitespace();
    words
        .clone()
        .zip(words.skip(1))
        .find_map(|(position, kind)| (kind == "PLAYER").then_some(position))
}

/// The first two numbers of a position like `(105,119,4)`.
fn parse_column(position: &str) -> Option<[u8; 2]> {
    let mut numbers = position.strip_prefix('(')?.split(',');
    let mut next = || numbers.next()?.parse().ok();
    Some([next()?, next()?])
}
