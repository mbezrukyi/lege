#[path = "../../../tests/test_book.rs"]
pub(crate) mod test_book;
#[path = "../../../tests/test_folder.rs"]
pub(crate) mod test_folder;

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use content::{CharacterCount, FontSetting, Place};
use laid_out_book::{FontFamilies, ThreadCount};
use layout::pages::{Line, Page, Word};
use layout::{FixedWidthMeasurer, FontMetrics, Measurer, Pixels, TextDirection, TextStyle};

use crate::config::{Config, FontFamily, SystemFontFamilies};
use crate::saved_state::{SavedBook, SavedState};
use crate::system_fonts::{LetterWidths, SystemFonts};
use crate::{
    Event, Folders, HeldKey, Key, NotchCount, PressCount, Response, Session, Start, Time, View,
    WheelDirection, WindowPoint, WindowSize, command_box,
};

const FONTS_WITH_LATIN_LETTERS: [&str; 5] = [
    "Noto Serif",
    "A Font Of The System",
    "Literata",
    "FreeSerif",
    "free mono",
];
const FONTS_FOR_CODE: [&str; 3] = ["JetBrains Mono", "Liberation Mono", "free mono"];
const FONT_WITH_NO_LATIN_LETTERS: &str = "Noto Sans Runic";
pub(crate) const FONT_OF_BOOK: &str = "Minion Pro";
const NO_WORKER: ThreadCount = ThreadCount(0);
const FRAME: &str = "frame";
const WORD_MIDDLE: f32 = 0.5;
const CHARACTER_MIDDLE: f32 = 0.5;
pub(crate) const WINDOW: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(700.0),
};
pub(crate) const NARROW_WINDOW: WindowSize = WindowSize {
    width: Pixels(300.0),
    height: Pixels(700.0),
};
pub(crate) const BOOK_WITH_EMPTY_CHAPTERS: &str = "empty-chapters";
pub(crate) const BOOK_WITH_WIDE_TABLES: &str = "wide-tables";
pub(crate) const BOOK_WITH_SPANNING_CELLS: &str = "spanning-cells";
pub(crate) const BOOK_WITH_REPEATED_HEADS: &str = "repeated-heads";
pub(crate) const BOOK_WITH_TEXT_DIRECTION: &str = "text-direction";
pub(crate) const BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT: &str = "names-from-right-to-left";
pub(crate) const BOOK_WITH_FLOATED_PICTURES: &str = "floated-pictures";
pub(crate) const BOOK_WITH_FLOATED_TEXT: &str = "floated-text";
pub(crate) const HARBOUR_AFTER_EMPTY_CHAPTER: usize = 1;
pub(crate) const MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES: usize = 60;

pub(crate) struct TestSession {
    session: Session,
    start: Start,
    pub(crate) data_folder: PathBuf,
    pub(crate) now: Time,
    pub(crate) wake_at: Option<Instant>,
}

pub(crate) fn test_time() -> Time {
    Time {
        monotonic: Instant::now(),
        wall_clock: SystemTime::now(),
    }
}

struct FontsOfTests;

impl SystemFonts for FontsOfTests {
    fn families(&self) -> SystemFontFamilies {
        let families = FONTS_WITH_LATIN_LETTERS.into_iter();
        let families = families.chain(FONTS_FOR_CODE);
        let families = families.chain([FONT_WITH_NO_LATIN_LETTERS]);
        SystemFontFamilies(families.map(str::to_string).collect())
    }

    fn families_with(
        &self,
        characters: &BTreeSet<char>,
        letter_widths: LetterWidths,
    ) -> Vec<FontFamily> {
        let fonts = match letter_widths {
            LetterWidths::Any => &FONTS_WITH_LATIN_LETTERS[..],
            LetterWidths::Same => &FONTS_FOR_CODE[..],
        };
        fonts
            .iter()
            .filter(|_| characters.iter().all(char::is_ascii))
            .map(|name| FontFamily(name.to_string()))
            .collect()
    }
}

struct MeasurerInOneFont {
    font_families: FontFamilies,
    font_of_book: &'static str,
}

