use std::iter;

use miniquad::RenderingBackend;
use race_n_chase::font::Font;

use super::line::Lines;
use crate::{
    color::Color,
    font_renderer::FontRenderer,
    geometry::{Point, Rect, Size},
    textured_quad::TexturedQuad,
};

/// Drawn over the scene to keep the text readable on any background.
const BACKDROP_COLOR: Color = Color::gray(0.0).with_alpha(0.7);
/// Distance of the text from the top left corner of the window.
const MARGIN: f32 = 10.0;
const COLUMN_GAP: f32 = 20.0;
/// How wide the key column is in the terminal.
const TERMINAL_COLUMN: usize = 13;

struct KeyHelp {
    keys: &'static str,
    action: &'static str,
}

impl KeyHelp {
    const fn new(keys: &'static str, action: &'static str) -> Self {
        Self { keys, action }
    }
}

const COMMON_KEYS: &[KeyHelp] = &[
    KeyHelp::new("= -", "zoom in / out"),
    KeyHelp::new("Tab", "switch between a white and a black background"),
    KeyHelp::new("F2", "toggle the bounding box"),
    KeyHelp::new("F3", "toggle the sprite border"),
    KeyHelp::new("F8", "toggle car mode"),
    KeyHelp::new("?", "show or hide the keys in the window"),
    KeyHelp::new("Esc", "quit"),
];

const SPRITE_KEYS: &[KeyHelp] = &[
    KeyHelp::new(", .", "previous / next frame"),
    KeyHelp::new("n m", "previous / next sprite type"),
    KeyHelp::new("F5", "start the animation at the current frame"),
    KeyHelp::new("F6", "end the animation at the current frame"),
    KeyHelp::new("F7", "play or stop the animation"),
];

const CAR_KEYS: &[KeyHelp] = &[
    KeyHelp::new(", .", "previous / next model"),
    KeyHelp::new("Shift , .", "previous / next model that exists"),
    KeyHelp::new("n m", "previous / next remap"),
    KeyHelp::new("k l", "previous / next delta (damage, doors, siren)"),
    KeyHelp::new("Space", "keep the current delta visible, or release it"),
    KeyHelp::new("1 2 3 4", "open or close a door (if it exists)"),
    KeyHelp::new("s", "toggle the siren (if it exists)"),
];

/// The keys of every mode, for `--help`.
pub fn terminal_text() -> String {
    [
        ("Keys:", COMMON_KEYS),
        ("Outside car mode:", SPRITE_KEYS),
        ("In car mode:", CAR_KEYS),
    ]
    .map(|(title, keys)| {
        let lines = keys
            .iter()
            .map(|KeyHelp { keys, action }| format!("  {keys:<TERMINAL_COLUMN$}{action}"));
        iter::once(title.to_owned())
            .chain(lines)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .join("\n\n")
}

/// Lists the keys of the current mode on top of the scene.
pub struct HelpOverlay {
    text: FontRenderer,
    visible: bool,
}

impl HelpOverlay {
    pub fn new(graphics: &mut dyn RenderingBackend, font: Font) -> Self {
        let mut overlay = Self {
            text: FontRenderer::new(graphics, font, ""),
            visible: false,
        };
        overlay.set_car_mode(graphics, false);
        overlay
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    pub fn set_car_mode(&mut self, graphics: &mut dyn RenderingBackend, car_mode: bool) {
        let mode_keys = if car_mode { CAR_KEYS } else { SPRITE_KEYS };
        let line_height = self.text.line_height();
        // Lines go down from the top of the text, where y is zero.
        let lines = || {
            COMMON_KEYS
                .iter()
                .chain(mode_keys)
                .zip(1u8..)
                .map(|(help, line)| (help, -f32::from(line) * line_height))
        };

        self.text.clear();
        let mut keys_width = 0.0f32;
        for (help, y) in lines() {
            let end = self.text.add_text(graphics, help.keys, Point::new(0.0, y));
            keys_width = keys_width.max(end);
        }
        for (help, y) in lines() {
            let position = Point::new(keys_width + COLUMN_GAP, y);
            self.text.add_text(graphics, help.action, position);
        }
    }

    /// Dims everything drawn so far and draws the text over it.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        quad: &TexturedQuad,
        lines: &Lines,
        viewport: Size,
    ) {
        if !self.visible {
            return;
        }
        let window = Rect::new(0.0, 0.0, viewport.width, viewport.height);
        lines.fill_rect(graphics, viewport, window, BACKDROP_COLOR);
        let top_left = Point::new(MARGIN, viewport.height - MARGIN);
        self.text.draw(graphics, quad, viewport, top_left);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.text.delete(graphics);
    }
}
