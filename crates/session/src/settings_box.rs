use laid_out_book::{PageSetup, SharedPage, Specimen};
use layout::Pixels;

use crate::Session;
use crate::config::Settings;
use crate::setting::Setting;

pub use crate::setting::Choice;

const WIDTH: Pixels = Pixels(560.0);
const LEAST_WINDOW_GAP: Pixels = Pixels(24.0);
const ROOM_BESIDE_SPECIMEN_TEXT: Pixels = Pixels(150.0);
const NARROWEST_SPECIMEN_TEXT: Pixels = Pixels(1.0);
const LINES: [Setting; 1] = [Setting::TextSize];

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub width: Pixels,
    pub specimen: SharedPage,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: &'static str,
    pub choices: Vec<Choice>,
}

pub(crate) struct SettingsBox {
    width: Pixels,
    specimen: Specimen,
    laid_out_specimen: SharedPage,
}

fn width_in_window(window_width: Pixels) -> Pixels {
    WIDTH
        .min(window_width - LEAST_WINDOW_GAP * 2.0)
        .max(Pixels::ZERO)
}

fn laid_out(specimen: &Specimen, page_setup: &PageSetup, box_width: Pixels) -> SharedPage {
    let widest_text = (box_width - ROOM_BESIDE_SPECIMEN_TEXT).max(NARROWEST_SPECIMEN_TEXT);
    specimen.laid_out_for(page_setup, widest_text)
}

impl SettingsBox {
    pub(crate) fn with(specimen: Specimen, page_setup: &PageSetup) -> SettingsBox {
        let width = width_in_window(page_setup.dimensions.window_width);
        SettingsBox {
            width,
            laid_out_specimen: laid_out(&specimen, page_setup, width),
            specimen,
        }
    }

    pub(crate) fn lay_out_specimen(&mut self, page_setup: &PageSetup) {
        self.width = width_in_window(page_setup.dimensions.window_width);
        self.laid_out_specimen = laid_out(&self.specimen, page_setup, self.width);
    }

    pub(crate) fn selected_setting(&self) -> Setting {
        Setting::TextSize
    }

    pub(crate) fn view(&self, settings: &Settings) -> View {
        View {
            width: self.width,
            specimen: self.laid_out_specimen.clone(),
            lines: LINES
                .iter()
                .map(|setting| Line {
                    name: setting.name(),
                    choices: setting.choices_in_sight(settings),
                })
                .collect(),
        }
    }
}

impl Session {
    pub(crate) fn open_settings_box(&mut self) {
        let Some(page_setup) = self.page_setup() else {
            return;
        };
        let specimen = self
            .open_book
            .as_ref()
            .and_then(|open_book| {
                let shown = open_book.shown.as_ref()?;
                open_book.laid_out_book.specimen_from(shown.start())
            })
            .unwrap_or_else(|| Specimen::built_in(&self.laid_out_book_resources));
        self.boxes
            .open_settings_box(SettingsBox::with(specimen, &page_setup));
    }
}

#[cfg(test)]
mod tests;
