use std::error::Error;
use std::time::{Duration, Instant};

use rustix::time::{ClockId, clock_gettime};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::present::{self, CompleteKind, CompleteMode, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, ImageFormat, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const SHARE_OF_THE_WIDTH_LEFT_OF_THE_SAMPLES: f32 = 0.2;
const SHARE_OF_THE_WIDTH_WITH_SAMPLES: f32 = 0.4;
const SAMPLED_COLUMNS: u16 = 40;
const PIXELS_BETWEEN_TWO_SAMPLED_ROWS: usize = 16;
const SHARE_OF_THE_HEIGHT_ABOVE_THE_COMMAND_BOX: f32 = 0.9;
const BYTES_OF_A_PIXEL: usize = 4;
const COLOUR_BYTES_OF_A_PIXEL: usize = 3;
const EVERY_PLANE: u32 = !0;
const KEYSYM_OF_ENTER: u32 = 0xff0d;
const KEYSYM_OF_ESCAPE: u32 = 0xff1b;
const KEYSYM_OF_SHIFT: u32 = 0xffe1;
const ADD_A_STATE: u32 = 1;
const SOURCE_IS_AN_APPLICATION: u32 = 1;
const NO_WINDOW: Window = 0;
const CURRENT_TIME: u32 = 0;
const CORE_KEYBOARD: u8 = 0;
const VERSION_OF_THE_PRESENT_EXTENSION: (u32, u32) = (1, 2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonotonicTime(Duration);

impl MonotonicTime {
    pub fn now() -> MonotonicTime {
        let time = clock_gettime(ClockId::Monotonic);
        MonotonicTime(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
    }

    pub fn since(self, earlier: MonotonicTime) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyToPress {
    Character(char),
    Enter,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeInPixels {
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameShown {
    pub at: MonotonicTime,
    last_request_before: u16,
}

#[derive(Debug, Clone, Eq)]
struct PartOfThePicture {
    request: u64,
    pixels: Vec<u8>,
}

impl PartialEq for PartOfThePicture {
    fn eq(&self, other: &PartOfThePicture) -> bool {
        self.pixels == other.pixels
    }
}

impl PartOfThePicture {
    fn saw(&self, frame: &FrameShown) -> bool {
        let requests_after_the_frame =
            (self.request as u16).wrapping_sub(frame.last_request_before) as i16;
        requests_after_the_frame > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureSamples {
    parts_in_the_order_read: Vec<PartOfThePicture>,
}

impl PictureSamples {
    fn count_of_parts_read_before(&self, frame: &FrameShown) -> usize {
        self.parts_in_the_order_read
            .iter()
            .take_while(|part| !part.saw(frame))
            .count()
    }

    pub fn parts_that_saw(
        &self,
        frame: &FrameShown,
        next_frame: Option<&FrameShown>,
    ) -> PartsOfAPicture {
        let end = next_frame.map_or(self.parts_in_the_order_read.len(), |next_frame| {
            self.count_of_parts_read_before(next_frame)
        });
        PartsOfAPicture(self.count_of_parts_read_before(frame).min(end)..end)
    }

    pub fn was_read_while_a_frame_came(&self, frames: &[FrameShown]) -> bool {
        frames.iter().any(|frame| {
            let parts_before = self.count_of_parts_read_before(frame);
            parts_before > 0 && parts_before < self.parts_in_the_order_read.len()
        })
    }

    pub fn is_of_one_colour_in(&self, parts: &PartsOfAPicture) -> bool {
        let mut pixels = self
            .parts_in_the_order_read
            .get(parts.0.clone())
            .unwrap_or_default()
            .iter()
            .flat_map(|part| part.pixels.as_chunks::<BYTES_OF_A_PIXEL>().0);
        let Some(first_pixel) = pixels.next() else {
            return true;
        };
        pixels
            .all(|pixel| pixel[..COLOUR_BYTES_OF_A_PIXEL] == first_pixel[..COLOUR_BYTES_OF_A_PIXEL])
    }

    pub fn differs_in(&self, parts: &PartsOfAPicture, other: &PictureSamples) -> bool {
        self.parts_in_the_order_read.get(parts.0.clone())
            != other.parts_in_the_order_read.get(parts.0.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartsOfAPicture(std::ops::Range<usize>);

impl PartsOfAPicture {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug, Clone, Copy)]
enum ShiftKey {
    Released,
    Held,
}

#[derive(Debug, Clone, Copy)]
struct KeyOfTheKeyboard {
    keycode: u8,
    shift: ShiftKey,
}

struct Atoms {
    client_list: u32,
    process_of_a_window: u32,
    active_window: u32,
    state: u32,
    fullscreen: u32,
}

pub struct XServer {
    connection: RustConnection,
    root: Window,
    atoms: Atoms,
    first_keycode: u8,
    keysyms_of_a_keycode: usize,
    keysyms: Vec<u32>,
}

impl XServer {
    pub fn connect() -> Result<XServer, Box<dyn Error>> {
        let (connection, screen_number) = x11rb::connect(None)?;
        let setup = connection.setup();
        let screen = setup
            .roots
            .get(screen_number)
            .ok_or("the X server has no screen")?;
        let root = screen.root;
        let first_keycode = setup.min_keycode;
        let keycode_count = setup.max_keycode - setup.min_keycode + 1;
        let mapping = connection
            .get_keyboard_mapping(first_keycode, keycode_count)?
            .reply()?;
        let atom = |name: &[u8]| -> Result<u32, Box<dyn Error>> {
            Ok(connection.intern_atom(false, name)?.reply()?.atom)
        };
        let atoms = Atoms {
            client_list: atom(b"_NET_CLIENT_LIST")?,
            process_of_a_window: atom(b"_NET_WM_PID")?,
            active_window: atom(b"_NET_ACTIVE_WINDOW")?,
            state: atom(b"_NET_WM_STATE")?,
            fullscreen: atom(b"_NET_WM_STATE_FULLSCREEN")?,
        };
        Ok(XServer {
            root,
            atoms,
            first_keycode,
            keysyms_of_a_keycode: usize::from(mapping.keysyms_per_keycode),
            keysyms: mapping.keysyms,
            connection,
        })
    }

    fn numbers_of_a_property(&self, window: Window, property: u32) -> Vec<u32> {
        self.connection
            .get_property(false, window, property, AtomEnum::ANY, 0, u32::MAX)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    fn windows_of_applications(&self) -> Vec<Window> {
        let listed_by_the_window_manager =
            self.numbers_of_a_property(self.root, self.atoms.client_list);
        if !listed_by_the_window_manager.is_empty() {
            return listed_by_the_window_manager;
        }
        self.connection
            .query_tree(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|tree| tree.children)
            .unwrap_or_default()
    }

    pub fn window_of(&self, process: ProcessId) -> Option<Window> {
        self.windows_of_applications().into_iter().find(|window| {
            self.numbers_of_a_property(*window, self.atoms.process_of_a_window)
                .first()
                .is_some_and(|owner| is_process_or_started_by(ProcessId(*owner), process))
        })
    }

    pub fn process_of(&self, window: Window) -> Option<ProcessId> {
        self.numbers_of_a_property(window, self.atoms.process_of_a_window)
            .first()
            .map(|process| ProcessId(*process))
    }

    pub fn size_of(&self, window: Window) -> Option<SizeInPixels> {
        let geometry = self.connection.get_geometry(window).ok()?.reply().ok()?;
        Some(SizeInPixels {
            width: geometry.width,
            height: geometry.height,
        })
    }

    pub fn ask_for_fullscreen(&self, window: Window) -> Result<(), Box<dyn Error>> {
        let request = ClientMessageEvent::new(
            32,
            window,
            self.atoms.state,
            [
                ADD_A_STATE,
                self.atoms.fullscreen,
                0,
                SOURCE_IS_AN_APPLICATION,
                0,
            ],
        );
        self.connection.send_event(
            false,
            self.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            request,
        )?;
        self.connection.flush()?;
        Ok(())
    }

    pub fn samples_of(&self, window: Window) -> Option<PictureSamples> {
        let size = self.size_of(window)?;
        let height = (f32::from(size.height) * SHARE_OF_THE_HEIGHT_ABOVE_THE_COMMAND_BOX) as u16;
        let left = (f32::from(size.width) * SHARE_OF_THE_WIDTH_LEFT_OF_THE_SAMPLES) as u16;
        let width = (f32::from(size.width) * SHARE_OF_THE_WIDTH_WITH_SAMPLES) as u16;
        let part_of_the_picture = |left: u16, top: u16, width: u16, height: u16| {
            self.connection
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    window,
                    left as i16,
                    top as i16,
                    width,
                    height,
                    EVERY_PLANE,
                )
                .ok()
        };
        let columns = (0..SAMPLED_COLUMNS).filter_map(|column| {
            part_of_the_picture(left + width / SAMPLED_COLUMNS * column, 0, 1, height)
        });
        let rows = (0..height)
            .step_by(PIXELS_BETWEEN_TWO_SAMPLED_ROWS)
            .filter_map(|top| part_of_the_picture(left, top, width, 1));
        let requests: Vec<_> = columns.chain(rows).collect();
        let mut parts_in_the_order_read = Vec::with_capacity(requests.len());
        for request in requests {
            parts_in_the_order_read.push(PartOfThePicture {
                request: request.sequence_number(),
                pixels: request.reply().ok()?.data,
            });
        }
        Some(PictureSamples {
            parts_in_the_order_read,
        })
    }

    pub fn watch_the_frames_of(&self, window: Window) -> Result<(), Box<dyn Error>> {
        let (major, minor) = VERSION_OF_THE_PRESENT_EXTENSION;
        self.connection
            .present_query_version(major, minor)?
            .reply()?;
        let id_of_the_watching = self.connection.generate_id()?;
        self.connection.present_select_input(
            id_of_the_watching,
            window,
            present::EventMask::COMPLETE_NOTIFY,
        )?;
        self.connection.flush()?;
        Ok(())
    }

    pub fn new_frames_of(&self, window: Window) -> Vec<FrameShown> {
        let mut frames = Vec::new();
        while let Ok(Some(event)) = self.connection.poll_for_event() {
            if let Event::PresentCompleteNotify(frame) = event
                && frame.window == window
                && frame.kind == CompleteKind::PIXMAP
                && frame.mode != CompleteMode::SKIP
            {
                frames.push(FrameShown {
                    at: MonotonicTime(Duration::from_micros(frame.ust)),
                    last_request_before: frame.sequence,
                });
            }
        }
        frames
    }

    pub fn has_another_window_the_keys(&self, window: Window) -> bool {
        self.numbers_of_a_property(self.root, self.atoms.active_window)
            .first()
            .is_some_and(|active| *active != NO_WINDOW && *active != window)
    }

    fn key_of_the_keyboard(&self, keysym: u32) -> Option<KeyOfTheKeyboard> {
        let keysyms_of_each_keycode = || {
            self.keysyms
                .chunks(self.keysyms_of_a_keycode.max(1))
                .zip(self.first_keycode..=u8::MAX)
        };
        let with_shift_released = keysyms_of_each_keycode()
            .find(|(keysyms, _)| keysyms.first() == Some(&keysym))
            .map(|(_, keycode)| KeyOfTheKeyboard {
                keycode,
                shift: ShiftKey::Released,
            });
        let with_shift_held = || {
            keysyms_of_each_keycode()
                .find(|(keysyms, _)| keysyms.get(1) == Some(&keysym))
                .map(|(_, keycode)| KeyOfTheKeyboard {
                    keycode,
                    shift: ShiftKey::Held,
                })
        };
        with_shift_released.or_else(with_shift_held)
    }

    fn send_to_the_keyboard(&self, kind_of_event: u8, keycode: u8) -> Result<(), Box<dyn Error>> {
        self.connection.xtest_fake_input(
            kind_of_event,
            keycode,
            CURRENT_TIME,
            self.root,
            0,
            0,
            CORE_KEYBOARD,
        )?;
        Ok(())
    }

    pub fn press(&self, key: KeyToPress) -> Result<MonotonicTime, Box<dyn Error>> {
        let keysym = match key {
            KeyToPress::Character(character) => u32::from(character),
            KeyToPress::Enter => KEYSYM_OF_ENTER,
            KeyToPress::Escape => KEYSYM_OF_ESCAPE,
        };
        let on_the_keyboard = self.key_of_the_keyboard(keysym).ok_or_else(|| {
            format!("the active keyboard layout has no key for {key:?}; switch to a Latin layout")
        })?;
        let shift = match on_the_keyboard.shift {
            ShiftKey::Held => Some(
                self.key_of_the_keyboard(KEYSYM_OF_SHIFT)
                    .ok_or("the keyboard has no Shift key")?,
            ),
            ShiftKey::Released => None,
        };
        if let Some(shift) = shift {
            self.send_to_the_keyboard(KEY_PRESS_EVENT, shift.keycode)?;
        }
        let pressed_at = MonotonicTime::now();
        self.send_to_the_keyboard(KEY_PRESS_EVENT, on_the_keyboard.keycode)?;
        self.connection.flush()?;
        self.send_to_the_keyboard(KEY_RELEASE_EVENT, on_the_keyboard.keycode)?;
        if let Some(shift) = shift {
            self.send_to_the_keyboard(KEY_RELEASE_EVENT, shift.keycode)?;
        }
        self.connection.flush()?;
        Ok(pressed_at)
    }
}

fn process_that_started(process: ProcessId) -> Option<ProcessId> {
    let status = std::fs::read_to_string(format!("/proc/{}/stat", process.0)).ok()?;
    let after_the_name = status.rsplit_once(')')?.1;
    after_the_name
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
        .map(ProcessId)
}

fn is_process_or_started_by(process: ProcessId, ancestor: ProcessId) -> bool {
    let mut current = Some(process);
    while let Some(process) = current.filter(|process| process.0 > 1) {
        if process == ancestor {
            return true;
        }
        current = process_that_started(process);
    }
    false
}

const PAUSE_OF_POLLING: Duration = Duration::from_millis(1);

pub fn wait_until<T>(patience: Duration, mut attempt: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(value) = attempt() {
            return Some(value);
        }
        if start.elapsed() > patience {
            return None;
        }
        std::thread::sleep(PAUSE_OF_POLLING);
    }
}
