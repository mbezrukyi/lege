use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use content::CharacterCount;
use gpui::{
    AppContext, HeadlessAppContext, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    WindowHandle, point, px, size,
};
use image::RgbaImage;
use lege::ReaderWindow;
use session::{
    BookStrip, ByHand, CommandBox, Folders, KeysBoxRow, KindOfFile, Narrowing, PieceOfWork,
    Session, ShownBox, Start, StateMark, Theme, Time,
};

use crate::{test_book, test_folder};

const WINDOW_WIDTH: f32 = 900.0;
const WINDOW_HEIGHT: f32 = 700.0;
const LINES_OF_A_NOTCH_OF_THE_WHEEL: f32 = 3.0;
const FALLBACK_FONT_FAMILY: &str = "Literata";
const NAME_OF_THE_CONFIG_FILE: &str = "config.toml";

fn folders_of_a_first_start() -> Folders {
    Folders {
        data: test_folder::empty(),
        config: test_folder::empty(),
    }
}

pub struct TestReader {
    cx: HeadlessAppContext,
    window: WindowHandle<ReaderWindow>,
    work_of_laid_out_books: Arc<ByHand>,
    start: Start,
    data_folder: PathBuf,
    config_folder: PathBuf,
}

impl TestReader {
    pub fn open(test_book_name: &str) -> TestReader {
        TestReader::start(Start::Path(test_book::zipped(test_book_name)))
    }

    pub fn start(start: Start) -> TestReader {
        TestReader::start_at(start, folders_of_a_first_start())
    }

    pub fn start_with_config_file(start: Start, text: &str) -> TestReader {
        let folders = folders_of_a_first_start();
        fs::write(folders.config.join(NAME_OF_THE_CONFIG_FILE), text).unwrap();
        TestReader::start_at(start, folders)
    }

    pub fn start_again(&self) -> TestReader {
        TestReader::start_at(self.start.clone(), self.folders())
    }

    pub fn start_again_with(&self, start: Start) -> TestReader {
        TestReader::start_at(start, self.folders())
    }

    pub fn write_config_file(&self, text: &str) {
        fs::write(self.config_folder.join(NAME_OF_THE_CONFIG_FILE), text).unwrap();
    }

    fn folders(&self) -> Folders {
        Folders {
            data: self.data_folder.clone(),
            config: self.config_folder.clone(),
        }
    }

