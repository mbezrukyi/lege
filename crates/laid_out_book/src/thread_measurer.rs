use std::sync::Arc;

use book::Book;
use layout::Measurer;

use crate::{FontFamilies, MeasurerMaker};

#[derive(Clone)]
pub(crate) struct MeasurerSource {
    pub(crate) maker: MeasurerMaker,
    pub(crate) book: Option<Arc<Book>>,
}

pub(crate) struct ThreadMeasurer {
    font_families: FontFamilies,
    measurer: Box<dyn Measurer + Send>,
}

impl MeasurerSource {
    pub(crate) fn measurer_for<'a>(
        &self,
        font_families: &FontFamilies,
        thread_measurer: &'a mut Option<ThreadMeasurer>,
    ) -> &'a (dyn Measurer + Send) {
        let has_same_font_families = thread_measurer
            .as_ref()
            .is_some_and(|measurer| measurer.font_families == *font_families);
        if !has_same_font_families {
            *thread_measurer = None;
        }
        &*thread_measurer
            .get_or_insert_with(|| ThreadMeasurer {
                font_families: font_families.clone(),
                measurer: (self.maker)(self.book.as_ref(), font_families),
            })
            .measurer
    }
}
