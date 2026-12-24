use std::collections::BTreeSet;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use content::CharacterCount;
use gpui::{
    AppContext, HeadlessAppContext, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, Size,
    WindowHandle, point, px, size,
};
use image::{Rgba, RgbaImage};
use laid_out_book::ThreadCount;
use lege::Window;
use lege::installed_fonts::InstalledFonts;
use session::config::{FontFamily, SystemFontFamilies};
use session::file_picker::FileKind;
use session::narrowed_rows::Narrowing;
use session::position_box::Inside;
use session::recent_books::StateMark;
use session::settings_box::Tab;
use session::system_fonts::{LetterWidths, SystemFonts};
use session::{
    BookEdge, Folders, Session, Start, Theme, Time, boxes, command_box, keys_box, mark_list,
};

use crate::{test_book, test_folder};

const WINDOW_WIDTH: Pixels = px(900.0);
const WINDOW_HEIGHT: Pixels = px(700.0);
const PIXELS_IN_PICTURE_PER_PIXEL: f32 = 2.0;
const LINES_PER_WHEEL_NOTCH: f32 = 3.0;
const FALLBACK_FONT_FAMILY: &str = "Literata";
const SHIPPED_FONT_FAMILIES: [&str; 3] = ["Inter", "JetBrains Mono", "Literata"];
const CONFIG_FILE_NAME: &str = "config.toml";
const NO_WORKER: ThreadCount = ThreadCount(0);
const LONGER_THAN_BOX_OPENS: Duration = Duration::from_millis(150);

fn first_start_folders() -> Folders {
    Folders {
        data: test_folder::empty(),
        config: test_folder::empty(),
    }
}

struct FontsOfTests {
    installed: InstalledFonts,
}

impl SystemFonts for FontsOfTests {
    fn families(&self) -> SystemFontFamilies {
        self.installed.families()
    }

    fn families_with(
        &self,
        characters: &BTreeSet<char>,
        letter_widths: LetterWidths,
    ) -> Vec<FontFamily> {
        self.installed
            .families_with(characters, letter_widths)
            .into_iter()
            .filter(|family| SHIPPED_FONT_FAMILIES.contains(&family.0.as_str()))
            .collect()
    }
}

pub struct TestWindow {
    cx: HeadlessAppContext,
    handle: WindowHandle<Window>,
    start: Start,
    data_folder: PathBuf,
    config_folder: PathBuf,
}

impl TestWindow {
    pub fn open(test_book_name: &str) -> TestWindow {
        TestWindow::start(Start::Path(test_book::zipped(test_book_name)))
    }

    pub fn open_in_window_of(window_size: Size<Pixels>, test_book_name: &str) -> TestWindow {
        TestWindow::start_in_window_of(
            window_size,
            Start::Path(test_book::zipped(test_book_name)),
            first_start_folders(),
        )
    }

    pub fn open_in_window_with_config_file(
        window_size: Size<Pixels>,
        test_book_name: &str,
        text: &str,
    ) -> TestWindow {
        let folders = first_start_folders();
        fs::write(folders.config.join(CONFIG_FILE_NAME), text).unwrap();
        let start = Start::Path(test_book::zipped(test_book_name));
        TestWindow::start_in_window_of(window_size, start, folders)
    }

    pub fn animated(mut self) -> TestWindow {
        self.cx.update(|cx| cx.set_reduce_motion(false));
        self.settle();
        self
    }

    pub fn start(start: Start) -> TestWindow {
        TestWindow::start_at(start, first_start_folders())
    }

    pub fn start_with_config_file(start: Start, text: &str) -> TestWindow {
        let folders = first_start_folders();
        fs::write(folders.config.join(CONFIG_FILE_NAME), text).unwrap();
        TestWindow::start_at(start, folders)
    }

    pub fn start_again(&self) -> TestWindow {
        TestWindow::start_at(self.start.clone(), self.folders())
    }

    pub fn start_again_with(&self, start: Start) -> TestWindow {
        TestWindow::start_at(start, self.folders())
    }

    pub fn write_config_file(&self, text: &str) {
        fs::write(self.config_folder.join(CONFIG_FILE_NAME), text).unwrap();
    }

    pub fn config_file_text(&self) -> String {
        fs::read_to_string(self.config_folder.join(CONFIG_FILE_NAME)).unwrap()
    }

    fn folders(&self) -> Folders {
        Folders {
            data: self.data_folder.clone(),
            config: self.config_folder.clone(),
        }
    }

    fn start_at(start: Start, folders: Folders) -> TestWindow {
        TestWindow::start_in_window_of(size(WINDOW_WIDTH, WINDOW_HEIGHT), start, folders)
    }

