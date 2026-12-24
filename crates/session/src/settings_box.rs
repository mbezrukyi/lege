use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use content::{FontSetting, PictureFile};
use laid_out_book::{PageSetup, SharedPage, Specimen};
use layout::Pixels;
use layout::pages::{Page, Word};

use crate::book_look::{self, BookLook};
use crate::config::{CODE_FONT_WHERE_BOOK_SETS_NONE, READING_FONT_WHERE_BOOK_SETS_NONE, Settings};
use crate::keys_box::{self, BindingKeys, name_of};
use crate::list_box::{ListBox, Motion, RowCounts};
use crate::narrowed_rows::Narrowing;
use crate::offered_fonts::OfferedFonts;
use crate::setting::{Offer, Setting};
use crate::system_fonts::{CHARACTERS_OF_CODE_AND_INTERFACE, LetterWidths, SystemFonts};
use crate::{InterfaceScale, Key, Session, WindowSize};

pub use crate::setting::Choice;

const WIDTH: Pixels = Pixels(560.0);
const LEAST_WINDOW_GAP: Pixels = Pixels(24.0);
const ROOM_BESIDE_SPECIMEN_TEXT: Pixels = Pixels(150.0);
const TALLEST_SPECIMEN_WITH_FONT: Pixels = Pixels(218.0);
const KEYS_OF_BOX: [(&[&[Key]], &str); 7] = [
    (&[&[Key::Tab]], "next tab"),
    (
        &[&[Key::Character('j')], &[Key::Character('k')]],
        "next, previous line",
    ),
    (
        &[
            &[Key::Character('g'), Key::Character('g')],
            &[Key::Character('G')],
        ],
        "first, last line",
    ),
    (
        &[&[Key::Character('l')], &[Key::Character('h')]],
        "next, previous choice",
    ),
    (
        &[&[Key::Character('/')]],
        "only fonts with a part of a name",
    ),
    (
        &[&[Key::Character('d'), Key::Character('d')]],
        "back to the default",
    ),
    (&[&[Key::Escape]], "close the box"),
];
const NARROWEST_SPECIMEN_TEXT: Pixels = Pixels(1.0);
const FIRST_ROW: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Letters,
    Lines,
    Page,
    Interface,
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub width: Pixels,
    pub open_tab: Tab,
    pub specimen: SpecimenView,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpecimenView {
    Text {
        page: SharedPage,
        lines_to_mark: Vec<LineToMark>,
        label: Option<String>,
    },
    SmallWindow {
        page: SharedPage,
        window_size: WindowSize,
        mark: Mark,
        label: String,
    },
    Picture(PictureFile),
    Interface {
        rows: Vec<keys_box::Row>,
        label: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Column(Range<Pixels>),
    MarginsAround(Range<Pixels>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineToMark {
    pub heights: Range<Pixels>,
    pub label: String,
    pub has_usual_spacing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub book_choice: Option<Choice>,
    pub choices: Vec<Choice>,
    pub holds_fonts: bool,
    pub narrowing: Option<Narrowing>,
    pub is_selected: bool,
}

enum LaidOutSpecimen {
    Text(SharedPage),
    Code(SharedPage),
    SmallWindow { page: SharedPage, mark: Mark },
    Picture(PictureFile),
    Interface,
}

pub(crate) struct SettingsBox {
    specimen: Specimen,
    page_setup: PageSetup,
    interface_scale: InterfaceScale,
    shown_page: Option<SharedPage>,
    open_tab: Tab,
    list_box: ListBox,
    laid_out_specimen: LaidOutSpecimen,
    offer: Offer,
    system_fonts: Rc<dyn SystemFonts>,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Letters, Tab::Lines, Tab::Page, Tab::Interface];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Letters => "Letters",
            Tab::Lines => "Lines",
            Tab::Page => "Page",
            Tab::Interface => "Interface",
        }
    }

    fn settings(self) -> &'static [Setting] {
        match self {
            Tab::Letters => &[Setting::ReadingFont, Setting::TextSize, Setting::CodeFont],
            Tab::Lines => &[Setting::LineSpacing, Setting::Alignment, Setting::LongWords],
            Tab::Page => &[
                Setting::ColumnWidth,
                Setting::VerticalMargin,
                Setting::Theme,
                Setting::Pictures,
            ],
            Tab::Interface => &[Setting::InterfaceFont, Setting::InterfaceScale],
        }
    }

    fn row_counts(self) -> RowCounts {
        let row_count = self.settings().len();
        RowCounts {
            in_list: row_count,
            that_fit: row_count,
        }
    }

    fn after(self, step_count: usize) -> Tab {
        let index = Tab::ALL.iter().position(|tab| *tab == self);
        let index_after = index.unwrap_or_default() + step_count;
        Tab::ALL[index_after % Tab::ALL.len()]
    }
}

