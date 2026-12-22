use crate::help::{terminal_text, KeyHelp};

pub const KEYS: &[KeyHelp] = &[
    KeyHelp::new("Arrows", "move by a block"),
    KeyHelp::new("= -", "go up / down"),
    KeyHelp::new("t", "look at the whole city from above"),
    KeyHelp::new("z x", "look straight down / around with the mouse"),
    KeyHelp::new("w s", "fly forwards / backwards (after x)"),
    KeyHelp::new("r g", "circle around / stay on the ground (after x)"),
    KeyHelp::new("F2 F3", "toggle the bounding boxes / sprite borders"),
    KeyHelp::new("F4", "place or remove a pedestrian"),
    KeyHelp::new("i k j l", "walk forwards / backwards, turn left / right"),
    KeyHelp::new("Shift 0-4", "run or walk / choose a weapon (0: none)"),
    KeyHelp::new("F5", "toggle the directions of the roads"),
    KeyHelp::new("F6", "show or hide the map (click to go there)"),
    KeyHelp::new("F9 F10", "toggle the tiles / edges of the blocks"),
    KeyHelp::new("p", "print the position in the terminal"),
    KeyHelp::new("? Esc", "show or hide the keys in the window / quit"),
];

/// The keys, for `--help`.
pub fn keys_help() -> String {
    terminal_text(&[("Keys:", KEYS)])
}
