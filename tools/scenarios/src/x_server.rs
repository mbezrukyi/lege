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

const WIDTH_SHARE_BEFORE_SAMPLES: f32 = 0.2;
const WIDTH_SHARE_WITH_SAMPLES: f32 = 0.4;
const SAMPLED_COLUMNS: u16 = 40;
const SAMPLED_ROW_DISTANCE: Pixels = Pixels(16);
const HEIGHT_SHARE_ABOVE_COMMAND_BOX: f32 = 0.9;
const CHANNELS_PER_PIXEL: usize = 4;
const COLOUR_CHANNELS_PER_PIXEL: usize = 3;
const EVERY_PLANE: u32 = !0;
const ENTER_KEYSYM: u32 = 0xff0d;
const ESCAPE_KEYSYM: u32 = 0xff1b;
const TAB_KEYSYM: u32 = 0xff09;
const SHIFT_KEYSYM: u32 = 0xffe1;
const ADD_STATE: u32 = 1;
const APPLICATION_SOURCE: u32 = 1;
const NO_WINDOW: Window = 0;
const CURRENT_TIME: u32 = 0;
const CORE_KEYBOARD: u8 = 0;
const PRESENT_EXTENSION_VERSION: (u32, u32) = (1, 2);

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
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pixels(pub u16);