impl Measurer for MeasurerInOneFont {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        FixedWidthMeasurer.width_of(text, style)
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        FixedWidthMeasurer.font_metrics(style)
    }

    fn font_name_of(&self, _: &str, _: TextStyle, setting: FontSetting) -> Option<String> {
        let picked = self.font_families.chosen_for(setting).picked.clone();
        Some(picked.unwrap_or(self.font_of_book.to_string()))
    }
}

pub(crate) fn one_thread_resources() -> laid_out_book::Resources {
    resources_for_book_in(FONT_OF_BOOK)
}

fn resources_for_book_in(font_of_book: &'static str) -> laid_out_book::Resources {
    laid_out_book::Resources {
        measurer_maker: Arc::new(move |_, font_families| {
            Box::new(MeasurerInOneFont {
                font_families: font_families.clone(),
                font_of_book,
            })
        }),
        threads: NO_WORKER,
    }
}

pub(crate) fn config_folder_of(data_folder: &Path) -> PathBuf {
    data_folder.join("config")
}

pub(crate) fn config_file_text(data_folder: &Path) -> Option<String> {
    std::fs::read_to_string(config_folder_of(data_folder).join("config.toml")).ok()
}

pub(crate) fn write_config_file(data_folder: &Path, text: &str) {
    let config_folder = config_folder_of(data_folder);
    std::fs::create_dir_all(&config_folder).unwrap();
    std::fs::write(config_folder.join("config.toml"), text).unwrap();
}

fn line_and_word<'a>(page: &'a Page, text: &str) -> (&'a Line, &'a Word) {
    page.drawn_lines()
        .find_map(|line| {
            let word = line.words.iter().find(|word| word.text == text)?;
            Some((line, word))
        })
        .unwrap_or_else(|| panic!("no word {text} on the page"))
}

fn words_in_reading_order(page: &Page) -> Vec<(Range<CharacterCount>, &Word)> {
    let mut words: Vec<(Range<CharacterCount>, &Word)> = page
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .filter_map(|word| Some((word.characters_in_chapter.clone()?, word)))
        .collect();
    words.sort_by_key(|(characters, _)| characters.start);
    words
}

fn shows_whole(line: &Line, word: &Word) -> bool {
    let edges = (word.left, word.left + word.width);
    line.cut().shown_part_of(edges) == Some(edges)
}

impl TestSession {
    pub(crate) fn open() -> TestSession {
        TestSession::open_book("three-chapters")
    }

    pub(crate) fn open_book(test_book_name: &str) -> TestSession {
        TestSession::open_at(
            &test_book::zipped(test_book_name),
            &test_folder::empty(),
            test_time(),
        )
    }

    pub(crate) fn open_at(book_path: &Path, data_folder: &Path, now: Time) -> TestSession {
        let mut session =
            TestSession::start_at(Start::Path(book_path.to_path_buf()), data_folder, now);
        session.send(Event::Resized(WINDOW));
        session
    }

    pub(crate) fn start_with_no_window(test_book_name: &str) -> TestSession {
        TestSession::start(
            Start::Path(test_book::zipped(test_book_name)),
            &test_folder::empty(),
        )
    }

    pub(crate) fn start(start: Start, data_folder: &Path) -> TestSession {
        TestSession::start_at(start, data_folder, test_time())
    }

    pub(crate) fn start_at(start: Start, data_folder: &Path, now: Time) -> TestSession {
        TestSession::start_with(one_thread_resources(), start, data_folder, now)
    }

    pub(crate) fn open_book_in(font_of_book: &'static str) -> TestSession {
        let mut session = TestSession::start_with(
            resources_for_book_in(font_of_book),
            Start::Path(test_book::zipped("three-chapters")),
            &test_folder::empty(),
            test_time(),
        );
        session.send(Event::Resized(WINDOW));
        session
    }

    fn start_with(
        resources: laid_out_book::Resources,
        start: Start,
        data_folder: &Path,
        now: Time,
    ) -> TestSession {
        let folders = Folders {
            data: data_folder.to_path_buf(),
            config: config_folder_of(data_folder),
        };
        TestSession {
            session: Session::start(
                start.clone(),
                &folders,
                Box::new(FontsOfTests),
                resources,
                now,
            ),
            start,
            data_folder: data_folder.to_path_buf(),
            now,
            wake_at: None,
        }
    }