impl SpecimenView {
    pub fn page(&self) -> Option<&SharedPage> {
        match self {
            SpecimenView::Text { page, .. } | SpecimenView::SmallWindow { page, .. } => Some(page),
            SpecimenView::Picture(_) | SpecimenView::Interface { .. } => None,
        }
    }
}

fn width_in_window(window_width: Pixels, interface_scale: InterfaceScale) -> Pixels {
    (WIDTH * interface_scale)
        .min(window_width - LEAST_WINDOW_GAP * 2.0)
        .max(Pixels::ZERO)
}

fn mark_of(setting: Setting, specimen: &Specimen, page_setup: &PageSetup) -> Option<Mark> {
    match setting {
        Setting::ColumnWidth => Some(Mark::Column(specimen.text_area_for(page_setup)?.sides)),
        Setting::VerticalMargin => Some(Mark::MarginsAround(
            specimen.text_area_for(page_setup)?.heights,
        )),
        Setting::ReadingFont
        | Setting::TextSize
        | Setting::CodeFont
        | Setting::LineSpacing
        | Setting::Alignment
        | Setting::LongWords
        | Setting::Theme
        | Setting::Pictures
        | Setting::InterfaceFont
        | Setting::InterfaceScale => None,
    }
}

fn lines_to_mark_on(page: &Page) -> Vec<LineToMark> {
    let usual_spacing = book_look::usual_spacing_on(page);
    page.lines
        .iter()
        .filter_map(|line| {
            let spacing = book_look::spacing_of(line)?;
            Some(LineToMark {
                heights: line.text_top..line.text_top + line.text_height,
                label: spacing.to_string(),
                has_usual_spacing: spacing == usual_spacing,
            })
        })
        .collect()
}

fn laid_out(
    specimen: &Specimen,
    page_setup: &PageSetup,
    interface_scale: InterfaceScale,
    shown_page: Option<&SharedPage>,
    selected_setting: Setting,
) -> LaidOutSpecimen {
    if let Some(mark) = mark_of(selected_setting, specimen, page_setup) {
        return LaidOutSpecimen::SmallWindow {
            page: shown_page
                .cloned()
                .unwrap_or_else(|| specimen.window_page_for(page_setup)),
            mark,
        };
    }
    if selected_setting == Setting::Pictures
        && let Some(picture) = specimen.picture()
    {
        return LaidOutSpecimen::Picture(picture.clone());
    }
    let box_width = width_in_window(page_setup.dimensions.window_width, interface_scale);
    let room_beside_text = ROOM_BESIDE_SPECIMEN_TEXT * interface_scale;
    let widest_text = (box_width - room_beside_text).max(NARROWEST_SPECIMEN_TEXT);
    match selected_setting {
        Setting::InterfaceFont | Setting::InterfaceScale => LaidOutSpecimen::Interface,
        Setting::CodeFont => LaidOutSpecimen::Code(specimen.code_laid_out_for(page_setup)),
        _ => LaidOutSpecimen::Text(specimen.laid_out_for(page_setup, widest_text)),
    }
}

fn rows_with_keys_of_box() -> Vec<keys_box::Row> {
    KEYS_OF_BOX
        .into_iter()
        .map(|(bindings, effect)| keys_box::Row::Keys {
            keys: bindings
                .iter()
                .map(|keys| BindingKeys {
                    square_text: keys.iter().copied().map(name_of).collect(),
                    is_followed_by_mark_letter: false,
                })
                .collect(),
            effect,
        })
        .collect()
}

fn words_in_sight_on(page: &Page, interface_scale: InterfaceScale) -> impl Iterator<Item = &Word> {
    let tallest_specimen = TALLEST_SPECIMEN_WITH_FONT * interface_scale;
    let lines = page.lines.iter();
    let lines_in_sight = lines.filter(move |line| line.top < tallest_specimen);
    lines_in_sight.flat_map(|line| &line.words)
}

