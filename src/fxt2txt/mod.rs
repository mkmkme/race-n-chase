use main_error::MainResult;
use race_n_chase::fxt::parse_fxt_reader;
use thiserror::Error;

use crate::assets::Assets;

#[derive(Debug, Error)]
#[error("Key {0:?} not found in FXT file")]
struct KeyNotFound(String);

pub fn run(filename: &str, key: Option<&str>) -> MainResult {
    let map = parse_fxt_reader(Assets::new()?.open(filename)?)?;
    if let Some(key) = key {
        let value = map.get(key).ok_or_else(|| KeyNotFound(key.to_string()))?;
        println!("{key} = {value:?}");
    } else {
        println!("{map:?}");
    }
    Ok(())
}