    fn start_at(start: Start, folders: Folders) -> TestReader {
        let text_system = Arc::new(gpui_wgpu::CosmicTextSystem::new(FALLBACK_FONT_FAMILY));
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(|cx| lege::load_fonts(cx));
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let font_families = cx.update(|cx| lege::font_families_of_the_system(cx));
        let work_of_laid_out_books = Arc::new(ByHand::default());
        let (work, signals) =
            cx.update(|cx| lege::work_of_laid_out_books(cx, work_of_laid_out_books.clone()));
        let session = Session::start(start.clone(), &folders, font_families, work, now);
        let window = cx
            .open_window(size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), |window, cx| {
                cx.new(|cx| ReaderWindow::new(session, signals, window, cx))
            })
            .unwrap();
        let mut reader = TestReader {
            cx,
            window,
            work_of_laid_out_books,
            start,
            data_folder: folders.data,
            config_folder: folders.config,
        };
        reader.settle();
        reader
    }

    pub fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx
            .update_window(self.window.into(), |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            })
            .ok();
        self.settle();
    }

    pub fn type_keys(&mut self, keys: &'static str) {
        for key in keys.split_inclusive(|_: char| true) {
            self.press(if key == " " {
                NAME_OF_THE_SPACE_KEY
            } else {
                key
            });
        }
    }

    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let keystroke = Keystroke {
                modifiers: Modifiers::default(),
                key: character.to_string(),
                key_char: Some(character.to_string()),
            };
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .ok();
            self.settle();
        }
    }

    pub fn open_by_its_typed_path(&mut self, path: &Path) {
        self.type_text(&format!(":open {}", path.display()));
        self.press("enter");
    }

    fn middle_of_the_word(&mut self, text: &str) -> Point<Pixels> {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let page = reader.read(cx).view().page.unwrap();
                page.lines
                    .iter()
                    .find_map(|line| {
                        let word = line.words.iter().find(|word| word.text == text)?;
                        Some(point(
                            px((word.left + word.width / 2.0).0),
                            px((line.top + line.height / 2.0).0),
                        ))
                    })
                    .unwrap()
            })
            .unwrap()
    }

    fn send_mouse_events(&mut self, events: Vec<PlatformInput>) {
        for event in events {
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.dispatch_event(event, cx);
                })
                .ok();
            self.settle();
        }
    }

    pub fn click_on_the_word(&mut self, text: &str) {
        let position = self.middle_of_the_word(text);
        self.send_mouse_events(vec![
            mouse_down(position, FIRST_PRESS),
            mouse_up(position, FIRST_PRESS),
        ]);
    }

    pub fn double_click_on_the_word(&mut self, text: &str) {
        let position = self.middle_of_the_word(text);
        self.send_mouse_events(vec![
            mouse_down(position, FIRST_PRESS),
            mouse_up(position, FIRST_PRESS),
            mouse_down(position, SECOND_PRESS),
            mouse_up(position, SECOND_PRESS),
        ]);
    }

    pub fn drag_from_the_word_to_the_word(&mut self, pressed: &str, released: &str) {
        let position_of_the_press = self.middle_of_the_word(pressed);
        let position_of_the_release = self.middle_of_the_word(released);
        self.send_mouse_events(vec![
            mouse_down(position_of_the_press, FIRST_PRESS),
            PlatformInput::MouseMove(MouseMoveEvent {
                position: position_of_the_release,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }),
            mouse_up(position_of_the_release, FIRST_PRESS),
        ]);
    }

    pub fn copied_text(&mut self) -> Option<String> {
        self.cx
            .update(|cx| cx.read_from_clipboard().and_then(|copied| copied.text()))
    }

    pub fn cursor(&mut self) -> Option<Range<CharacterCount>> {
        self.cx
            .read_window(&self.window, |reader, cx| reader.read(cx).view().cursor)
            .unwrap()
    }

    pub fn word_under_the_cursor(&mut self) -> Option<String> {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let cursor = view.cursor?;
                view.page?
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .find(|word| {
                        word.characters_of_the_chapter
                            .as_ref()
                            .is_some_and(|of_word| of_word.contains(&cursor.start))
                    })
                    .map(|word| word.text.clone())
            })
            .unwrap()
    }

    pub fn selected_words(&mut self) -> Option<String> {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let selection = view.selection?;
                let words: Vec<&str> = view
                    .page?
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .filter(|word| {
                        word.characters_of_the_chapter
                            .as_ref()
                            .is_some_and(|of_word| {
                                of_word.start < selection.end && selection.start < of_word.end
                            })
                    })
                    .map(|word| word.text.as_str())
                    .collect();
                Some(words.join(" "))
            })
            .unwrap()
    }

    pub fn link_labels(&mut self) -> Vec<String> {
        self.cx
            .read_window(&self.window, |reader, cx| {
                reader
                    .read(cx)
                    .view()
                    .link_labels
                    .unwrap_or_default()
                    .iter()
                    .map(|link_label| link_label.letters.clone())
                    .collect()
            })
            .unwrap()
    }

    pub fn wait(&mut self, duration: Duration) {
        self.cx.advance_clock(duration);
        self.settle();
    }

    pub fn theme(&mut self) -> Theme {
        self.cx
            .read_window(&self.window, |reader, cx| reader.read(cx).view().theme)
            .unwrap()
    }

    pub fn title(&mut self) -> String {
        self.cx
            .read_window(&self.window, |reader, cx| {
                reader.read(cx).view().title.to_string()
            })
            .unwrap()
    }

    pub fn turn_the_wheel(&mut self, notches_away_from_the_user: f32, modifiers: Modifiers) {
        let turned = PlatformInput::Scroll(ScrollEvent {
            position: point(px(WINDOW_WIDTH / 2.0), px(WINDOW_HEIGHT / 2.0)),
            delta: ScrollDelta::Lines(point(
                0.0,
                notches_away_from_the_user * LINES_OF_A_NOTCH_OF_THE_WHEEL,
            )),
            modifiers,
            ..ScrollEvent::default()
        });
        self.send_mouse_events(vec![turned]);
    }

    pub fn height_of_the_tallest_line(&mut self) -> f32 {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let page = reader.read(cx).view().page.unwrap();
                page.lines
                    .iter()
                    .map(|line| line.height.0)
                    .fold(0.0, f32::max)
            })
            .unwrap()
    }

    pub fn has_saved_state(&self) -> bool {
        self.data_folder
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some())
    }

    pub fn words_of_the_window(&mut self) -> String {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let mut words = String::new();
                for hint in view.hints_of_the_empty_window.unwrap_or_default() {
                    words.push_str(&format!("{}  {}\n", hint.key, hint.what_the_key_does));
                }
                if view.page.is_some() {
                    words.push_str("a page\n");
                }
                match view.command_box {
                    Some(CommandBox::Command {
                        typed,
                        rest_of_the_name,
                    }) => {
                        words.push_str(&format!("command box: {typed}[{rest_of_the_name}]\n"));
                    }
                    Some(CommandBox::Error {
                        typed: Some(typed),
                        reason,
                    }) => {
                        words.push_str(&format!("command box: {typed}, error: {reason}\n"));
                    }
                    Some(CommandBox::Error {
                        typed: None,
                        reason,
                    }) => {
                        words.push_str(&format!("command box, error: {reason}\n"));
                    }
                    Some(CommandBox::Search {
                        typed,
                        number_of_the_current_match,
                        match_count,
                    }) => {
                        words.push_str(&format!(
                            "command box: {typed}, match {number_of_the_current_match} of {match_count}\n"
                        ));
                    }
                    Some(CommandBox::Message { words: message }) => {
                        words.push_str(&format!("command box, message: {message}\n"));
                    }
                    None => {}
                }
                match view.shown_box {
                    Some(ShownBox::TableOfContents(table_of_contents)) => {
                        words.push_str("table of contents\n");
                        words.push_str(&words_of_the_book_strip(&table_of_contents.book_strip));
                        for row in &table_of_contents.shown_rows {
                            words.push_str(&format!(
                                "{} {}{}\n",
                                if row.is_selected { ">" } else { " " },
                                "  ".repeat(row.level.0),
                                row.name
                            ));
                        }
                    }
                    Some(ShownBox::Position(position_box)) => {
                        words.push_str(&format!(
                            "position box: {}, {}\n",
                            position_box.chapter_name,
                            position_box
                                .percent
                                .map_or("no percent".to_string(), |percent| format!("{percent}%"))
                        ));
                        words.push_str(&words_of_the_book_strip(&position_box.book_strip));
                    }
                    Some(ShownBox::RecentBooks(recent_books)) => {
                        words.push_str("recent books\n");
                        words.push_str(&words_of_the_narrowing(recent_books.narrowing));
                        for row in &recent_books.shown_rows {
                            let state_mark = match row.state_mark {
                                StateMark::NotStarted => "not started".to_string(),
                                StateMark::ReadTo { percent } => format!("read to {percent}%"),
                                StateMark::Finished => "finished".to_string(),
                                StateMark::Moved => "moved".to_string(),
                            };
                            words.push_str(&format!(
                                "{} {}, {state_mark}\n",
                                sign_of_a_row(row.is_selected),
                                row.name
                            ));
                        }
                    }
                    Some(ShownBox::FilePicker(file_picker)) => {
                        words.push_str(&format!("file picker in {}\n", file_picker.folder));
                        words.push_str(&words_of_the_narrowing(file_picker.narrowing));
                        for row in &file_picker.shown_rows {
                            words.push_str(&format!(
                                "{} {}{}\n",
                                sign_of_a_row(row.is_selected),
                                row.name,
                                match row.kind {
                                    KindOfFile::Folder => "/",
                                    KindOfFile::Book => "",
                                }
                            ));
                        }
                    }
                    Some(ShownBox::Keys(keys_box)) => {
                        words.push_str("keys box\n");
                        words.push_str(&words_of_the_narrowing(keys_box.narrowing));
                        for row in &keys_box.shown_rows {
                            match row {
                                KeysBoxRow::GroupName(name) => {
                                    words.push_str(&format!("{name}\n"));
                                }
                                KeysBoxRow::Keys {
                                    keys,
                                    what_the_keys_do,
                                } => {
                                    let squares: Vec<String> = keys
                                        .iter()
                                        .map(|keys_of_a_binding| {
                                            format!(
                                                "[{}]{}",
                                                keys_of_a_binding.in_the_square,
                                                if keys_of_a_binding
                                                    .is_followed_by_the_letter_of_a_mark
                                                {
                                                    " letter"
                                                } else {
                                                    ""
                                                }
                                            )
                                        })
                                        .collect();
                                    words.push_str(&format!(
                                        "  {}  {what_the_keys_do}\n",
                                        squares.join(" ")
                                    ));
                                }
                            }
                        }
                    }
                    None => {}
                }
                if let Some(pending_key_and_count) = view.pending_key_and_count {
                    words.push_str(&format!("pending key: {pending_key_and_count}\n"));
                }
                words
            })
            .unwrap()
    }

    pub fn is_fullscreen(&mut self) -> bool {
        self.cx
            .update_window(self.window.into(), |_, window, _| window.is_fullscreen())
            .unwrap()
    }

    pub fn is_open(&mut self) -> bool {
        self.cx.update(|cx| !cx.windows().is_empty())
    }

    pub fn lines_of_the_page(&mut self) -> String {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let Some(page) = view.page else {
                    return "no page".to_string();
                };
                let mut text = String::new();
                for line in &page.lines {
                    let words: Vec<&str> =
                        line.words.iter().map(|word| word.text.as_str()).collect();
                    let left = line.words.first().map_or(0.0, |word| word.left.0);
                    let right = line
                        .words
                        .last()
                        .map_or(0.0, |word| (word.left + word.width).0);
                    text.push_str(&format!(
                        "top {:>4} from {:>4} to {:>4}  {}\n",
                        line.top.0.round(),
                        left.round(),
                        right.round(),
                        words.join(" ")
                    ));
                }
                for horizontal_rule in &page.horizontal_rules {
                    text.push_str(&format!(
                        "centre {:>4} from {:>4} to {:>4}  horizontal rule\n",
                        horizontal_rule.vertical_centre.0.round(),
                        horizontal_rule.left.0.round(),
                        (horizontal_rule.left + horizontal_rule.width).0.round()
                    ));
                }
                for picture in &page.pictures {
                    text.push_str(&format!(
                        "top {:>4} from {:>4} to {:>4}  picture {} high, {}\n",
                        picture.top.0.round(),
                        picture.left.0.round(),
                        (picture.left + picture.width).0.round(),
                        picture.height.0.round(),
                        picture.href.0
                    ));
                }
                text
            })
            .unwrap()
    }

    pub fn width_of_the_only_horizontal_rule(&mut self) -> usize {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let horizontal_rules = &view.page.unwrap().horizontal_rules;
                assert_eq!(horizontal_rules.len(), 1);
                horizontal_rules[0].width.0.round() as usize
            })
            .unwrap()
    }

    pub fn marked_matches(&mut self) -> Vec<String> {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let Some(page) = view.page else {
                    return Vec::new();
                };
                view.matches_on_the_page
                    .iter()
                    .map(|found| {
                        let words: Vec<&str> = page
                            .lines
                            .iter()
                            .flat_map(|line| &line.words)
                            .filter(|word| {
                                word.characters_of_the_chapter
                                    .as_ref()
                                    .is_some_and(|of_word| {
                                        of_word.start < found.characters.end
                                            && found.characters.start < of_word.end
                                    })
                            })
                            .map(|word| word.text.as_str())
                            .collect();
                        let is_current = view.current_match == Some(found);
                        format!(
                            "{}{}",
                            words.join(" "),
                            if is_current { ", current" } else { "" }
                        )
                    })
                    .collect()
            })
            .unwrap()
    }

    pub fn picture_of_the_window(&mut self) -> RgbaImage {
        self.cx.capture_screenshot(self.window.into()).unwrap()
    }

    pub fn pixel_count_of_the_accent(&mut self) -> usize {
        self.pixel_count_of(DARK_ACCENT)
    }

    pub fn pixel_count_of_the_grey_text(&mut self) -> usize {
        self.pixel_count_of(DARK_GREY_TEXT)
    }

    fn pixel_count_of(&mut self, colour: [u8; 4]) -> usize {
        self.picture_of_the_window()
            .pixels()
            .filter(|pixel| pixel.0 == colour)
            .count()
    }

    pub fn share_of_pixels_lighter_than_the_ground(&mut self) -> f32 {
        let picture = self.picture_of_the_window();
        let light = picture
            .pixels()
            .filter(|pixel| pixel.0[0] > LIGHT_CHANNEL_THRESHOLD)
            .count();
        light as f32 / (picture.width() * picture.height()) as f32
    }

    fn settle(&mut self) {
        for _ in 0..DRAWS_TO_SETTLE {
            self.cx.run_until_parked();
            while self.work_of_laid_out_books.do_the_next_piece_of_work() == PieceOfWork::Done {
                self.cx.run_until_parked();
            }
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.draw(cx).clear(cx);
                })
                .ok();
        }
        self.cx.run_until_parked();
    }
}

