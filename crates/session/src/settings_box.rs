use std::ops::Range;

use content::PictureFile;
use laid_out_book::{PageSetup, SharedPage, Specimen};
use layout::Pixels;
use layout::pages::Page;

use crate::book_look::{self, BookLook};
use crate::config::Settings;
use crate::list_box::{ListBox, Motion, RowCounts};
use crate::setting::Setting;
use crate::{Session, WindowSize};

pub use crate::setting::Choice;

const WIDTH: Pixels = Pixels(560.0);
const LEAST_WINDOW_GAP: Pixels = Pixels(24.0);
const ROOM_BESIDE_SPECIMEN_TEXT: Pixels = Pixels(150.0);
const NARROWEST_SPECIMEN_TEXT: Pixels = Pixels(1.0);
const FIRST_ROW: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Letters,
    Lines,
    Page,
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
    },
    SmallWindow {
        page: SharedPage,
        window_size: WindowSize,
        mark: Mark,
        label: String,
    },
    Picture(PictureFile),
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
    pub is_selected: bool,
}

enum LaidOutSpecimen {
    Text(SharedPage),
    SmallWindow { page: SharedPage, mark: Mark },
    Picture(PictureFile),
}

pub(crate) struct SettingsBox {
    specimen: Specimen,
    page_setup: PageSetup,
    shown_page: Option<SharedPage>,
    open_tab: Tab,
    list_box: ListBox,
    laid_out_specimen: LaidOutSpecimen,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Letters, Tab::Lines, Tab::Page];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Letters => "Letters",
            Tab::Lines => "Lines",
            Tab::Page => "Page",
        }
    }

    fn settings(self) -> &'static [Setting] {
        match self {
            Tab::Letters => &[Setting::TextSize],
            Tab::Lines => &[Setting::LineSpacing, Setting::Alignment, Setting::LongWords],
            Tab::Page => &[
                Setting::ColumnWidth,
                Setting::VerticalMargin,
                Setting::Theme,
                Setting::Pictures,
            ],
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
            SpecimenView::Picture(_) => None,
        }
    }
}

fn width_in_window(window_width: Pixels) -> Pixels {
    WIDTH
        .min(window_width - LEAST_WINDOW_GAP * 2.0)
        .max(Pixels::ZERO)
}

fn mark_of(setting: Setting, specimen: &Specimen, page_setup: &PageSetup) -> Option<Mark> {
    match setting {
        Setting::ColumnWidth => Some(Mark::Column(specimen.text_area_for(page_setup)?.sides)),
        Setting::VerticalMargin => Some(Mark::MarginsAround(
            specimen.text_area_for(page_setup)?.heights,
        )),
        Setting::TextSize
        | Setting::LineSpacing
        | Setting::Alignment
        | Setting::LongWords
        | Setting::Theme
        | Setting::Pictures => None,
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
    let box_width = width_in_window(page_setup.dimensions.window_width);
    let widest_text = (box_width - ROOM_BESIDE_SPECIMEN_TEXT).max(NARROWEST_SPECIMEN_TEXT);
    LaidOutSpecimen::Text(specimen.laid_out_for(page_setup, widest_text))
}

impl SettingsBox {
    pub(crate) fn with(
        specimen: Specimen,
        page_setup: PageSetup,
        shown_page: Option<SharedPage>,
    ) -> SettingsBox {
        let open_tab = Tab::Letters;
        let list_box = ListBox::open_on(FIRST_ROW, open_tab.row_counts());
        SettingsBox {
            laid_out_specimen: laid_out(
                &specimen,
                &page_setup,
                shown_page.as_ref(),
                open_tab.settings()[list_box.selected()],
            ),
            specimen,
            page_setup,
            shown_page,
            open_tab,
            list_box,
        }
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
            self.shown_page.as_ref(),
            self.selected_setting(),
        );
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>) {
        let setting_before = self.selected_setting();
        self.list_box
            .move_by(motion, count, self.open_tab.row_counts());
        if self.selected_setting() != setting_before {
            self.lay_out_specimen();
        }
    }

    pub(crate) fn open_next_tab(&mut self, count: Option<usize>) {
        self.open_tab = self.open_tab.after(count.unwrap_or(1));
        self.list_box = ListBox::open_on(FIRST_ROW, self.open_tab.row_counts());
        self.lay_out_specimen();
    }

    pub(crate) fn selected_setting(&self) -> Setting {
        self.open_tab.settings()[self.list_box.selected()]
    }

    pub(crate) fn book_look(&self) -> BookLook {
        match &self.laid_out_specimen {
            LaidOutSpecimen::Text(page) => BookLook {
                line_spacing: book_look::usual_spacing_on(page),
                alignment: self.specimen.alignment_in_book(page),
            },
            LaidOutSpecimen::SmallWindow { .. } | LaidOutSpecimen::Picture(_) => {
                BookLook::default()
            }
        }
    }

    pub(crate) fn view(&self, settings: &Settings) -> View {
        let dimensions = &self.page_setup.dimensions;
        let book_look = self.book_look();
        View {
            width: width_in_window(dimensions.window_width),
            open_tab: self.open_tab,
            specimen: match &self.laid_out_specimen {
                LaidOutSpecimen::Text(page) => SpecimenView::Text {
                    page: page.clone(),
                    lines_to_mark: match self.selected_setting() {
                        Setting::LineSpacing => lines_to_mark_on(page),
                        _ => Vec::new(),
                    },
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
            },
            rows: self
                .open_tab
                .settings()
                .iter()
                .map(|setting| Row {
                    name: setting.name(),
                    book_choice: setting.book_choice(settings),
                    choices: setting.choices_in_sight(settings, book_look),
                    is_selected: *setting == self.selected_setting(),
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
        self.boxes
            .open_settings_box(SettingsBox::with(specimen, page_setup, shown_page));
    }
}

#[cfg(test)]
mod tests;
