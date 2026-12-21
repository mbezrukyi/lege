use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentWidth {
    Natural,
    Narrowest,
}

impl ContentWidth {
    pub(crate) fn percent_base_for_picture(self, percent_base: Option<Pixels>) -> Option<Pixels> {
        match self {
            ContentWidth::Natural => percent_base,
            ContentWidth::Narrowest => percent_base.or(Some(Pixels::ZERO)),
        }
    }
}
