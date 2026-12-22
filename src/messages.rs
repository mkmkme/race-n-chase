use std::collections::HashMap;

use race_n_chase::fxt::{parse_fxt_reader, FXTError};

use crate::assets::Assets;

const FILENAME: &str = "ENGLISH.FXT";

/// The game's texts.
pub struct Messages(HashMap<String, String>);

impl Messages {
    pub fn load(assets: &mut Assets) -> Result<Self, FXTError> {
        info!("loading message db from {FILENAME}");
        info!("Trying to load file {FILENAME}");
        Ok(Self(parse_fxt_reader(assets.open(FILENAME)?)?))
    }

    /// The text with a key, or "ERROR" as in OpenGTA if there is none.
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or_else(
            || {
                // OpenGTA also logs the whole message table.
                error!("string lookup failed for key: {key}");
                "ERROR"
            },
            String::as_str,
        )
    }
}