fn mouse_down(position: Point<Pixels>, click_count: usize) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count,
        first_mouse: false,
    })
}

fn mouse_up(position: Point<Pixels>, click_count: usize) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count,
    })
}

fn sign_of_a_row(is_selected: bool) -> &'static str {
    if is_selected { ">" } else { " " }
}

fn words_of_the_narrowing(narrowing: Option<Narrowing<'_>>) -> String {
    match narrowing {
        Some(narrowing) => format!(
            "narrowed by: {}{}\n",
            narrowing.typed,
            if narrowing.is_being_typed { "|" } else { "" }
        ),
        None => String::new(),
    }
}

fn words_of_the_book_strip(book_strip: &BookStrip) -> String {
    let pieces: Vec<String> = book_strip
        .pieces
        .iter()
        .map(|piece| {
            format!(
                "{:.0}%{}{}",
                piece.share_of_the_book * WHOLE_IN_PERCENT,
                if piece.holds_the_place { " place" } else { "" },
                if piece.is_selected { " selected" } else { "" }
            )
        })
        .collect();
    let mut words = format!("book strip: {}\n", pieces.join(" | "));
    for mark in &book_strip.marks {
        words.push_str(&format!(
            "mark {} in piece {} at {:.0}%\n",
            mark.letter,
            mark.piece.0 + 1,
            mark.share_of_the_piece * WHOLE_IN_PERCENT
        ));
    }
    words
}

const NAME_OF_THE_SPACE_KEY: &str = "space";
const FIRST_PRESS: usize = 1;
const SECOND_PRESS: usize = 2;
const WHOLE_IN_PERCENT: f32 = 100.0;
const DRAWS_TO_SETTLE: usize = 3;
const LIGHT_CHANNEL_THRESHOLD: u8 = 0x80;
const DARK_ACCENT: [u8; 4] = [0xe0, 0xa4, 0x58, 0xff];
const DARK_GREY_TEXT: [u8; 4] = [0x91, 0x97, 0xa1, 0xff];
