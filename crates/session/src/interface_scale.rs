use std::ops::Mul;

use layout::Pixels;

use crate::{Session, WindowSize};

const WHOLE_PERCENT: f32 = 100.0;
const SMALLEST_WINDOW_FOR_WHOLE_SCALE: WindowSize = WindowSize {
    width: Pixels(420.0),
    height: Pixels(240.0),
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterfaceScale(pub f32);

impl InterfaceScale {
    pub const WHOLE: InterfaceScale = InterfaceScale(WHOLE_PERCENT);

    pub fn factor(self) -> f32 {
        self.0 / WHOLE_PERCENT
    }

    fn that_fits_in(self, window_size: WindowSize) -> InterfaceScale {
        let share_of_width = window_size.width / SMALLEST_WINDOW_FOR_WHOLE_SCALE.width;
        let share_of_height = window_size.height / SMALLEST_WINDOW_FOR_WHOLE_SCALE.height;
        let largest = share_of_width.min(share_of_height).max(1.0) * WHOLE_PERCENT;
        InterfaceScale(self.0.min(largest))
    }
}

impl Mul<InterfaceScale> for Pixels {
    type Output = Pixels;

    fn mul(self, scale: InterfaceScale) -> Pixels {
        self * scale.factor()
    }
}

impl Session {
    pub(crate) fn shown_interface_scale(&self) -> InterfaceScale {
        let chosen = self.config.settings().interface_scale;
        self.window_size
            .map_or(chosen, |window_size| chosen.that_fits_in(window_size))
    }

    pub(crate) fn fit_boxes(&mut self) {
        let interface_scale = self.shown_interface_scale();
        if let Some(window_size) = self.window_size {
            self.boxes.fit_into(window_size.height, interface_scale);
        }
    }
}

#[cfg(test)]
mod tests;