fn letters_in_sight_on(page: &Page, interface_scale: InterfaceScale) -> BTreeSet<char> {
    words_in_sight_on(page, interface_scale)
        .flat_map(|word| word.text.chars())
        .filter(|character| character.is_alphabetic())
        .collect()
}

impl LaidOutSpecimen {
    fn text(&self) -> Option<&SharedPage> {
        match self {
            LaidOutSpecimen::Text(page) => Some(page),
            LaidOutSpecimen::Code(_)
            | LaidOutSpecimen::SmallWindow { .. }
            | LaidOutSpecimen::Picture(_)
            | LaidOutSpecimen::Interface => None,
        }
    }

    fn letters_in_sight(&self, interface_scale: InterfaceScale) -> BTreeSet<char> {
        self.text()
            .map(|page| letters_in_sight_on(page, interface_scale))
            .unwrap_or_default()
    }

    fn book_look(
        &self,
        specimen: &Specimen,
        page_setup: &PageSetup,
        interface_scale: InterfaceScale,
        look_before: &BookLook,
    ) -> BookLook {
        let code_font = specimen.code_font(page_setup);
        let Some(page) = self.text() else {
            return BookLook {
                code_font,
                ..look_before.clone()
            };
        };
        let words =
            words_in_sight_on(page, interface_scale).map(|word| (word.text.as_str(), word.style));
        BookLook {
            reading_font: specimen.usual_font_of(words, page_setup, FontSetting::Reading),
            code_font,
            line_spacing: book_look::usual_spacing_on(page),
            alignment: specimen.alignment_in_book(page),
        }
    }
}

impl SettingsBox {
    pub(crate) fn with(
        specimen: Specimen,
        page_setup: PageSetup,
        interface_scale: InterfaceScale,
        shown_page: Option<SharedPage>,
        system_fonts: Rc<dyn SystemFonts>,
    ) -> SettingsBox {
        let open_tab = Tab::Letters;
        let list_box = ListBox::open_on(FIRST_ROW, open_tab.row_counts());
        let laid_out_specimen = laid_out(
            &specimen,
            &page_setup,
            interface_scale,
            shown_page.as_ref(),
            open_tab.settings()[list_box.selected()],
        );
        let book_look = laid_out_specimen.book_look(
            &specimen,
            &page_setup,
            interface_scale,
            &BookLook::default(),
        );
        let mut settings_box = SettingsBox {
            offer: Offer {
                book_look,
                ..Offer::default()
            },
            laid_out_specimen,
            system_fonts,
            specimen,
            page_setup,
            interface_scale,
            shown_page,
            open_tab,
            list_box,
        };
        for setting in open_tab.settings() {
            settings_box.list_fonts_of(*setting);
        }
        settings_box
    }

    pub(crate) fn fit_to(&mut self, interface_scale: InterfaceScale) {
        self.interface_scale = interface_scale;
    }

    pub(crate) fn lay_out_for(&mut self, page_setup: PageSetup, shown_page: Option<SharedPage>) {
        self.page_setup = page_setup;
        self.shown_page = shown_page;
        self.lay_out_specimen();
    }

    fn lay_out_specimen(&mut self) {
        self.laid_out_specimen = laid_out(
            &self.specimen,
            &self.page_setup,
            self.interface_scale,
            self.shown_page.as_ref(),
            self.selected_setting(),
        );
        self.offer.book_look = self.laid_out_specimen.book_look(
            &self.specimen,
            &self.page_setup,
            self.interface_scale,
            &self.offer.book_look,
        );
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>) {
        let setting_before = self.selected_setting();
        self.list_box
            .move_by(motion, count, self.open_tab.row_counts());
        if self.selected_setting() != setting_before {
            self.end_narrowing_of(setting_before);
            self.show_selected_setting();
        }
    }

    pub(crate) fn open_next_tab(&mut self, count: Option<usize>) {
        self.end_narrowing_of(self.selected_setting());
        self.open_tab = self.open_tab.after(count.unwrap_or(1));
        self.list_box = ListBox::open_on(FIRST_ROW, self.open_tab.row_counts());
        self.show_selected_setting();
    }

    fn show_selected_setting(&mut self) {
        self.lay_out_specimen();
        self.list_fonts_of(self.selected_setting());
    }

