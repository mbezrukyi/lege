use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct Pixels(pub f32);

impl Pixels {
    pub const ZERO: Pixels = Pixels(0.0);

    pub fn min(self, other: Pixels) -> Pixels {
        Pixels(self.0.min(other.0))
    }

    pub fn max(self, other: Pixels) -> Pixels {
        Pixels(self.0.max(other.0))
    }
}

impl Add for Pixels {
    type Output = Pixels;

    fn add(self, other: Pixels) -> Pixels {
        Pixels(self.0 + other.0)
    }
}

impl AddAssign for Pixels {
    fn add_assign(&mut self, other: Pixels) {
        self.0 += other.0;
    }
}

impl Sub for Pixels {
    type Output = Pixels;

    fn sub(self, other: Pixels) -> Pixels {
        Pixels(self.0 - other.0)
    }
}

impl Neg for Pixels {
    type Output = Pixels;

    fn neg(self) -> Pixels {
        Pixels(-self.0)
    }
}

impl Mul<f32> for Pixels {
    type Output = Pixels;

    fn mul(self, factor: f32) -> Pixels {
        Pixels(self.0 * factor)
    }
}

impl Div<f32> for Pixels {
    type Output = Pixels;

    fn div(self, divisor: f32) -> Pixels {
        Pixels(self.0 / divisor)
    }
}

impl Div for Pixels {
    type Output = f32;

    fn div(self, other: Pixels) -> f32 {
        self.0 / other.0
    }
}
