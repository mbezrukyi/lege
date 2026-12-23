use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use x11rb::protocol::xproto::Window;

use crate::x_server::{
    FrameShown, KeyToPress, MonotonicTime, PartRange, PictureSamples, ProcessId, WindowSize,
    XServer, wait_until,
};

const DATA_HOME_VARIABLE: &str = "XDG_DATA_HOME";
const CONFIG_HOME_VARIABLE: &str = "XDG_CONFIG_HOME";
const PATIENCE_FOR_WINDOW: Duration = Duration::from_secs(20);
const PATIENCE_FOR_FIRST_PAGE: Duration = Duration::from_secs(5);
const PATIENCE_FOR_KEYBOARD: Duration = Duration::from_secs(2);
const PATIENCE_FOR_KEY: Duration = Duration::from_secs(5);
const PATIENCE_FOR_END: Duration = Duration::from_secs(60);
const PATIENCE_FOR_STILL_PICTURE: Duration = Duration::from_secs(10);
const STILL_PICTURE_TIME: Duration = Duration::from_millis(150);
const SCREEN_FRAME: Duration = Duration::from_micros(6250);
const FRAME_SHIFT_STEP: Duration = Duration::from_micros(1618);
const QUIT_KEY: char = 'q';

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

pub struct RunFolder {
    path: PathBuf,
}

impl RunFolder {
    pub fn empty() -> Result<RunFolder, Box<dyn Error>> {
        let path = std::env::temp_dir().join(format!(
            "lege-scenarios-{}-{}",
            std::process::id(),
            FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path)?;
        Ok(RunFolder { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.path).ok();
    }
}

#[derive(Debug, Clone)]
pub struct ProgramToStart {
    pub lege: PathBuf,
    pub programs_around_lege: Vec<String>,
}

impl ProgramToStart {
    fn command(&self) -> Command {
        match self.programs_around_lege.split_first() {
            Some((program, arguments)) => {
                let mut command = Command::new(program);
                command.args(arguments).arg(&self.lege);
                command
            }
            None => Command::new(&self.lege),
        }
    }
}

enum AwaitedPicture {
    ShownAt(MonotonicTime),
    NotShown { frames_after_earliest: usize },
}

impl AwaitedPicture {
    fn shown_at(&self) -> Option<MonotonicTime> {
        match self {
            AwaitedPicture::ShownAt(shown_at) => Some(*shown_at),
            AwaitedPicture::NotShown { .. } => None,
        }
    }
}

fn words_for_change(has_picture_changed: bool) -> &'static str {
    if has_picture_changed {
        "differs from the picture before the key"
    } else {
        "is still the picture before the key"
    }
}

struct KeyAndPicture {
    pressed_at: MonotonicTime,
    shown_at: MonotonicTime,
}

pub struct RunningLege<'a> {
    x_server: &'a XServer,
    process: Child,
    window: Window,
    started_at: MonotonicTime,
    first_page_at: Option<MonotonicTime>,
    keys_pressed: u32,
}

impl Drop for RunningLege<'_> {
    fn drop(&mut self) {
        self.process.kill().ok();
        self.process.wait().ok();
    }
}

