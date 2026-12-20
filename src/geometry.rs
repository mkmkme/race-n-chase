/// A position in window points, measured from the bottom-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A width and height in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A rectangle in window points, measured from the bottom-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// A rectangle of `size` centered in `area`.
    pub fn centered(size: Size, area: Size) -> Self {
        Self::new(
            (area.width - size.width) / 2.0,
            (area.height - size.height) / 2.0,
            size.width,
            size.height,
        )
    }

    /// The rectangle in clip space, as origin and extent, for a viewport of
    /// the given size.
    pub fn to_clip_space(self, viewport: Size) -> [f32; 4] {
        [
            2.0 * self.x / viewport.width - 1.0,
            2.0 * self.y / viewport.height - 1.0,
            2.0 * self.width / viewport.width,
            2.0 * self.height / viewport.height,
        ]
    }
}