    fn list_fonts_of(&mut self, setting: Setting) {
        let Some(fonts) = self.offer.fonts_to_change_of(setting) else {
            return;
        };
        let characters = match setting {
            Setting::ReadingFont => self
                .laid_out_specimen
                .letters_in_sight(self.interface_scale),
            _ => CHARACTERS_OF_CODE_AND_INTERFACE.collect(),
        };
        let letter_widths = match setting {
            Setting::CodeFont => LetterWidths::Same,
            _ => LetterWidths::Any,
        };
        let font_where_book_sets_none = match setting {
            Setting::ReadingFont => Some(READING_FONT_WHERE_BOOK_SETS_NONE),
            Setting::CodeFont => Some(CODE_FONT_WHERE_BOOK_SETS_NONE),
            _ => None,
        };
        let families = self.system_fonts.families_with(&characters, letter_widths);
        *fonts = OfferedFonts::of(families, font_where_book_sets_none);
    }

    fn end_narrowing_of(&mut self, setting: Setting) {
        if let Some(fonts) = self.offer.fonts_to_change_of(setting) {
            fonts.end_narrowing();
        }
    }

    pub(crate) fn selected_setting(&self) -> Setting {
        self.open_tab.settings()[self.list_box.selected()]
    }

    pub(crate) fn offer(&self) -> &Offer {
        &self.offer
    }

    pub(crate) fn start_narrowing(&mut self) {
        if let Some(fonts) = self.offer.fonts_to_change_of(self.selected_setting()) {
            fonts.start_narrowing();
        }
    }

    pub(crate) fn takes_key_into_narrowing(&mut self, key: Key) -> bool {
        self.offer
            .fonts_to_change_of(self.selected_setting())
            .is_some_and(|fonts| fonts.takes_key_into_narrowing(key))
    }

    pub(crate) fn view(&self, settings: &Settings) -> View {
        let dimensions = &self.page_setup.dimensions;
        View {
            width: width_in_window(dimensions.window_width, self.interface_scale),
            open_tab: self.open_tab,
            specimen: match &self.laid_out_specimen {
                LaidOutSpecimen::Text(page) => SpecimenView::Text {
                    page: page.clone(),
                    lines_to_mark: match self.selected_setting() {
                        Setting::LineSpacing => lines_to_mark_on(page),
                        _ => Vec::new(),
                    },
                    label: match self.selected_setting() {
                        Setting::ReadingFont => self.offer.book_look.reading_font.clone(),
                        _ => None,
                    },
                },
                LaidOutSpecimen::Code(page) => SpecimenView::Text {
                    page: page.clone(),
                    lines_to_mark: Vec::new(),
                    label: self.offer.book_look.code_font.clone(),
                },
                LaidOutSpecimen::SmallWindow { page, mark } => SpecimenView::SmallWindow {
                    page: page.clone(),
                    window_size: WindowSize {
                        width: dimensions.window_width,
                        height: dimensions.window_height,
                    },
                    mark: mark.clone(),
                    label: self.selected_setting().chosen_name(settings),
                },
                LaidOutSpecimen::Picture(picture) => SpecimenView::Picture(picture.clone()),
                LaidOutSpecimen::Interface => SpecimenView::Interface {
                    rows: rows_with_keys_of_box(),
                    label: self.selected_setting().chosen_name(settings),
                },
            },
            rows: self
                .open_tab
                .settings()
                .iter()
                .map(|setting| {
                    let fonts = self.offer.fonts_of(*setting);
                    Row {
                        name: setting.name(),
                        book_choice: setting.book_choice(settings),
                        choices: setting.choices_in_sight(settings, &self.offer),
                        holds_fonts: fonts.is_some(),
                        narrowing: fonts.and_then(|fonts| fonts.narrowing().cloned()),
                        is_selected: *setting == self.selected_setting(),
                    }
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
        let shown = self
            .open_book
            .as_ref()
            .and_then(|open_book| Some((open_book, open_book.shown.as_ref()?)));
        let specimen = shown
            .map(|(open_book, shown)| open_book.laid_out_book.specimen_from(shown))
            .unwrap_or_else(|| Specimen::built_in(&self.laid_out_book_resources));
        let shown_page = shown.map(|(_, shown)| shown.page.clone());
        self.boxes.open_settings_box(SettingsBox::with(
            specimen,
            page_setup,
            self.shown_interface_scale(),
            shown_page,
            self.system_fonts.clone(),
        ));
    }
}

#[cfg(test)]
mod tests;
