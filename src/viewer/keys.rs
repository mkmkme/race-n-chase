use crate::help::{terminal_text, KeyHelp};

pub const KEYS: &[KeyHelp] = &[
    KeyHelp::new("Arrows", "move by a block"),
    KeyHelp::new("= -", "go up / down"),
    KeyHelp::new("z", "look straight down"),
    KeyHelp::new("t", "look at the whole city from above"),
    KeyHelp::new("x", "look around with the mouse"),
    KeyHelp::new("w s", "fly forwards / backwards (after x)"),
    KeyHelp::new("r", "circle around (after x)"),
    KeyHelp::new("g", "stay on the ground (after x)"),
    KeyHelp::new("F2", "toggle the bounding boxes"),
    KeyHelp::new("F3", "toggle the sprite borders"),
    KeyHelp::new("F5", "toggle the directions of the roads"),
    KeyHelp::new("F9 F10", "toggle the tiles / edges of the blocks"),
    KeyHelp::new("p", "print the position in the terminal"),
    KeyHelp::new("?", "show or hide the keys in the window"),
    KeyHelp::new("Esc", "quit"),
];

/// The keys, for `--help`.
pub fn keys_help() -> String {
    terminal_text(&[("Keys:", KEYS)])
}