impl<'a> RunningLege<'a> {
    pub fn start(
        x_server: &'a XServer,
        program: &ProgramToStart,
        book: Option<&Path>,
        run_folder: &RunFolder,
    ) -> Result<RunningLege<'a>, Box<dyn Error>> {
        let mut command = program.command();
        command
            .args(book)
            .env(DATA_HOME_VARIABLE, run_folder.path().join("data"))
            .env(CONFIG_HOME_VARIABLE, run_folder.path().join("config"))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let started_at = MonotonicTime::now();
        let process = command.spawn()?;
        let process_id = ProcessId(process.id());
        let mut lege = RunningLege {
            x_server,
            process,
            window: 0,
            started_at,
            first_page_at: None,
            keys_pressed: 0,
        };
        lege.window = wait_until(PATIENCE_FOR_WINDOW, || x_server.window_of(process_id))
            .ok_or("lege opened no window")?;
        x_server.watch_frames_of(lege.window)?;
        lege.first_page_at = lege
            .wait_for_picture_after(started_at, PATIENCE_FOR_FIRST_PAGE, |picture, parts| {
                !picture.has_one_colour_in(parts)
            })
            .shown_at();
        Ok(lege)
    }

    fn new_frames_since(&self, earliest: MonotonicTime) -> impl Iterator<Item = FrameShown> {
        self.x_server
            .new_frames_of(self.window)
            .into_iter()
            .filter(move |frame| frame.at >= earliest)
    }

    fn wait_for_picture_after(
        &self,
        earliest: MonotonicTime,
        patience: Duration,
        mut is_awaited_picture: impl FnMut(&PictureSamples, &PartRange) -> bool,
    ) -> AwaitedPicture {
        let mut frames_not_yet_read: Vec<FrameShown> = Vec::new();
        let mut frames_after_earliest = 0;
        let shown_at = wait_until(patience, || {
            let frames_before = frames_not_yet_read.len();
            frames_not_yet_read.extend(self.new_frames_since(earliest));
            frames_after_earliest += frames_not_yet_read.len() - frames_before;
            if frames_not_yet_read.is_empty() {
                return None;
            }
            let picture = self.x_server.samples_of(self.window)?;
            let frames_before = frames_not_yet_read.len();
            frames_not_yet_read.extend(self.new_frames_since(earliest));
            frames_after_earliest += frames_not_yet_read.len() - frames_before;
            let mut frames_read = 0;
            for (index, frame) in frames_not_yet_read.iter().enumerate() {
                let parts = picture.parts_that_saw(frame, frames_not_yet_read.get(index + 1));
                if parts.is_empty() {
                    continue;
                }
                if is_awaited_picture(&picture, &parts) {
                    return Some(frame.at);
                }
                frames_read = index + 1;
            }
            frames_not_yet_read.drain(..frames_read);
            None
        });
        match shown_at {
            Some(shown_at) => AwaitedPicture::ShownAt(shown_at),
            None => AwaitedPicture::NotShown {
                frames_after_earliest,
            },
        }
    }

    fn picture_between_two_frames(&self) -> Result<PictureSamples, Box<dyn Error>> {
        wait_until(PATIENCE_FOR_KEY, || {
            let picture = self.x_server.samples_of(self.window)?;
            let frames = self.x_server.new_frames_of(self.window);
            (!picture.was_read_while_frame_came(&frames)).then_some(picture)
        })
        .ok_or_else(|| "the window of lege cannot be read".into())
    }

    pub fn time_from_start_to_first_page(&self) -> Result<Duration, Box<dyn Error>> {
        let first_page_at = self
            .first_page_at
            .ok_or("the window showed no page in time")?;
        Ok(first_page_at.since(self.started_at))
    }

    pub fn process_id(&self) -> ProcessId {
        self.x_server
            .process_of(self.window)
            .unwrap_or(ProcessId(self.process.id()))
    }

    pub fn window_size(&self) -> Option<WindowSize> {
        self.x_server.size_of(self.window)
    }

    pub fn fill_screen(&mut self) -> Result<(), Box<dyn Error>> {
        self.x_server.ask_for_fullscreen(self.window)?;
        self.wait_for_still_picture();
        Ok(())
    }

    pub fn wait_for_still_picture(&self) {
        let mut last_samples = self.x_server.samples_of(self.window);
        let mut last_change = Instant::now();
        wait_until(PATIENCE_FOR_STILL_PICTURE, || {
            let samples = self.x_server.samples_of(self.window);
            if samples != last_samples {
                last_samples = samples;
                last_change = Instant::now();
            }
            (last_change.elapsed() > STILL_PICTURE_TIME).then_some(())
        });
    }

    pub fn shows_new_picture_after(&mut self, key: KeyToPress) -> Result<bool, Box<dyn Error>> {
        let picture_before = self.x_server.samples_of(self.window);
        self.press(key)?;
        self.wait_for_still_picture();
        Ok(self.x_server.samples_of(self.window) != picture_before)
    }

    fn press(&mut self, key: KeyToPress) -> Result<MonotonicTime, Box<dyn Error>> {
        let is_lege_active = wait_until(PATIENCE_FOR_KEYBOARD, || {
            (!self.x_server.is_other_window_active(self.window)).then_some(())
        })
        .is_some();
        if !is_lege_active {
            return Err(
                "another window took the keyboard; leave the window of lege alone while it is measured"
                    .into(),
            );
        }
        self.keys_pressed += 1;
        self.x_server.press(key)
    }

    pub fn type_text(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        for character in text.chars() {
            self.press(KeyToPress::Character(character))?;
        }
        Ok(())
    }

    fn press_and_wait_for_new_picture(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<KeyAndPicture, Box<dyn Error>> {
        let picture_before = self.picture_between_two_frames()?;
        let frame_shift = Duration::from_nanos(
            ((FRAME_SHIFT_STEP * self.keys_pressed).as_nanos() % SCREEN_FRAME.as_nanos()) as u64,
        );
        std::thread::sleep(frame_shift);
        let pressed_at = self.press(key)?;
        let awaited = self.wait_for_picture_after(pressed_at, patience, |picture, parts| {
            picture.differs_in(parts, &picture_before)
        });
        let shown_at = match awaited {
            AwaitedPicture::ShownAt(shown_at) => shown_at,
            AwaitedPicture::NotShown {
                frames_after_earliest,
            } => {
                let has_picture_changed = self
                    .x_server
                    .samples_of(self.window)
                    .is_some_and(|picture_now| picture_now != picture_before);
                return Err(format!(
                    "the picture did not change after {key:?}, key number {} of the run; frames shown after the key: {frames_after_earliest}; the picture now {}",
                    self.keys_pressed,
                    words_for_change(has_picture_changed)
                )
                .into());
            }
        };
        Ok(KeyAndPicture {
            pressed_at,
            shown_at,
        })
    }

    pub fn time_from_key_to_picture(
        &mut self,
        key: KeyToPress,
    ) -> Result<Duration, Box<dyn Error>> {
        self.time_from_key_to_picture_within(key, PATIENCE_FOR_KEY)
    }

    pub fn time_from_key_to_picture_within(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<Duration, Box<dyn Error>> {
        let key_and_picture = self.press_and_wait_for_new_picture(key, patience)?;
        Ok(key_and_picture.shown_at.since(key_and_picture.pressed_at))
    }

    pub fn time_from_start_to_picture_of(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<Duration, Box<dyn Error>> {
        let key_and_picture = self.press_and_wait_for_new_picture(key, patience)?;
        Ok(key_and_picture.shown_at.since(self.started_at))
    }

    pub fn quit(mut self) -> Result<(), Box<dyn Error>> {
        self.press(KeyToPress::Character(QUIT_KEY))?;
        wait_until(PATIENCE_FOR_END, || self.process.try_wait().ok().flatten())
            .ok_or("lege did not quit")?;
        Ok(())
    }
}
