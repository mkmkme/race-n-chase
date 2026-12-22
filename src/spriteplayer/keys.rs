use crate::help::{terminal_text, KeyHelp};

pub const COMMON_KEYS: &[KeyHelp] = &[
    KeyHelp::new("= -", "zoom in / out"),
    KeyHelp::new("Tab", "switch between a white and a black background"),
    KeyHelp::new("F2", "toggle the bounding box"),
    KeyHelp::new("F3", "toggle the sprite border"),
    KeyHelp::new("F8", "toggle car mode"),
    KeyHelp::new("?", "show or hide the keys in the window"),
    KeyHelp::new("Esc", "quit"),
];

pub const SPRITE_KEYS: &[KeyHelp] = &[
    KeyHelp::new(", .", "previous / next frame"),
    KeyHelp::new("n m", "previous / next sprite type"),
    KeyHelp::new("F5", "start the animation at the current frame"),
    KeyHelp::new("F6", "end the animation at the current frame"),
    KeyHelp::new("F7", "play or stop the animation"),
];

pub const CAR_KEYS: &[KeyHelp] = &[
    KeyHelp::new(", .", "previous / next model"),
    KeyHelp::new("Shift , .", "previous / next model that exists"),
    KeyHelp::new("n m", "previous / next remap"),
    KeyHelp::new("k l", "previous / next delta (damage, doors, siren)"),
    KeyHelp::new("Space", "keep the current delta visible, or release it"),
    KeyHelp::new("1 2 3 4", "open or close a door (if it exists)"),
    KeyHelp::new("s", "toggle the siren (if it exists)"),
];

/// The keys of every mode, for `--help`.
pub fn keys_help() -> String {
    terminal_text(&[
        ("Keys:", COMMON_KEYS),
        ("Outside car mode:", SPRITE_KEYS),
        ("In car mode:", CAR_KEYS),
    ])
}
