pub mod book_edge;
mod book_look;
mod box_mode;
pub mod boxes;
mod chapter_lengths;
mod command;
pub mod command_box;
pub mod config;
pub mod contents_box;
pub mod file_picker;
mod interface_scale;
mod jump_list;
pub mod keys_box;
mod laying_out;
pub mod link_labels;
mod list_box;
mod mark;
pub mod mark_list;
pub mod mouse;
mod moving;
mod named_value;
pub mod narrowed_rows;
mod offered_fonts;
mod open_book;
mod pending_keys;
mod percent;
pub mod position_box;
pub mod recent_books;
mod replaced_file;
mod saved_state;
mod search;
mod setting;
pub mod settings_box;
mod shown_text;
pub mod system_fonts;
pub mod view;
mod visual_mode;
mod write_timer;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use content::WebAddress;
use layout::Pixels;

pub use book_edge::BookEdge;
use boxes::Boxes;
use command_box::CommandBox;
use config::Config;
pub use interface_scale::InterfaceScale;
use link_labels::LinkLabels;
use mark_list::MarkList;
use mouse::{Mouse, PressCount};
use open_book::OpenBook;
use pending_keys::{PendingKeys, Pressed};
pub use percent::Percent;
use saved_state::SavedState;
use system_fonts::SystemFonts;
pub use view::View;
use visual_mode::VisualMode;
use write_timer::{Cause, NextWrite, Unsaved, WriteTimer};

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
    pub effect: &'static str,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: Pixels,
    pub height: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowPoint {
    pub left: Pixels,
    pub top: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    TowardsUser,
    AwayFromUser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldKey {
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
        held_key: HeldKey,
    },
    WheelTurnedSideways {
        rightwards: Pixels,
    },
    MousePressed {
        point: WindowPoint,
        press_count: PressCount,
    },
    MouseMovedWhilePressed(WindowPoint),
    MouseReleased(WindowPoint),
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
    pub view_change: view::Change,
}

#[derive(Default)]
pub(crate) struct WindowRequests {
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
    mark_list: MarkList,
    window_size: Option<WindowSize>,
    laid_out_book_resources: laid_out_book::Resources,
    system_fonts: Rc<dyn SystemFonts>,
    config: Config,
    saved_state: SavedState,
    write_timer: WriteTimer,
}

impl Session {
    pub fn start(
        start: Start,
        folders: &Folders,
        system_fonts: Box<dyn SystemFonts>,
        laid_out_book_resources: laid_out_book::Resources,
        now: Time,
    ) -> Session {
        let saved_state = SavedState::in_folder(&folders.data);
        let (config, mistake) = Config::read_in(&folders.config, system_fonts.families());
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
            mark_list: MarkList::default(),
            window_size: None,
            laid_out_book_resources,
            system_fonts: Rc::from(system_fonts),
            config,
            saved_state,
            write_timer: WriteTimer::default(),
        };
        if let Some(mistake) = mistake {
            session.show_config_mistake(&mistake);
        }
        match start {
            Start::Path(path) => session.start_with(&path),
            Start::LastBook => session.start_with_last_book(),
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
                view::Change::Unchanged
            } else {
                view::Change::Changed
            },
        }
    }

    fn respond_to(&mut self, event: Event, now: Time) -> WindowRequests {
        self.now = now;
        let is_key = matches!(event, Event::Key(_));
        if is_key {
            self.command_box.clear();
            self.boxes.hide_position_box();
        }
        let mut requests = match event {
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
            Event::MouseReleased(point) => self.release_mouse(point),
            Event::WheelTurned {
                direction,
                notches,
                held_key,
            } => self.turn_wheel(direction, notches, held_key),
            Event::WheelTurnedSideways { rightwards } => self.turn_wheel_sideways(rightwards),
            Event::CloseRequested => WindowRequests {
                should_quit: true,
                ..WindowRequests::default()
            },
            Event::Resized(window_size) => self.resize(window_size),
            Event::Wake => WindowRequests::default(),
        };
        if requests.should_quit {
            self.write_saved_state();
            self.config.save();
            return requests;
        }
        let cause = if is_key { Cause::Key } else { Cause::Other };
        requests.wake_at = self.save_after_event(cause);
        self.tell_why_change_was_not_saved();
        requests
    }

    fn save_after_event(&mut self, cause: Cause) -> Option<Instant> {
        let unsaved = match self.is_saved_state_unsaved() || self.config.is_waiting_for_save() {
            true => Unsaved::Something,
            false => Unsaved::Nothing,
        };
        match self
            .write_timer
            .after_event(self.now.monotonic, cause, unsaved)
        {
            NextWrite::None => None,
            NextWrite::Now => {
                self.write_saved_state();
                if self.config.is_waiting_for_save() {
                    self.config.save();
                }
                None
            }
            NextWrite::At(due) => Some(due),
        }
    }

    fn is_page_covered(&self) -> bool {
        self.command_box.is_taking_text() || self.boxes.is_taking_keys()
    }

    fn press_in_normal_mode(&mut self, key: Key) -> WindowRequests {
        if self.is_mark_list_shown()
            && let Some(motion) = mark_list::motion_of(key)
        {
            self.scroll_mark_list(motion, None);
            return WindowRequests::default();
        }
        self.mark_list = MarkList::default();
        match self.pending_keys.press(key, &command::NORMAL_MODE_BINDINGS) {
            Pressed::Action {
                action: command,
                count,
                typed,
            } => self.run_or_show_mistake(command, count, typed),
            Pressed::MoreKeysToCome | Pressed::Nothing => WindowRequests::default(),
        }
    }
}

#[cfg(test)]
mod test_session;