impl Pixels {
    fn share(self, share: f32) -> Pixels {
        Pixels((f32::from(self.0) * share) as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    pub width: Pixels,
    pub height: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameShown {
    pub at: MonotonicTime,
    last_request_before: u16,
}

#[derive(Debug, Clone, Eq)]
struct PicturePart {
    request: u64,
    pixels: Vec<u8>,
}

impl PartialEq for PicturePart {
    fn eq(&self, other: &PicturePart) -> bool {
        self.pixels == other.pixels
    }
}

impl PicturePart {
    fn saw(&self, frame: &FrameShown) -> bool {
        let requests_after_frame =
            (self.request as u16).wrapping_sub(frame.last_request_before) as i16;
        requests_after_frame > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureSamples {
    parts: Vec<PicturePart>,
}

impl PictureSamples {
    fn part_count_before(&self, frame: &FrameShown) -> usize {
        self.parts
            .iter()
            .take_while(|part| !part.saw(frame))
            .count()
    }

    pub fn parts_that_saw(&self, frame: &FrameShown, next_frame: Option<&FrameShown>) -> PartRange {
        let end = next_frame.map_or(self.parts.len(), |next_frame| {
            self.part_count_before(next_frame)
        });
        PartRange(self.part_count_before(frame).min(end)..end)
    }

    pub fn was_read_while_frame_came(&self, frames: &[FrameShown]) -> bool {
        frames.iter().any(|frame| {
            let parts_before = self.part_count_before(frame);
            parts_before > 0 && parts_before < self.parts.len()
        })
    }

    pub fn has_one_colour_in(&self, parts: &PartRange) -> bool {
        let mut pixels = self
            .parts
            .get(parts.0.clone())
            .unwrap_or_default()
            .iter()
            .flat_map(|part| part.pixels.as_chunks::<CHANNELS_PER_PIXEL>().0);
        let Some(first_pixel) = pixels.next() else {
            return true;
        };
        pixels.all(|pixel| {
            pixel[..COLOUR_CHANNELS_PER_PIXEL] == first_pixel[..COLOUR_CHANNELS_PER_PIXEL]
        })
    }

    pub fn differs_in(&self, parts: &PartRange, other: &PictureSamples) -> bool {
        self.parts.get(parts.0.clone()) != other.parts.get(parts.0.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartRange(std::ops::Range<usize>);

impl PartRange {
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
struct KeyboardKey {
    keycode: u8,
    shift: ShiftKey,
}

struct Atoms {
    client_list: u32,
    window_process: u32,
    active_window: u32,
    state: u32,
    fullscreen: u32,
}

pub struct XServer {
    connection: RustConnection,
    root: Window,
    atoms: Atoms,
    first_keycode: u8,
    keysyms_per_keycode: usize,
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
            window_process: atom(b"_NET_WM_PID")?,
            active_window: atom(b"_NET_ACTIVE_WINDOW")?,
            state: atom(b"_NET_WM_STATE")?,
            fullscreen: atom(b"_NET_WM_STATE_FULLSCREEN")?,
        };
        Ok(XServer {
            root,
            atoms,
            first_keycode,
            keysyms_per_keycode: usize::from(mapping.keysyms_per_keycode),
            keysyms: mapping.keysyms,
            connection,
        })
    }

    fn property_numbers(&self, window: Window, property: u32) -> Vec<u32> {
        self.connection
            .get_property(false, window, property, AtomEnum::ANY, 0, u32::MAX)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    fn application_windows(&self) -> Vec<Window> {
        let managed_windows = self.property_numbers(self.root, self.atoms.client_list);
        if !managed_windows.is_empty() {
            return managed_windows;
        }
        self.connection
            .query_tree(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|tree| tree.children)
            .unwrap_or_default()
    }

    pub fn window_of(&self, process: ProcessId) -> Option<Window> {
        self.application_windows().into_iter().find(|window| {
            self.property_numbers(*window, self.atoms.window_process)
                .first()
                .is_some_and(|owner| is_process_or_started_by(ProcessId(*owner), process))
        })
    }

    pub fn process_of(&self, window: Window) -> Option<ProcessId> {
        self.property_numbers(window, self.atoms.window_process)
            .first()
            .map(|process| ProcessId(*process))
    }

    pub fn size_of(&self, window: Window) -> Option<WindowSize> {
        let geometry = self.connection.get_geometry(window).ok()?.reply().ok()?;
        Some(WindowSize {
            width: Pixels(geometry.width),
            height: Pixels(geometry.height),
        })
    }

    pub fn ask_for_fullscreen(&self, window: Window) -> Result<(), Box<dyn Error>> {
        let request = ClientMessageEvent::new(
            32,
            window,
            self.atoms.state,
            [ADD_STATE, self.atoms.fullscreen, 0, APPLICATION_SOURCE, 0],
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
        let height = size.height.share(HEIGHT_SHARE_ABOVE_COMMAND_BOX);
        let left = size.width.share(WIDTH_SHARE_BEFORE_SAMPLES);
        let width = size.width.share(WIDTH_SHARE_WITH_SAMPLES);
        let picture_part = |left: Pixels, top: Pixels, width: Pixels, height: Pixels| {
            self.connection
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    window,
                    left.0 as i16,
                    top.0 as i16,
                    width.0,
                    height.0,
                    EVERY_PLANE,
                )
                .ok()
        };
        let columns = (0..SAMPLED_COLUMNS).filter_map(|column| {
            picture_part(
                Pixels(left.0 + width.0 / SAMPLED_COLUMNS * column),
                Pixels(0),
                Pixels(1),
                height,
            )
        });
        let rows = (0..height.0)
            .step_by(usize::from(SAMPLED_ROW_DISTANCE.0))
            .filter_map(|top| picture_part(left, Pixels(top), width, Pixels(1)));
        let requests: Vec<_> = columns.chain(rows).collect();
        let mut parts = Vec::with_capacity(requests.len());
        for request in requests {
            parts.push(PicturePart {
                request: request.sequence_number(),
                pixels: request.reply().ok()?.data,
            });
        }
        Some(PictureSamples { parts })
    }

    pub fn watch_frames_of(&self, window: Window) -> Result<(), Box<dyn Error>> {
        let (major, minor) = PRESENT_EXTENSION_VERSION;
        self.connection
            .present_query_version(major, minor)?
            .reply()?;
        let watch_id = self.connection.generate_id()?;
        self.connection.present_select_input(
            watch_id,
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

    pub fn is_other_window_active(&self, window: Window) -> bool {
        self.property_numbers(self.root, self.atoms.active_window)
            .first()
            .is_some_and(|active| *active != NO_WINDOW && *active != window)
    }

    fn keyboard_key(&self, keysym: u32) -> Option<KeyboardKey> {
        let keysyms_by_keycode = || {
            self.keysyms
                .chunks(self.keysyms_per_keycode.max(1))
                .zip(self.first_keycode..=u8::MAX)
        };
        let with_shift_released = keysyms_by_keycode()
            .find(|(keysyms, _)| keysyms.first() == Some(&keysym))
            .map(|(_, keycode)| KeyboardKey {
                keycode,
                shift: ShiftKey::Released,
            });
        let with_shift_held = || {
            keysyms_by_keycode()
                .find(|(keysyms, _)| keysyms.get(1) == Some(&keysym))
                .map(|(_, keycode)| KeyboardKey {
                    keycode,
                    shift: ShiftKey::Held,
                })
        };
        with_shift_released.or_else(with_shift_held)
    }

    fn send_to_keyboard(&self, event_kind: u8, keycode: u8) -> Result<(), Box<dyn Error>> {
        self.connection.xtest_fake_input(
            event_kind,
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
            KeyToPress::Enter => ENTER_KEYSYM,
            KeyToPress::Escape => ESCAPE_KEYSYM,
            KeyToPress::Tab => TAB_KEYSYM,
        };
        let keyboard_key = self.keyboard_key(keysym).ok_or_else(|| {
            format!("the active keyboard layout has no key for {key:?}; switch to a Latin layout")
        })?;
        let shift = match keyboard_key.shift {
            ShiftKey::Held => Some(
                self.keyboard_key(SHIFT_KEYSYM)
                    .ok_or("the keyboard has no Shift key")?,
            ),
            ShiftKey::Released => None,
        };
        if let Some(shift) = shift {
            self.send_to_keyboard(KEY_PRESS_EVENT, shift.keycode)?;
        }
        let pressed_at = MonotonicTime::now();
        self.send_to_keyboard(KEY_PRESS_EVENT, keyboard_key.keycode)?;
        self.connection.flush()?;
        self.send_to_keyboard(KEY_RELEASE_EVENT, keyboard_key.keycode)?;
        if let Some(shift) = shift {
            self.send_to_keyboard(KEY_RELEASE_EVENT, shift.keycode)?;
        }
        self.connection.flush()?;
        Ok(pressed_at)
    }
}

fn process_that_started(process: ProcessId) -> Option<ProcessId> {
    let status = std::fs::read_to_string(format!("/proc/{}/stat", process.0)).ok()?;
    let after_name = status.rsplit_once(')')?.1;
    after_name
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

const POLLING_PAUSE: Duration = Duration::from_millis(1);

pub fn wait_until<T>(patience: Duration, mut attempt: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(value) = attempt() {
            return Some(value);
        }
        if start.elapsed() > patience {
            return None;
        }
        std::thread::sleep(POLLING_PAUSE);
    }
}
