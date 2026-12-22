use std::io;

use main_error::MainError;
use race_n_chase::{
    font::{Font, FontParser},
    style::{parse_style, SpriteType, Style},
};

use crate::{assets::Assets, messages::Messages};

/// What the spriteplayer needs from the game's files.
pub struct SpriteAssets {
    /// Has at least one pedestrian sprite, which is what is shown first.
    pub style: Style,
    pub font: Font,
    pub messages: Messages,
}

impl SpriteAssets {
    pub fn load(style_filename: &str) -> Result<Self, MainError> {
        let mut assets = Assets::new()?;
        info!("loading style from {style_filename}");
        let style = parse_style(assets.open(style_filename)?)?;
        if style.sprite_numbers.count_by_type(SpriteType::Ped) == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{style_filename} contains no pedestrian sprites"),
            )
            .into());
        }
        Ok(Self {
            style,
            messages: Messages::load(&mut assets)?,
            font: Font::new(&mut FontParser::from_reader(assets.open("F_MTEXT.FON")?))?,
        })
    }
}
