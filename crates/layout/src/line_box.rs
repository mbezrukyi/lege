use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Strut {
    pub(crate) above_baseline: Pixels,
    pub(crate) below_baseline: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum VerticalPlace {
    Raised(Pixels),
    LineTop,
    LineBottom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineBox {
    pub(crate) above_baseline: Pixels,
    pub(crate) below_baseline: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacedPicture {
    pub(crate) height: Pixels,
    pub(crate) place: VerticalPlace,
}

impl Strut {
    pub(crate) fn line_height(self) -> Pixels {
        self.above_baseline + self.below_baseline
    }
}

impl LineBox {
    pub(crate) fn of(strut: Strut) -> LineBox {
        LineBox {
            above_baseline: strut.above_baseline,
            below_baseline: strut.below_baseline,
        }
    }

    pub(crate) fn height(self) -> Pixels {
        self.above_baseline + self.below_baseline
    }

    pub(crate) fn hold_letters(&mut self, strut: Strut) {
        self.above_baseline = self.above_baseline.max(strut.above_baseline);
        self.below_baseline = self.below_baseline.max(strut.below_baseline);
    }

    pub(crate) fn hold_pictures(&mut self, pictures: &[PlacedPicture]) {
        for picture in pictures {
            if let VerticalPlace::Raised(rise) = picture.place {
                self.above_baseline = self.above_baseline.max(picture.height + rise);
                self.below_baseline = self.below_baseline.max(-rise);
            }
        }
        let tallest_at = |edge: VerticalPlace| {
            pictures
                .iter()
                .filter(|picture| picture.place == edge)
                .fold(Pixels::ZERO, |tallest, picture| tallest.max(picture.height))
        };
        let tallest_at_bottom = tallest_at(VerticalPlace::LineBottom);
        if tallest_at_bottom > self.height() {
            self.above_baseline = tallest_at_bottom - self.below_baseline;
        }
        let tallest_at_top = tallest_at(VerticalPlace::LineTop);
        if tallest_at_top > self.height() {
            self.below_baseline = tallest_at_top - self.above_baseline;
        }
    }

    pub(crate) fn top_of(self, picture: PlacedPicture) -> Pixels {
        match picture.place {
            VerticalPlace::Raised(rise) => self.above_baseline - rise - picture.height,
            VerticalPlace::LineTop => Pixels::ZERO,
            VerticalPlace::LineBottom => self.height() - picture.height,
        }
    }
}

pub(crate) fn room_for_picture(
    page_height: Pixels,
    strut: Strut,
    picture: PlacedPicture,
) -> Pixels {
    let mut line_box = LineBox::of(strut);
    line_box.hold_pictures(&[picture]);
    (page_height - (line_box.height() - picture.height)).max(Pixels::ZERO)
}

#[cfg(test)]
mod tests;
