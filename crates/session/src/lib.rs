mod book_strip;
mod box_mode;
pub mod boxes;
mod chapter_lengths;
mod command;
pub mod command_box;
mod config;
mod contents_box;
mod file_picker;
mod jump_list;
mod keys_box;
mod laying_out;
mod link_labels;
mod list_box;
mod mark;
mod mouse;
mod moving;
mod narrowed_rows;
mod open_book;
mod pending_keys;
mod percent;
mod position_box;
mod recent_books;
mod saved_state;
mod search;
mod shown_text;
mod view;
mod visual_mode;

use std::path::PathBuf;
use std::time::{Instant, SystemTime};

pub use content::WebAddress;
pub use laid_out_book::{
    FontFamiliesOfThePage, Match, SharedPage, ThreadCount, WorkOfLaidOutBooks,
};
use layout::Pixels;

pub use book_strip::{BookStrip, MarkOnTheStrip, Piece, PieceIndex};
use boxes::Boxes;
use command::BINDINGS_OF_NORMAL_MODE;
use command_box::CommandBox;
use config::Config;
pub use config::{
    Colour, ColoursOfATheme, FontFamiliesOfTheSystem, FontFamily, Settings, default_config_file,
};
pub use contents_box::{ContentsRow, TableOfContents};
pub use file_picker::{FilePickerBox, FileRow, KindOfFile};
pub use keys_box::{KeysBox, KeysBoxRow, KeysOfABinding};
pub use link_labels::LinkLabel;
use link_labels::LinkLabels;
use mouse::Mouse;
pub use mouse::PressCount;
pub use narrowed_rows::Narrowing;
use open_book::OpenBook;
use pending_keys::{PendingKeys, Pressed};
pub use percent::Percent;
pub use position_box::PositionBox;
pub use recent_books::{RecentBookRow, RecentBooksBox, StateMark};
use saved_state::{Cause, SavedState};
use serde::{Deserialize, Serialize};
pub use view::{Pictures, View, ViewChange};
use visual_mode::VisualMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    LastBook,
    Path(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    pub data: PathBuf,
    pub config: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHint {
    pub key: &'static str,
    pub what_the_key_does: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Control(char),
    Enter,
    Tab,
    Backspace,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Time {
    pub monotonic: Instant,
    pub wall_clock: SystemTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: Pixels,
    pub height: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointInTheWindow {
    pub left: Pixels,
    pub top: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    TowardsTheUser,
    AwayFromTheUser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyHeldWithTheWheel {
    None,
    Control,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotchCount(pub usize);

pub enum Event {
    Key(Key),
    WheelTurned {
        direction: WheelDirection,
        notches: NotchCount,
        held_key: KeyHeldWithTheWheel,
    },
    MousePressed {
        point: PointInTheWindow,
        press_count: PressCount,
    },
    MouseMovedWhilePressed(PointInTheWindow),
    MouseReleased(PointInTheWindow),
    Resized(WindowSize),
    Wake,
    CloseRequested,
}

pub struct Response {
    pub should_quit: bool,
    pub should_toggle_fullscreen: bool,
    pub wake_at: Option<Instant>,
    pub web_address_to_open: Option<WebAddress>,
    pub text_to_copy: Option<String>,
    pub view_change: ViewChange,
}

#[derive(Default)]
pub(crate) struct RequestsToTheWindow {
    pub(crate) should_quit: bool,
    pub(crate) should_toggle_fullscreen: bool,
    pub(crate) wake_at: Option<Instant>,
    pub(crate) web_address_to_open: Option<WebAddress>,
    pub(crate) text_to_copy: Option<String>,
}

pub struct Session {
    now: Time,
    open_book: Option<OpenBook>,
    is_last_book_awaiting_page: bool,
    boxes: Boxes,
    command_box: CommandBox,
    link_labels: Option<LinkLabels>,
    visual_mode: Option<VisualMode>,
    mouse: Mouse,
    pending_keys: PendingKeys,
    window_size: Option<WindowSize>,
    work_of_laid_out_books: WorkOfLaidOutBooks,
    text_size: Pixels,
    theme: Theme,
    config: Config,
    saved_state: SavedState,
}

impl Session {
    pub fn start(
        start: Start,
        folders: &Folders,
        font_families: FontFamiliesOfTheSystem,
        work_of_laid_out_books: WorkOfLaidOutBooks,
        now: Time,
    ) -> Session {
        let saved_state = SavedState::in_folder(&folders.data);
        let (config, mistake) = Config::read_in(&folders.config, font_families);
        let for_all_books = saved_state.for_all_books();
        let mut session = Session {
            now,
            open_book: None,
            is_last_book_awaiting_page: false,
            boxes: Boxes::default(),
            command_box: CommandBox::default(),
            link_labels: None,
            visual_mode: None,
            mouse: Mouse::default(),
            pending_keys: PendingKeys::default(),
            window_size: None,
            work_of_laid_out_books,
            text_size: for_all_books.text_size,
            theme: for_all_books.theme,
            config,
            saved_state,
        };
        if let Some(mistake) = mistake {
            session.show_mistake_of_the_config_file(&mistake);
        }
        match start {
            Start::Path(path) => session.start_with(&path),
            Start::LastBook => session.start_with_the_last_book(),
        }
        session
    }

    pub fn handle(&mut self, event: Event, now: Time) -> Response {
        let view_before = self.view();
        let requests = self.respond_to(event, now);
        Response {
            should_quit: requests.should_quit,
            should_toggle_fullscreen: requests.should_toggle_fullscreen,
            wake_at: requests.wake_at,
            web_address_to_open: requests.web_address_to_open,
            text_to_copy: requests.text_to_copy,
            view_change: if self.view() == view_before {
                ViewChange::Unchanged
            } else {
                ViewChange::Changed
            },
        }
    }

    fn respond_to(&mut self, event: Event, now: Time) -> RequestsToTheWindow {
        self.now = now;
        let is_key = matches!(event, Event::Key(_));
        if is_key {
            self.command_box.clear();
            self.boxes.hide_position_box();
        }
        let mut response = match event {
            Event::Key(key) if self.command_box.is_taking_text() => self.press_in_command_mode(key),
            Event::Key(key) if self.boxes.is_taking_keys() => self.press_in_box_mode(key),
            Event::Key(key) if self.link_labels.is_some() => self.press_in_link_mode(key),
            Event::Key(key) if self.visual_mode.is_some() => self.press_in_visual_mode(key),
            Event::Key(key) => self.press_in_normal_mode(key),
            Event::MousePressed { point, press_count } => self.press_mouse(point, press_count),
            Event::MouseMovedWhilePressed(point) => {
                let gesture = self.mouse.move_to(point);
                self.respond_to_gesture(gesture)
            }
            Event::MouseReleased(point) => {
                let gesture = self.mouse.release(point);
                self.respond_to_gesture(gesture)
            }
            Event::WheelTurned {
                direction,
                notches,
                held_key,
            } => self.turn_the_wheel(direction, notches, held_key),
            Event::CloseRequested => RequestsToTheWindow {
                should_quit: true,
                ..RequestsToTheWindow::default()
            },
            Event::Resized(window_size) => self.resize(window_size),
            Event::Wake => RequestsToTheWindow::default(),
        };
        if response.should_quit {
            self.write_saved_state();
            return response;
        }
        let cause = if is_key { Cause::Key } else { Cause::Other };
        response.wake_at = self.save_after_event(cause);
        response
    }

    fn is_the_page_under_a_box(&self) -> bool {
        self.command_box.is_taking_text() || self.boxes.is_taking_keys()
    }

    fn press_in_normal_mode(&mut self, key: Key) -> RequestsToTheWindow {
        match self.pending_keys.press(key, &BINDINGS_OF_NORMAL_MODE) {
            Pressed::Action {
                action: command,
                count,
                typed,
            } => self.run_or_show_the_mistake(command, count, typed),
            Pressed::MoreKeysToCome | Pressed::Nothing => RequestsToTheWindow::default(),
        }
    }
}

#[cfg(test)]
mod test_session;
