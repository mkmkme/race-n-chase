use main_error::MainResult;
use race_n_chase::g24parser::G24Parser;

use crate::assets::Assets;

pub fn run(filename: &str) -> MainResult {
    let mut parser = G24Parser::from_reader(Assets::new()?.open(filename)?);
    let header = parser.parse_header()?;
    println!("{header}");
    Ok(())
}
