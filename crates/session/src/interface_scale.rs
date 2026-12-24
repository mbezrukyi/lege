use std::ops::Mul;

use layout::Pixels;

use crate::Session;

const WHOLE_PERCENT: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterfaceScale(pub f32);

impl InterfaceScale {
    pub const WHOLE: InterfaceScale = InterfaceScale(WHOLE_PERCENT);

    pub fn factor(self) -> f32 {
        self.0 / WHOLE_PERCENT
    }
}

impl Mul<InterfaceScale> for Pixels {
    type Output = Pixels;

    fn mul(self, scale: InterfaceScale) -> Pixels {
        self * scale.factor()
    }
}

impl Session {
    pub(crate) fn fit_boxes(&mut self) {
        let interface_scale = self.config.settings().interface_scale;
        if let Some(window_size) = self.window_size {
            self.boxes.fit_into(window_size.height, interface_scale);
        }
    }
}

#[cfg(test)]
mod tests;