    pub(crate) fn start_again(&self) -> TestSession {
        self.open_another_book(self.book_path())
    }

    pub(crate) fn open_another_book(&self, book_path: &Path) -> TestSession {
        TestSession::open_at(book_path, &self.data_folder, self.now)
    }

    pub(crate) fn book_path(&self) -> &Path {
        match &self.start {
            Start::Path(path) => path,
            Start::LastBook => panic!("the test session started with no path"),
        }
    }

    pub(crate) fn view(&self) -> View {
        self.session.view()
    }

    pub(crate) fn send(&mut self, event: Event) -> Response {
        let response = self.session.handle(event, self.now);
        self.wake_at = response.wake_at;
        response
    }

    pub(crate) fn wait(&mut self, duration: Duration) -> Option<Response> {
        self.now.monotonic += duration;
        self.now.wall_clock += duration;
        self.wake_at
            .is_some_and(|wake_at| wake_at <= self.now.monotonic)
            .then(|| self.send(Event::Wake))
    }

    pub(crate) fn wait_for_saving(&mut self) {
        if let Some(wake_at) = self.wake_at {
            self.wait(wake_at.saturating_duration_since(self.now.monotonic));
        }
    }

    fn saved_state(&mut self) -> SavedState {
        self.wait_for_saving();
        SavedState::in_folder(&self.data_folder)
    }

    fn saved_book(&mut self) -> SavedBook {
        self.saved_state()
            .books_most_recent_first()
            .into_iter()
            .find(|book| book.path == self.book_path())
            .expect("the saved state does not hold the book")
    }

    pub(crate) fn place(&mut self) -> Place {
        self.saved_book().place
    }

    pub(crate) fn chapter(&mut self) -> usize {
        self.place().chapter.0
    }

    pub(crate) fn marks(&mut self) -> String {
        let marks = self.saved_book().marks;
        marks.keys().map(|letter| letter.character()).collect()
    }

    pub(crate) fn text_size(&mut self) -> Pixels {
        self.wait_for_saving();
        let (config, _) = Config::read_in(
            &config_folder_of(&self.data_folder),
            SystemFontFamilies::default(),
        );
        config.settings().text_size
    }

    pub(crate) fn turn_wheel(&mut self, direction: WheelDirection, held_key: HeldKey) {
        self.send(Event::WheelTurned {
            direction,
            notches: NotchCount(1),
            held_key,
        });
    }

    pub(crate) fn press_key(&mut self, key: Key) -> Response {
        self.send(Event::Key(key))
    }

    pub(crate) fn press_control(&mut self, character: char) -> Response {
        self.press_key(Key::Control(character))
    }

    pub(crate) fn press(&mut self, keys: &str) {
        for character in keys.chars() {
            self.press_key(Key::Character(character));
        }
    }

    pub(crate) fn run(&mut self, command: &str) -> Response {
        self.press(":");
        self.press(command);
        self.press_key(Key::Enter)
    }

    pub(crate) fn search(&mut self, text: &str) -> Response {
        self.press("/");
        self.press(text);
        self.press_key(Key::Enter)
    }

    pub(crate) fn follow(&mut self, label: &str) -> Response {
        self.press("f");
        label
            .chars()
            .map(|letter| self.press_key(Key::Character(letter)))
            .last()
            .expect("a link label has a letter")
    }

    pub(crate) fn copy(&mut self) -> Option<String> {
        self.press_key(Key::Character('y')).text_to_copy
    }

    pub(crate) fn command_box(&self) -> String {
        match self.view().command_box {
            Some(command_box::View::Command { typed, completion }) => {
                format!("{typed}[{completion}]")
            }
            Some(command_box::View::Error {
                typed: Some(typed),
                reason,
            }) => format!("{typed}, error: {reason}"),
            Some(command_box::View::Error {
                typed: None,
                reason,
            }) => format!("error: {reason}"),
            Some(command_box::View::Message { words }) => format!("message: {words}"),
            Some(command_box::View::Match {
                typed,
                number,
                count,
            }) => format!("{typed}, match {number} of {count}"),
            None => "closed".to_string(),
        }
    }

