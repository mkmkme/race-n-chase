use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
};

use main_error::MainResult;
use race_n_chase::sound::{parse_sounds, Sound};

use crate::assets::Assets;

/// The only file whose samples take two bytes.
const TWO_BYTE_SAMPLES_FILE: &str = "AUDIO/LEVEL000";

/// List the sounds of the SDT and the RAW file with this name, and export them to
/// WAV files in `directory` if there is one.
pub fn run(name: &str, directory: Option<&Path>) -> MainResult {
    let mut assets = Assets::new()?;
    let table = assets.open(&format!("{name}.SDT"))?;
    let samples = assets.open(&format!("{name}.RAW"))?;
    let sounds = parse_sounds(table, samples)?;
    let sample_size = if name.eq_ignore_ascii_case(TWO_BYTE_SAMPLES_FILE) {
        2
    } else {
        1
    };

    if let Some(directory) = directory {
        fs::create_dir_all(directory)?;
    }
    let mut out = io::stdout().lock();
    writeln!(out, "sound  seconds  samples per second")?;
    for (index, sound) in sounds.iter().enumerate() {
        let rate = sound.sample_rate;
        let seconds = sound.samples.len() as f64 / f64::from(sample_size) / f64::from(rate);
        writeln!(out, "{index:>5}  {seconds:>7.2}  {rate:>18}")?;
        if let Some(directory) = directory {
            write_wav(
                &directory.join(format!("{index:03}.wav")),
                sound,
                sample_size,
            )?;
        }
    }
    Ok(())
}

fn write_wav(path: &Path, sound: &Sound, sample_size: u16) -> io::Result<()> {
    const HEADER_SIZE: u32 = 44;
    const FORMAT_SIZE: u32 = 16;
    let size = sound.samples.len() as u32;
    // Chunks have an even size, or a byte more.
    let padding = size % 2;
    let mut output = BufWriter::new(File::create(path)?);

    output.write_all(b"RIFF")?;
    // What follows this field.
    output.write_all(&(HEADER_SIZE - 8 + size + padding).to_le_bytes())?;
    output.write_all(b"WAVEfmt ")?;
    output.write_all(&FORMAT_SIZE.to_le_bytes())?;
    for field in [1u16, 1] {
        // PCM, channels.
        output.write_all(&field.to_le_bytes())?;
    }
    for field in [
        sound.sample_rate,
        sound.sample_rate * u32::from(sample_size), // bytes per second
    ] {
        output.write_all(&field.to_le_bytes())?;
    }
    for field in [sample_size, sample_size * 8] {
        // Bytes per frame, bits per sample.
        output.write_all(&field.to_le_bytes())?;
    }
    output.write_all(b"data")?;
    output.write_all(&size.to_le_bytes())?;
    output.write_all(&sound.samples)?;
    if padding != 0 {
        output.write_all(&[0])?;
    }
    output.flush()
}
