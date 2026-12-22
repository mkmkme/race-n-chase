use std::io::{self, Write};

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
        let mut messages: Vec<_> = map.into_iter().collect();
        messages.sort();
        let mut out = io::stdout().lock();
        for (key, value) in messages {
            writeln!(out, "{} = {value:?}", key.escape_debug())?;
        }
    }
    Ok(())
}