    pub(crate) fn pending_key_and_count(&self) -> Option<String> {
        self.view().pending_key_and_count
    }

    pub(crate) fn first_line(&self) -> String {
        self.lines().remove(0)
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        let page = self.view().page.unwrap();
        page.lines
            .iter()
            .map(|line| {
                let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
                words.join(" ")
            })
            .collect()
    }

    pub(crate) fn turn_to_page_starting_with(&mut self, first_line: &str) {
        let mut turned_pages = 0;
        while self.first_line() != first_line {
            self.press("j");
            turned_pages += 1;
            assert!(turned_pages < 50, "no page starts with {first_line}");
        }
    }

    fn words_holding_any_of(&self, characters: &Range<CharacterCount>) -> String {
        let page = self.view().page.unwrap();
        let words: Vec<&str> = words_in_reading_order(&page)
            .into_iter()
            .filter(|(word_characters, _)| {
                word_characters.start < characters.end && characters.start < word_characters.end
            })
            .map(|(_, word)| word.text.as_str())
            .collect();
        words.join(" ")
    }

    fn words_and_pictures_holding_any_of(&self, characters: &Range<CharacterCount>) -> String {
        let page = self.view().page.unwrap();
        let mut shown: Vec<(CharacterCount, String)> = page
            .drawn_lines()
            .flat_map(|line| &line.words)
            .filter_map(|word| {
                let word_characters = word.characters_in_chapter.as_ref()?;
                (word_characters.start < characters.end && characters.start < word_characters.end)
                    .then(|| (word_characters.start, word.text.clone()))
            })
            .collect();
        shown.extend(
            page.pictures()
                .filter(|picture| picture.is_among(characters))
                .filter_map(|picture| {
                    let name = picture
                        .href()
                        .and_then(|href| href.0.rsplit('/').next())
                        .unwrap_or("frame");
                    Some((picture.character_in_chapter?, format!("[{name}]")))
                }),
        );
        shown.sort();
        let shown: Vec<String> = shown.into_iter().map(|(_, text)| text).collect();
        shown.join(" ")
    }

    pub(crate) fn highlighted_matches(&self) -> Vec<String> {
        let view = self.view();
        view.matches_on_page
            .iter()
            .map(|found| {
                let is_current = view.current_match.as_ref() == Some(found);
                format!(
                    "{}{}",
                    self.words_holding_any_of(&found.characters),
                    if is_current { ", current" } else { "" }
                )
            })
            .collect()
    }

    pub(crate) fn link_labels(&self) -> Option<Vec<String>> {
        let labels = self.view().link_labels?;
        Some(
            labels
                .iter()
                .map(|label| {
                    format!(
                        "{} {}",
                        label.letters,
                        self.words_and_pictures_holding_any_of(&label.characters)
                    )
                })
                .collect(),
        )
    }

    pub(crate) fn point_on_word(&self, text: &str) -> WindowPoint {
        self.point_in_word(text, WORD_MIDDLE)
    }

    pub(crate) fn point_on_character(&self, word_text: &str, index: usize) -> WindowPoint {
        let character_count = word_text.chars().count() as f32;
        self.point_in_word(
            word_text,
            (index as f32 + CHARACTER_MIDDLE) / character_count,
        )
    }

    fn point_in_word(&self, text: &str, share_from_start: f32) -> WindowPoint {
        let page = self.view().page.unwrap();
        let (line, word) = line_and_word(&page, text);
        let share_from_left = match word.style.text_direction {
            TextDirection::LeftToRight => share_from_start,
            TextDirection::RightToLeft => 1.0 - share_from_start,
        };
        WindowPoint {
            left: word.left + word.width * share_from_left,
            top: line.top + line.height / 2.0,
        }
    }

    pub(crate) fn left_of(&self, text: &str) -> Pixels {
        line_and_word(&self.view().page.unwrap(), text).1.left
    }

