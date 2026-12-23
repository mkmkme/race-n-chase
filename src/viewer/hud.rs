use glam::Vec3;
use miniquad::RenderingBackend;
use race_n_chase::{
    font::Font,
    map::{Map, MAP_SIDE},
};

use super::keys::KEYS;
use crate::{
    font_renderer::FontRenderer,
    geometry::{Point, Size},
    help::HelpOverlay,
    line::Lines,
    messages::Messages,
    textured_quad::TexturedQuad,
    window::text_viewport,
};

/// Where OpenGTA draws the two texts.
const DISTRICT_POSITION: Point = Point::new(10.0, 10.0);
const FRAME_RATE_POSITION: Point = Point::new(5.0, 50.0);
/// Seconds between updates of the frame rate, as in OpenGTA.
const FRAME_RATE_INTERVAL: f64 = 2.0;

/// The text in front of the city.
pub struct Hud {
    quad: TexturedQuad,
    messages: Messages,
    district: String,
    district_label: FontRenderer,
    frame_counter: FrameCounter,
    frame_rate_label: FontRenderer,
    help: HelpOverlay,
}

impl Hud {
    /// `now` is in seconds.
    pub fn new(
        graphics: &mut dyn RenderingBackend,
        font: Font,
        help_font: Font,
        messages: Messages,
        now: f64,
    ) -> Self {
        Self {
            quad: TexturedQuad::new(graphics),
            messages,
            district: String::new(),
            district_label: FontRenderer::new(graphics, font.clone(), ""),
            frame_counter: FrameCounter::new(now),
            frame_rate_label: FontRenderer::new(graphics, font, ""),
            help: HelpOverlay::new(graphics, help_font, &[KEYS]),
        }
    }

    /// The name of the district at the last position that was drawn.
    pub fn district(&self) -> &str {
        &self.district
    }

    pub fn toggle_help(&mut self) {
        self.help.toggle();
    }

    /// Leave out the time until `now`, in which nothing moved, from the frame rate.
    /// Few frames are drawn then. `now` is in seconds.
    pub fn resume(&mut self, now: f64) {
        self.frame_counter = FrameCounter::new(now);
    }

    /// Draw a frame for a camera at `position`. `now` is in seconds.
    pub fn draw(
        &mut self,
        graphics: &mut dyn RenderingBackend,
        lines: &Lines,
        viewport: Size,
        map: &Map,
        position: Vec3,
        now: f64,
    ) {
        let district = district_name(map, &self.messages, position);
        if district != self.district {
            self.district_label.set_text(graphics, &district);
            self.district = district;
        }
        if let Some(rate) = self.frame_counter.count(now) {
            self.frame_rate_label
                .set_text(graphics, &format!("{rate:.0} fps"));
        }
        let viewport = text_viewport(viewport);
        // The help reaches down to where the labels are.
        if !self.help.is_visible() {
            for (label, position) in [
                (&self.district_label, DISTRICT_POSITION),
                (&self.frame_rate_label, FRAME_RATE_POSITION),
            ] {
                label.draw(graphics, &self.quad, viewport, position);
            }
        }
        self.help.draw(graphics, &self.quad, lines, viewport);
    }

    pub fn delete(&self, graphics: &mut dyn RenderingBackend) {
        self.help.delete(graphics);
        self.frame_rate_label.delete(graphics);
        self.district_label.delete(graphics);
        self.quad.delete(graphics);
    }
}

/// Such as "North Brix". Outside of the map, the closest district counts.
fn district_name(map: &Map, messages: &Messages, position: Vec3) -> String {
    let [x, y] =
        [position.x, position.z].map(|position| position.clamp(0.0, (MAP_SIDE - 1) as f32) as u8);
    let Some(sector) = map.sector_at(x, y) else {
        return String::new();
    };
    let part = messages.get(sector.part_key(x, y));
    let name = messages.get(&format!("{:03}area{:03}", map.style_number, sector.sample));
    format!("{part} {name}")
}

struct FrameCounter {
    frames: u32,
    since: f64,
}

impl FrameCounter {
    fn new(now: f64) -> Self {
        Self {
            frames: 0,
            since: now,
        }
    }

    /// Count a frame. Every now and then, returns how many there were per
    /// second.
    fn count(&mut self, now: f64) -> Option<f64> {
        self.frames += 1;
        let elapsed = now - self.since;
        if elapsed < FRAME_RATE_INTERVAL {
            return None;
        }
        let rate = f64::from(self.frames) / elapsed;
        *self = Self::new(now);
        Some(rate)
    }
}
