/// A linear RGBA colour with components from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Color {
    pub const BLACK: Self = Self::gray(0.0);
    pub const WHITE: Self = Self::gray(1.0);
    /// OpenGTA's colour for the edges of a sprite.
    pub const TEXTURE_BORDER: Self = Self::from_rgb8(202, 31, 123);
    /// OpenGTA sets no colour for bounding boxes, so they keep GL's current
    /// colour, which the texture border resets to white after every use.
    pub const BOUNDING_BOX: Self = Self::WHITE;

    /// An opaque gray of the given brightness.
    pub const fn gray(level: f32) -> Self {
        Self {
            red: level,
            green: level,
            blue: level,
            alpha: 1.0,
        }
    }

    /// An opaque colour from 8-bit components.
    pub const fn from_rgb8(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red: red as f32 / 255.0,
            green: green as f32 / 255.0,
            blue: blue as f32 / 255.0,
            alpha: 1.0,
        }
    }

    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.red, self.green, self.blue, self.alpha]
    }
}