    pub(crate) fn whole_words_beside(&self, text: &str) -> String {
        let page = self.view().page.unwrap();
        let top = line_and_word(&page, text).0.top;
        let words: Vec<&str> = page
            .drawn_lines()
            .filter(|line| line.top == top)
            .flat_map(|line| line.words.iter().filter(|word| shows_whole(line, word)))
            .map(|word| word.text.as_str())
            .collect();
        words.join(" ")
    }

    pub(crate) fn click_on_word(&mut self, text: &str) -> Response {
        let point = self.point_on_word(text);
        self.send(Event::MousePressed {
            point,
            press_count: PressCount(1),
        });
        self.send(Event::MouseReleased(point))
    }

    pub(crate) fn click_on_picture(&mut self, number_on_page: usize) -> Response {
        let page = self.view().page.unwrap();
        let picture = page.pictures().nth(number_on_page).unwrap();
        let point = WindowPoint {
            left: picture.left + picture.width / 2.0,
            top: picture.top + picture.height / 2.0,
        };
        self.send(Event::MousePressed {
            point,
            press_count: PressCount(1),
        });
        self.send(Event::MouseReleased(point))
    }

    pub(crate) fn double_click_on_word(&mut self, text: &str) {
        self.double_click_at(self.point_on_word(text));
    }

    pub(crate) fn double_click_at(&mut self, point: WindowPoint) {
        for press_count in [1, 2] {
            self.send(Event::MousePressed {
                point,
                press_count: PressCount(press_count),
            });
            self.send(Event::MouseReleased(point));
        }
    }

    pub(crate) fn press_mouse_at(&mut self, point: WindowPoint) {
        self.send(Event::MousePressed {
            point,
            press_count: PressCount(1),
        });
    }

    pub(crate) fn move_pressed_mouse_to(&mut self, point: WindowPoint) {
        self.send(Event::MouseMovedWhilePressed(point));
    }

    pub(crate) fn drag_from_word_to_word(&mut self, pressed: &str, released: &str) {
        self.drag(self.point_on_word(pressed), self.point_on_word(released));
    }

    pub(crate) fn drag(&mut self, press: WindowPoint, pointer: WindowPoint) {
        self.press_mouse_at(press);
        self.move_pressed_mouse_to(pointer);
        self.send(Event::MouseReleased(pointer));
    }

    fn characters_shown_among(&self, characters: &Range<CharacterCount>) -> String {
        let page = self.view().page.unwrap();
        let pieces: Vec<String> = words_in_reading_order(&page)
            .into_iter()
            .filter_map(|(word_characters, word)| {
                let piece: String = word
                    .text
                    .chars()
                    .take(word_characters.end.0 - word_characters.start.0)
                    .enumerate()
                    .filter(|(index, _)| {
                        characters.contains(&CharacterCount(word_characters.start.0 + index))
                    })
                    .map(|(_, character)| character)
                    .collect();
                Some(piece).filter(|piece| !piece.is_empty())
            })
            .collect();
        pieces.join(" ")
    }

    pub(crate) fn word_under_cursor(&self) -> Option<String> {
        let cursor = self.view().cursor?;
        let page = self.view().page.unwrap();
        page.lines
            .iter()
            .flat_map(|line| &line.words)
            .find(|word| {
                word.characters_in_chapter
                    .as_ref()
                    .is_some_and(|word_characters| word_characters.contains(&cursor.start))
            })
            .map(|word| word.text.clone())
    }

    pub(crate) fn picture_under_cursor(&self) -> Option<String> {
        let cursor = self.view().cursor?;
        let page = self.view().page.unwrap();
        page.pictures()
            .find(|picture| picture.character_in_chapter == Some(cursor.start))
            .map(|picture| {
                picture
                    .href()
                    .and_then(|href| href.0.rsplit('/').next())
                    .unwrap_or(FRAME)
                    .to_string()
            })
    }

    pub(crate) fn character_under_cursor(&self) -> Option<String> {
        let cursor = self.view().cursor?;
        Some(self.characters_shown_among(&cursor))
    }

    pub(crate) fn selected_on_page(&self) -> Option<String> {
        let selection = self.view().selection?;
        Some(self.characters_shown_among(&selection))
    }
}
