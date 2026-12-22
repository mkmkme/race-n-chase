use std::iter;

use miniquad::RenderingBackend;
use race_n_chase::font::Font;

use crate::{
    color::Color,
    font_renderer::FontRenderer,
    geometry::{Point, Rect, Size},
    line::Lines,
    textured_quad::TexturedQuad,
};

/// Drawn over the scene to keep the text readable on any background.
const BACKDROP_COLOR: Color = Color::gray(0.0).with_alpha(0.7);
/// Distance of the text from the top left corner of the window.
const MARGIN: f32 = 10.0;
const COLUMN_GAP: f32 = 20.0;
/// How wide the key column is in the terminal.
const TERMINAL_COLUMN: usize = 13;

pub struct KeyHelp {
    keys: &'static str,
    action: &'static str,
}

impl KeyHelp {
    pub const fn new(keys: &'static str, action: &'static str) -> Self {
        Self { keys, action }
    }
}

/// Lists keys for `--help`, in groups with a title each.
pub fn terminal_text(groups: &[(&str, &[KeyHelp])]) -> String {
    groups
        .iter()
        .map(|(title, keys)| {
            let lines = keys
                .iter()
                .map(|KeyHelp { keys, action }| format!("  {keys:<TERMINAL_COLUMN$}{action}"));
            iter::once((*title).to_owned())
                .chain(lines)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Lists keys on top of the scene.
pub struct HelpOverlay {
    text: FontRenderer,
    visible: bool,
}

impl HelpOverlay {
    pub fn new(
        graphics: &mut dyn RenderingBackend,
        font: Font,
        groups: &[&'static [KeyHelp]],
    ) -> Self {
        let mut overlay = Self {
            text: FontRenderer::new(graphics, font, ""),
            visible: false,
        };
        overlay.set_keys(graphics, groups);
        overlay
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    pub fn set_keys(&mut self, graphics: &mut dyn RenderingBackend, groups: &[&'static [KeyHelp]]) {
        let line_height = self.text.line_height();
        // Lines go down from the top of the text, where y is zero.
        let lines = || {
            groups
                .iter()
                .copied()
                .flatten()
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
