use main_error::MainError;
use race_n_chase::{
    font::{Font, FontParser},
    map::{parse_map, Map},
    mission::parse_start,
    sound::parse_sounds,
    style::parse_style,
};

use super::{
    blood,
    city_mesh::{self, Piece},
    explosion, fire, flame, pedestrian,
    placed_objects::PlacedObjects,
    rocket,
    score::WantedSprites,
    sounds::EffectClips,
    sprite_painter::SpriteSet,
    tile_animations::TileAnimations,
    tile_atlas::TileAtlas,
};
use crate::{assets::Assets, messages::Messages};

const MISSIONS_FILENAME: &str = "MISSION.INI";

/// What the viewer needs from the game's files to show a city.
pub struct CityAssets {
    pub map: Map,
    /// The column of the map where the original game starts.
    pub start: [u8; 2],
    pub atlas: TileAtlas,
    pub animations: TileAnimations,
    pub pieces: Vec<Piece>,
    pub placed_objects: PlacedObjects,
    pub pedestrian_sprites: SpriteSet,
    pub blood_sprites: SpriteSet,
    pub explosion_sprites: SpriteSet,
    pub rocket_sprites: SpriteSet,
    pub flame_sprites: SpriteSet,
    pub fire_sprites: SpriteSet,
    pub wanted_sprites: WantedSprites,
    pub font: Font,
    /// Half as high as `font`.
    pub small_font: Font,
    /// Only the digits, for what something brings.
    pub cash_font: Font,
    /// Only the digits, for all the cash.
    pub score_font: Font,
    pub messages: Messages,
    pub effect_clips: EffectClips,
}

impl CityAssets {
    /// The style is large and only needed to build the rest, so it is not kept.
    pub fn load(city: &str) -> Result<Self, MainError> {
        let mut assets = Assets::new()?;
        let map_filename = format!("{city}.CMP");
        info!("loading map: {map_filename}");
        let map = parse_map(assets.open(&map_filename)?)?;
        let start = parse_start(assets.open(MISSIONS_FILENAME)?, &map_filename)?;
        let style_filename = format!("STYLE{:03}.G24", map.style_number);
        info!("loading style: {style_filename}");
        let style = parse_style(assets.open(&style_filename)?)?;
        // The styles and the sounds of a city have the same number.
        let sounds_name = format!("AUDIO/LEVEL{:03}", map.style_number);
        info!("loading sounds: {sounds_name}");
        let sounds = parse_sounds(
            assets.open(&format!("{sounds_name}.SDT"))?,
            assets.open(&format!("{sounds_name}.RAW"))?,
        )?;
        let atlas = TileAtlas::new(&style)?;
        let messages = Messages::load(&mut assets)?;
        let mut load_font = |filename| -> Result<Font, MainError> {
            let mut parser = FontParser::from_reader(assets.open(filename)?);
            Ok(Font::new(&mut parser)?)
        };
        Ok(Self {
            animations: TileAnimations::new(&map, &style, &atlas)?,
            pieces: city_mesh::build(&map, &atlas)?,
            placed_objects: PlacedObjects::new(&map, &style)?,
            pedestrian_sprites: pedestrian::load_sprites(&style)?,
            blood_sprites: blood::load_sprites(&style)?,
            explosion_sprites: explosion::load_sprites(&style)?,
            rocket_sprites: rocket::load_sprites(&style)?,
            flame_sprites: flame::load_sprites(&style)?,
            fire_sprites: fire::load_sprites(&style)?,
            wanted_sprites: WantedSprites::new(&style)?,
            messages,
            effect_clips: EffectClips::new(&sounds)?,
            font: load_font("F_MTEXT.FON")?,
            small_font: load_font("F_MMISS.FON")?,
            cash_font: load_font("EXPSCOR2.FON")?,
            score_font: load_font("SCORE2.FON")?,
            map,
            start,
            atlas,
        })
    }
}
