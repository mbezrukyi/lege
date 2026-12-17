use laid_out_book::{FontFamiliesOfThePage, SettingsOfTheLayout};
use layout::{PageSettings, Pixels};

use crate::{RequestsToTheWindow, Session, WindowSize};

pub(crate) const DEFAULT_TEXT_SIZE: Pixels = Pixels(18.0);
pub(crate) const SMALLEST_TEXT_SIZE: Pixels = Pixels(10.0);
pub(crate) const LARGEST_TEXT_SIZE: Pixels = Pixels(40.0);
pub(crate) const TEXT_SIZE_STEP: Pixels = Pixels(2.0);

impl Session {
    pub(crate) fn resize(&mut self, window_size: WindowSize) -> RequestsToTheWindow {
        if self.window_size == Some(window_size) {
            return RequestsToTheWindow::default();
        }
        self.window_size = Some(window_size);
        self.boxes.resize(window_size.height);
        self.lay_out_again()
    }

    pub(crate) fn change_text_size(&mut self, text_size: Pixels) -> RequestsToTheWindow {
        let text_size = Pixels(text_size.0.clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0));
        if text_size == self.text_size {
            return RequestsToTheWindow::default();
        }
        self.text_size = text_size;
        self.lay_out_again()
    }

    pub(crate) fn lay_out_again(&mut self) -> RequestsToTheWindow {
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_the_shown_chapter();
        }
        let Some(settings) = self.settings_of_the_layout() else {
            return RequestsToTheWindow::default();
        };
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        open_book.laid_out_book.lay_out_for(settings);
        self.show_the_page_of_the_place()
    }

    pub(crate) fn settings_of_the_layout(&self) -> Option<SettingsOfTheLayout> {
        let window_size = self.window_size?;
        let settings = self.config.settings();
        Some(SettingsOfTheLayout {
            page: PageSettings {
                window_width: window_size.width,
                window_height: window_size.height,
                line_spacing: settings.line_spacing,
                vertical_margin_in_lines: settings.vertical_margin_in_lines,
            },
            text_size: self.text_size,
            column_width_in_characters: settings.column_width_in_characters,
            fonts: FontFamiliesOfThePage {
                reading: settings.reading_font.0.clone(),
                code: settings.code_font.0.clone(),
            },
        })
    }
}

#[cfg(test)]
mod tests;
