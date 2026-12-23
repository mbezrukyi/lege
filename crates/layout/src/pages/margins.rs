use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct CollapsingMargin {
    largest: Pixels,
    most_negative: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Margins {
    margin: CollapsingMargin,
    settled: Pixels,
}

impl CollapsingMargin {
    fn add(&mut self, margin: Pixels) {
        if margin > Pixels::ZERO {
            self.largest = self.largest.max(margin);
        } else {
            self.most_negative = self.most_negative.min(margin);
        }
    }

    fn sum(self) -> Pixels {
        self.largest + self.most_negative
    }
}

impl Margins {
    pub(super) fn add(&mut self, margin: Pixels) {
        self.margin.add(margin);
    }

    pub(super) fn unsettled_space(&self) -> Pixels {
        self.margin.sum() - self.settled
    }

    pub(super) fn settled_space(&self) -> Pixels {
        self.settled
    }

    pub(super) fn use_up(&mut self) {
        self.settled = self.margin.sum();
    }

    pub(super) fn keep_space_and_start_again(&mut self) {
        *self = Margins {
            settled: -self.unsettled_space(),
            ..Margins::default()
        };
    }
}
