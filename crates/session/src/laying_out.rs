use laid_out_book::{FontFamilies, PageSetup};
use layout::pages;

use crate::open_book::OpenBook;
use crate::search::Step;
use crate::setting::Setting;
use crate::{Session, WindowRequests, WindowSize};

impl Session {
    pub(crate) fn resize(&mut self, window_size: WindowSize) -> WindowRequests {
        if self.window_size == Some(window_size) {
            return WindowRequests::default();
        }
        self.window_size = Some(window_size);
        self.boxes.resize(window_size.height);
        self.lay_out_again()
    }

    pub(crate) fn step_setting(&mut self, setting: Setting, step: Step) -> WindowRequests {
        let book_look = self
            .boxes
            .settings_box()
            .map(|settings_box| settings_box.book_look())
            .unwrap_or_default();
        self.lay_out_when_changed_by(|session| {
            session
                .config
                .change(|settings| setting.step(settings, step, book_look));
        })
    }

    pub(crate) fn reset_setting(&mut self, setting: Setting) -> WindowRequests {
        self.lay_out_when_changed_by(|session| {
            session.config.reset(setting);
        })
    }

    pub(crate) fn lay_out_when_changed_by(
        &mut self,
        change: impl FnOnce(&mut Session),
    ) -> WindowRequests {
        let page_setup_before = self.page_setup();
        change(self);
        if self.page_setup() == page_setup_before {
            return WindowRequests::default();
        }
        self.lay_out_again()
    }

    fn lay_out_again(&mut self) -> WindowRequests {
        let Some(page_setup) = self.page_setup() else {
            return WindowRequests::default();
        };
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_shown_chapter();
        }
        if let Some(open_book) = &self.open_book {
            open_book.laid_out_book.lay_out_for(page_setup.clone());
        }
        let requests = self.show_page_at_place();
        if let Some(settings_box) = self.boxes.settings_box() {
            let shown_page = self.open_book.as_ref().and_then(OpenBook::shown_page);
            settings_box.lay_out_for(page_setup, shown_page);
        }
        requests
    }

    pub(crate) fn page_setup(&self) -> Option<PageSetup> {
        let window_size = self.window_size?;
        let settings = self.config.settings();
        Some(PageSetup {
            dimensions: pages::Dimensions {
                window_width: window_size.width,
                window_height: window_size.height,
                line_spacing: settings.line_spacing,
                picked_alignment: settings.picked_alignment,
                long_words: settings.long_words,
                vertical_margin: settings.vertical_margin,
            },
            text_size: settings.text_size,
            column_width: settings.column_width,
            font_families: FontFamilies {
                reading: settings.reading_font.0.clone(),
                code: settings.code_font.0.clone(),
            },
        })
    }
}

#[cfg(test)]
mod tests;
