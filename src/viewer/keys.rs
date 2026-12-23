use crate::help::{terminal_text, KeyHelp};

pub const KEYS: &[KeyHelp] = &[
    KeyHelp::new("Arrows", "move by a block"),
    KeyHelp::new("= -", "go up / down"),
    KeyHelp::new("t", "look at the whole city from above"),
    KeyHelp::new("z", "look straight down"),
    KeyHelp::new("x", "look around with the mouse"),
    KeyHelp::new("w s", "fly forwards / backwards (after x)"),
    KeyHelp::new("r", "circle around (after x)"),
    KeyHelp::new("g", "stay on the ground (after x)"),
    KeyHelp::new("F2", "toggle the bounding boxes"),
    KeyHelp::new("F3", "toggle the sprite borders"),
    KeyHelp::new("F4", "place or remove a pedestrian"),
    KeyHelp::new("i k", "walk forwards / backwards"),
    KeyHelp::new("j l", "turn left / right"),
    KeyHelp::new("Shift", "run or walk"),
    KeyHelp::new("0-4", "choose a weapon (0: none)"),
    KeyHelp::new("Ctrl", "shoot, or punch without a weapon"),
    KeyHelp::new("F5", "toggle the directions of the roads"),
    KeyHelp::new("F6", "show or hide the map (click to go there)"),
    KeyHelp::new("F7", "set off an explosion (after F4)"),
    KeyHelp::new("F8", "add somebody who stands around (after F4)"),
    KeyHelp::new("F9", "toggle the tiles"),
    KeyHelp::new("F10", "toggle the edges of the blocks"),
    KeyHelp::new("p", "print the position in the terminal"),
    KeyHelp::new("?", "show or hide the keys in the window"),
    KeyHelp::new("Esc", "quit"),
];

/// The keys, for `--help`.
pub fn keys_help() -> String {
    terminal_text(&[("Keys:", KEYS)])
}