    fn start_in_window_of(window_size: Size<Pixels>, start: Start, folders: Folders) -> TestWindow {
        let text_system = Arc::new(gpui_wgpu::CosmicTextSystem::new(FALLBACK_FONT_FAMILY));
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(|cx| lege::fonts::load(cx));
        cx.update(|cx| cx.set_reduce_motion(true));
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let system_fonts = FontsOfTests {
            installed: cx.update(|cx| InstalledFonts::of(cx)),
        };
        let resources = cx.update(|cx| lege::laid_out_book_resources(cx, NO_WORKER));
        let session = Session::start(
            start.clone(),
            &folders,
            Box::new(system_fonts),
            resources,
            now,
        );
        let handle = cx
            .open_window(window_size, |window, cx| {
                cx.new(|cx| Window::new(session, window, cx))
            })
            .unwrap();
        let mut window = TestWindow {
            cx,
            handle,
            start,
            data_folder: folders.data,
            config_folder: folders.config,
        };
        window.settle();
        window
    }

    pub fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx
            .update_window(self.handle.into(), |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            })
            .ok();
        self.settle();
    }

    pub fn type_keys(&mut self, keys: &'static str) {
        for key in keys.split_inclusive(|_: char| true) {
            self.press(if key == " " { SPACE_KEY_NAME } else { key });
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
                .update_window(self.handle.into(), |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .ok();
            self.settle();
        }
    }

    pub fn open_typed_path(&mut self, path: &Path) {
        self.type_text(&format!(":open {}", path.display()));
        self.press("enter");
    }

    fn point_on_word(&mut self, text: &str) -> Point<Pixels> {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let page = this.read(cx).view().page.unwrap();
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
                .update_window(self.handle.into(), |_, window, cx| {
                    window.dispatch_event(event, cx);
                })
                .ok();
            self.settle();
        }
    }

    pub fn click_on_word(&mut self, text: &str) {
        let position = self.point_on_word(text);
        self.send_mouse_events(vec![
            mouse_down(position, FIRST_PRESS),
            mouse_up(position, FIRST_PRESS),
        ]);
    }

    fn picture_middle(&mut self, number_on_page: usize) -> Point<Pixels> {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let page = this.read(cx).view().page.unwrap();
                let picture = page.pictures().nth(number_on_page).unwrap();
                point(
                    px((picture.left + picture.width / 2.0).0),
                    px((picture.top + picture.height / 2.0).0),
                )
            })
            .unwrap()
    }

    pub fn colour_in_picture_middle(&mut self, number_on_page: usize) -> Rgba<u8> {
        let middle = self.picture_middle(number_on_page) * PIXELS_IN_PICTURE_PER_PIXEL;
        let window_picture = self.picture();
        *window_picture.get_pixel(f32::from(middle.x) as u32, f32::from(middle.y) as u32)
    }

    pub fn click_on_picture(&mut self, number_on_page: usize) {
        let position = self.picture_middle(number_on_page);
        self.send_mouse_events(vec![
            mouse_down(position, FIRST_PRESS),
            mouse_up(position, FIRST_PRESS),
        ]);
    }

    pub fn double_click_on_word(&mut self, text: &str) {
        let position = self.point_on_word(text);
        self.send_mouse_events(vec![
            mouse_down(position, FIRST_PRESS),
            mouse_up(position, FIRST_PRESS),
            mouse_down(position, SECOND_PRESS),
            mouse_up(position, SECOND_PRESS),
        ]);
    }

    pub fn drag_from_word_to_word(&mut self, pressed: &str, released: &str) {
        let press_position = self.point_on_word(pressed);
        let release_position = self.point_on_word(released);
        self.send_mouse_events(vec![
            mouse_down(press_position, FIRST_PRESS),
            PlatformInput::MouseMove(MouseMoveEvent {
                position: release_position,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }),
            mouse_up(release_position, FIRST_PRESS),
        ]);
    }

    pub fn copied_text(&mut self) -> Option<String> {
        self.cx
            .update(|cx| cx.read_from_clipboard().and_then(|copied| copied.text()))
    }

    pub fn cursor(&mut self) -> Option<Range<CharacterCount>> {
        self.cx
            .read_window(&self.handle, |this, cx| this.read(cx).view().cursor)
            .unwrap()
    }

    pub fn word_under_cursor(&mut self) -> Option<String> {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let view = this.read(cx).view();
                let cursor = view.cursor?;
                view.page?
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .find(|word| {
                        word.characters_in_chapter
                            .as_ref()
                            .is_some_and(|word_characters| word_characters.contains(&cursor.start))
                    })
                    .map(|word| word.text.clone())
            })
            .unwrap()
    }

    pub fn selected_words(&mut self) -> Option<String> {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let view = this.read(cx).view();
                let selection = view.selection?;
                let page = view.page?;
                let words: Vec<&str> = page
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .filter(|word| {
                        word.characters_in_chapter
                            .as_ref()
                            .is_some_and(|word_characters| {
                                word_characters.start < selection.end
                                    && selection.start < word_characters.end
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
            .read_window(&self.handle, |this, cx| {
                this.read(cx)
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

    pub fn wait_until_box_is_open(&mut self) {
        self.wait(LONGER_THAN_BOX_OPENS);
    }

    pub fn asks_for_next_frame(&mut self) -> bool {
        self.cx
            .update_window(self.handle.into(), |_, window, cx| {
                window.simulate_next_frame(cx) > 0
            })
            .unwrap()
    }

    pub fn theme(&mut self) -> Theme {
        self.cx
            .read_window(&self.handle, |this, cx| this.read(cx).view().settings.theme)
            .unwrap()
    }

    pub fn title(&mut self) -> String {
        self.cx
            .read_window(&self.handle, |this, cx| this.read(cx).view().title)
            .unwrap()
    }

    pub fn turn_wheel(&mut self, notches_away_from_user: f32, modifiers: Modifiers) {
        let lines = notches_away_from_user * LINES_PER_WHEEL_NOTCH;
        self.scroll(ScrollDelta::Lines(point(0.0, lines)), modifiers);
    }

    pub fn turn_wheel_with_shift(&mut self, notches_away_from_user: f32) {
        let lines = notches_away_from_user * LINES_PER_WHEEL_NOTCH;
        self.scroll(ScrollDelta::Lines(point(lines, 0.0)), Modifiers::shift());
    }

    pub fn move_two_fingers_left(&mut self, distance: Pixels, drift: Pixels) {
        self.scroll(
            ScrollDelta::Pixels(point(-distance, drift)),
            Modifiers::default(),
        );
    }

    fn scroll(&mut self, delta: ScrollDelta, modifiers: Modifiers) {
        let scrolled = PlatformInput::Scroll(ScrollEvent {
            position: point(WINDOW_WIDTH / 2.0, WINDOW_HEIGHT / 2.0),
            delta,
            modifiers,
            ..ScrollEvent::default()
        });
        self.send_mouse_events(vec![scrolled]);
    }

    pub fn word_left(&mut self, text: &str) -> Pixels {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let page = this.read(cx).view().page.unwrap();
                let words = page.lines.iter().flat_map(|line| &line.words);
                let left = words.clone().find(|word| word.text == text).unwrap().left;
                px(left.0)
            })
            .unwrap()
    }

    pub fn tallest_line_height(&mut self) -> content::Pixels {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let page = this.read(cx).view().page.unwrap();
                page.lines
                    .iter()
                    .map(|line| line.height)
                    .fold(content::Pixels::ZERO, content::Pixels::max)
            })
            .unwrap()
    }

    pub fn has_saved_state(&self) -> bool {
        self.data_folder
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some())
    }

    pub fn words(&mut self) -> String {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let view = this.read(cx).view();
                let mut words = String::new();
                for hint in view.empty_window_hints.unwrap_or_default() {
                    words.push_str(&format!("{}  {}\n", hint.key, hint.effect));
                }
                if view.page.is_some() {
                    words.push_str("a page\n");
                }
                match view.command_box {
                    Some(command_box::View::Command { typed, completion }) => {
                        words.push_str(&format!("command box: {typed}[{completion}]\n"));
                    }
                    Some(command_box::View::Error {
                        typed: Some(typed),
                        reason,
                    }) => {
                        words.push_str(&format!("command box: {typed}, error: {reason}\n"));
                    }
                    Some(command_box::View::Error {
                        typed: None,
                        reason,
                    }) => {
                        words.push_str(&format!("command box, error: {reason}\n"));
                    }
                    Some(command_box::View::Match {
                        typed,
                        number,
                        count,
                    }) => {
                        words.push_str(&format!(
                            "command box: {typed}, match {number} of {count}\n"
                        ));
                    }
                    Some(command_box::View::Message { words: message }) => {
                        words.push_str(&format!("command box, message: {message}\n"));
                    }
                    None => {}
                }
                match view.shown_box {
                    Some(boxes::View::TableOfContents(table_of_contents)) => {
                        words.push_str("table of contents\n");
                        words.push_str(&book_edge_words(&table_of_contents.book_edge));
                        for row in &table_of_contents.shown_rows {
                            words.push_str(&format!(
                                "{} {}{}{}\n",
                                if row.is_selected { ">" } else { " " },
                                "  ".repeat(row.level.0),
                                row.name.text,
                                if row.leads_to_chapter { "" } else { ", grey" }
                            ));
                        }
                    }
                    Some(boxes::View::Position(position_box)) => {
                        match &position_box.inside {
                            Inside::Place {
                                percent,
                                chapter_name,
                            } => {
                                words.push_str(&format!(
                                    "position box: {}, {percent}\n",
                                    chapter_name.text
                                ));
                            }
                            Inside::Marks(mark_list) => {
                                words.push_str("position box with marks\n");
                                words.push_str(&mark_list_words(mark_list));
                            }
                        }
                        words.push_str(&book_edge_words(&position_box.book_edge));
                    }
                    Some(boxes::View::RecentBooks(recent_books)) => {
                        words.push_str("recent books\n");
                        words.push_str(&narrowing_words(recent_books.narrowing));
                        for row in &recent_books.shown_rows {
                            let state_mark = match row.state_mark {
                                StateMark::NotStarted => "not started".to_string(),
                                StateMark::ReadTo { percent } => format!("read to {percent}"),
                                StateMark::Finished => "finished".to_string(),
                                StateMark::Moved => "moved".to_string(),
                            };
                            words.push_str(&format!(
                                "{} {}, {state_mark}\n",
                                row_sign(row.is_selected),
                                row.name.text
                            ));
                        }
                    }
                    Some(boxes::View::FilePicker(file_picker)) => {
                        words.push_str(&format!("file picker in {}\n", file_picker.folder));
                        words.push_str(&narrowing_words(file_picker.narrowing));
                        for row in &file_picker.shown_rows {
                            words.push_str(&format!(
                                "{} {}{}\n",
                                row_sign(row.is_selected),
                                row.name,
                                match row.kind {
                                    FileKind::Folder => "/",
                                    FileKind::Book => "",
                                }
                            ));
                        }
                    }
                    Some(boxes::View::Settings(settings_box)) => {
                        words.push_str("settings box\n");
                        for tab in Tab::ALL {
                            words.push_str(&match tab == settings_box.open_tab {
                                true => format!("[{}] ", tab.name()),
                                false => format!("{} ", tab.name()),
                            });
                        }
                        words.push('\n');
                        for row in &settings_box.rows {
                            words.push_str(&format!("{} {}", row_sign(row.is_selected), row.name));
                            if let Some(narrowing) = &row.narrowing {
                                words.push_str(&format!(" /{}", narrowing.typed));
                            }
                            for choice in row.book_choice.iter().chain(&row.choices) {
                                words.push_str(&match choice.is_chosen {
                                    true => format!(" [{}]", choice.name),
                                    false => format!(" {}", choice.name),
                                });
                            }
                            words.push('\n');
                        }
                    }
                    Some(boxes::View::Keys(keys_box)) => {
                        words.push_str("keys box\n");
                        words.push_str(&narrowing_words(keys_box.narrowing));
                        for row in &keys_box.shown_rows {
                            match row {
                                keys_box::Row::GroupName(name) => {
                                    words.push_str(&format!("{name}\n"));
                                }
                                keys_box::Row::Keys { keys, effect } => {
                                    let squares: Vec<String> = keys
                                        .iter()
                                        .map(|binding_keys| {
                                            format!(
                                                "[{}]{}",
                                                binding_keys.square_text,
                                                if binding_keys.is_followed_by_mark_letter {
                                                    " letter"
                                                } else {
                                                    ""
                                                }
                                            )
                                        })
                                        .collect();
                                    words.push_str(&format!("  {}  {effect}\n", squares.join(" ")));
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
            .update_window(self.handle.into(), |_, window, _| window.is_fullscreen())
            .unwrap()
    }

    pub fn is_open(&mut self) -> bool {
        self.cx.update(|cx| !cx.windows().is_empty())
    }

    pub fn page_lines(&mut self) -> String {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let view = this.read(cx).view();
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
                for picture in page.pictures() {
                    text.push_str(&format!(
                        "top {:>4} from {:>4} to {:>4}  picture {} high, {}\n",
                        picture.top.0.round(),
                        picture.left.0.round(),
                        (picture.left + picture.width).0.round(),
                        picture.height.0.round(),
                        picture.href().map_or("frame", |href| href.0.as_str())
                    ));
                }
                text
            })
            .unwrap()
    }

    pub fn specimen_words(&mut self) -> String {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let Some(boxes::View::Settings(settings_box)) = this.read(cx).view().shown_box
                else {
                    return String::new();
                };
                let Some(page) = settings_box.specimen.page() else {
                    return String::new();
                };
                let words: Vec<&str> = page
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .map(|word| word.text.as_str())
                    .collect();
                words.join(" ")
            })
            .unwrap()
    }

    pub fn highlighted_matches(&mut self) -> Vec<String> {
        self.cx
            .read_window(&self.handle, |this, cx| {
                let view = this.read(cx).view();
                let Some(page) = view.page else {
                    return Vec::new();
                };
                view.matches_on_page
                    .iter()
                    .map(|found| {
                        let words: Vec<&str> = page
                            .lines
                            .iter()
                            .flat_map(|line| &line.words)
                            .filter(|word| {
                                word.characters_in_chapter
                                    .as_ref()
                                    .is_some_and(|word_characters| {
                                        word_characters.start < found.characters.end
                                            && found.characters.start < word_characters.end
                                    })
                            })
                            .map(|word| word.text.as_str())
                            .collect();
                        let is_current = view.current_match.as_ref() == Some(found);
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

    pub fn picture(&mut self) -> RgbaImage {
        self.cx.capture_screenshot(self.handle.into()).unwrap()
    }

    pub fn accent_pixel_count(&mut self) -> usize {
        self.pixel_count_of(DARK_ACCENT)
    }

    pub fn grey_text_pixel_count(&mut self) -> usize {
        self.pixel_count_of(DARK_GREY_TEXT)
    }

    fn pixel_count_of(&mut self, colour: [u8; 4]) -> usize {
        self.picture()
            .pixels()
            .filter(|pixel| pixel.0 == colour)
            .count()
    }

    pub fn light_pixel_share(&mut self) -> f32 {
        let picture = self.picture();
        let light_pixel_count = picture
            .pixels()
            .filter(|pixel| pixel.0[0] > LIGHT_CHANNEL_THRESHOLD)
            .count();
        light_pixel_count as f32 / (picture.width() * picture.height()) as f32
    }

    fn settle(&mut self) {
        for _ in 0..DRAWS_TO_SETTLE {
            self.cx.run_until_parked();
            self.cx
                .update_window(self.handle.into(), |_, window, cx| {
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

fn row_sign(is_selected: bool) -> &'static str {
    if is_selected { ">" } else { " " }
}

fn narrowing_words(narrowing: Option<Narrowing>) -> String {
    match narrowing {
        Some(narrowing) => format!(
            "narrowed by: {}{}\n",
            narrowing.typed,
            if narrowing.is_being_typed { "|" } else { "" }
        ),
        None => String::new(),
    }
}

fn mark_list_words(mark_list: &mark_list::View) -> String {
    let mut words = String::new();
    if mark_list.hides_rows_above {
        words.push_str("more above\n");
    }
    for row in &mark_list.shown_rows {
        words.push_str(&format!(
            "{} {}, {}\n",
            row.letter, row.chapter_name.text, row.percent
        ));
    }
    if mark_list.hides_rows_below {
        words.push_str("more below\n");
    }
    words
}

fn book_edge_words(book_edge: &BookEdge) -> String {
    let pieces: Vec<String> = book_edge
        .pieces
        .iter()
        .map(|piece| {
            let read = if piece.read_share >= 1.0 {
                " read".to_string()
            } else if piece.read_share > 0.0 {
                format!(" read {:.0}%", piece.read_share * PERCENT_PER_WHOLE)
            } else {
                String::new()
            };
            format!(
                "{:.0}%{read}{}",
                piece.book_share * PERCENT_PER_WHOLE,
                if piece.is_selected { " selected" } else { "" }
            )
        })
        .collect();
    let mut words = format!("book edge: {}\n", pieces.join(" | "));
    for mark in &book_edge.marks {
        words.push_str(&format!(
            "mark {} in piece {} at {:.0}%\n",
            mark.letter,
            mark.piece.0 + 1,
            mark.piece_share * PERCENT_PER_WHOLE
        ));
    }
    words
}

const SPACE_KEY_NAME: &str = "space";
const FIRST_PRESS: usize = 1;
const SECOND_PRESS: usize = 2;
const PERCENT_PER_WHOLE: f32 = 100.0;
const DRAWS_TO_SETTLE: usize = 3;
const LIGHT_CHANNEL_THRESHOLD: u8 = 0x80;
const DARK_ACCENT: [u8; 4] = [0xe0, 0xa4, 0x58, 0xff];
const DARK_GREY_TEXT: [u8; 4] = [0x91, 0x97, 0xa1, 0xff];
