use std::io::{self, Read};

use thiserror::Error;

/// How many bytes describe a sound in an SDT file.
const ENTRY_SIZE: usize = 12;

#[derive(Debug, Error)]
pub enum SoundError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("The table of sounds is {0} bytes, which is not a multiple of {ENTRY_SIZE}")]
    InvalidTableSize(usize),
    #[error("The samples of sound {0} are not in the file")]
    MissingSamples(usize),
}

pub struct Sound {
    /// In samples per second.
    pub sample_rate: u32,
    /// One channel. Each sample is an unsigned byte, except in LEVEL000.RAW, which has
    /// signed ones of two bytes. The files do not say so.
    pub samples: Vec<u8>,
}

/// Reads all sounds of an SDT file, which describes them, and of the RAW file with
/// the same name, which holds their samples.
pub fn parse_sounds(
    mut table: impl Read,
    mut samples: impl Read,
) -> Result<Vec<Sound>, SoundError> {
    let mut entries = Vec::new();
    table.read_to_end(&mut entries)?;
    let (entries, []) = entries.as_chunks::<ENTRY_SIZE>() else {
        return Err(SoundError::InvalidTableSize(entries.len()));
    };
    let mut all_samples = Vec::new();
    samples.read_to_end(&mut all_samples)?;

    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let [start, size, sample_rate] =
                [0, 4, 8].map(|field| u32::from_le_bytes([0, 1, 2, 3].map(|b| entry[field + b])));
            let samples = all_samples
                .get(start as usize..)
                .and_then(|samples| samples.get(..size as usize))
                .ok_or(SoundError::MissingSamples(index))?;
            Ok(Sound {
                sample_rate,
                samples: samples.to_vec(),
            })
        })
        .collect()
}
