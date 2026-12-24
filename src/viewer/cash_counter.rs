use std::iter;

use miniquad::RenderingBackend;

use super::digits::{Digit, Digits};
use crate::{
    geometry::{Rect, Size},
    textured_quad::TexturedQuad,
};

/// How many digits a wheel rolls on per second: one in 8 of the 25 game cycles in a
/// second, as measured in a video of the original game.
const SPEED: f32 = 25.0 / 8.0;

/// Shows the cash on a wheel for each digit. The wheels only roll forwards, each on
/// its own.
pub struct CashCounter {
    /// The digit that each wheel shows, from the last one to the first. In between, it
    /// shows a part of the next one too.
    wheels: Vec<f32>,
}

impl Default for CashCounter {
    fn default() -> Self {
        Self { wheels: vec![0.0] }
    }
}

impl CashCounter {
    /// Roll towards `cash` for some seconds. Returns whether there is more to roll.
    pub fn advance(&mut self, cash: u32, seconds: f32) -> bool {
        let mut is_rolling = false;
        let numbers = iter::successors(Some(cash), |&number| (number >= 10).then_some(number / 10));
        for (index, number) in numbers.enumerate() {
            let digit = (number % 10) as f32;
            if index == self.wheels.len() {
                self.wheels.push(0.0);
            }
            let wheel = &mut self.wheels[index];
            let step = seconds * SPEED;
            if step < (digit - *wheel).rem_euclid(10.0) {
                *wheel = (*wheel + step) % 10.0;
                is_rolling = true;
            } else {
                *wheel = digit;
            }
        }
        is_rolling
    }

    /// Draw the wheels in the top right corner, without zeros in front.
    pub fn draw(
        &self,
        graphics: &mut dyn RenderingBackend,
        quad: &TexturedQuad,
        digits: &Digits,
        viewport: Size,
    ) {
        let first = self.wheels.iter().rposition(|wheel| *wheel >= 1.0);
        let mut right = viewport.width;
        for (index, wheel) in self.wheels.iter().enumerate() {
            let shown = *wheel as usize;
            let Some(Digit { texture, size }) = digits.get(shown) else {
                continue;
            };
            right -= size.width;
            let bottom = viewport.height - size.height;
            // Whole pixels keep the digits sharp.
            let rolled = (wheel.fract() * size.height).round();
            let left_over = size.height - rolled;
            if index <= first.unwrap_or(0) {
                let rect = Rect::new(right, bottom, size.width, left_over);
                let part = Rect::new(0.0, 0.0, 1.0, left_over / size.height);
                quad.draw_part(graphics, *texture, viewport, rect, part);
            }
            if let Some(next) = digits.get((shown + 1) % 10) {
                let rect = Rect::new(right, bottom + left_over, size.width, rolled);
                let part = Rect::new(0.0, left_over / size.height, 1.0, rolled / size.height);
                quad.draw_part(graphics, next.texture, viewport, rect, part);
            }
        }
    }
}
