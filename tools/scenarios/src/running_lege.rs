use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use x11rb::protocol::xproto::Window;

use crate::x_server::{
    FrameShown, KeyToPress, MonotonicTime, PartsOfAPicture, PictureSamples, ProcessId,
    SizeInPixels, XServer, wait_until,
};

const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";
const VARIABLE_OF_THE_CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const PATIENCE_FOR_THE_WINDOW: Duration = Duration::from_secs(20);
const PATIENCE_FOR_THE_FIRST_PAGE: Duration = Duration::from_secs(5);
const PATIENCE_FOR_THE_KEYBOARD: Duration = Duration::from_secs(2);
const PATIENCE_FOR_A_KEY: Duration = Duration::from_secs(5);
const PATIENCE_FOR_THE_END: Duration = Duration::from_secs(60);
const PATIENCE_FOR_A_STILL_PICTURE: Duration = Duration::from_secs(10);
const TIME_WITH_NO_CHANGE_OF_A_STILL_PICTURE: Duration = Duration::from_millis(150);
const FRAME_OF_THE_SCREEN: Duration = Duration::from_micros(6250);
const STEP_OF_THE_SHIFT_INSIDE_A_FRAME: Duration = Duration::from_micros(1618);
const KEY_THAT_QUITS: char = 'q';

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

pub struct FoldersOfARun {
    folder: PathBuf,
}

impl FoldersOfARun {
    pub fn empty() -> Result<FoldersOfARun, Box<dyn Error>> {
        let folder = std::env::temp_dir().join(format!(
            "lege-scenarios-{}-{}",
            std::process::id(),
            FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&folder)?;
        Ok(FoldersOfARun { folder })
    }

    pub fn path(&self) -> &Path {
        &self.folder
    }
}

impl Drop for FoldersOfARun {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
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
    NotShown { frames_after_the_earliest: usize },
}

impl AwaitedPicture {
    fn shown_at(&self) -> Option<MonotonicTime> {
        match self {
            AwaitedPicture::ShownAt(shown_at) => Some(*shown_at),
            AwaitedPicture::NotShown { .. } => None,
        }
    }
}

fn words_for_a_change(has_the_picture_changed: bool) -> &'static str {
    if has_the_picture_changed {
        "differs from the picture before the key"
    } else {
        "is still the picture before the key"
    }
}

struct KeyAndItsPicture {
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
        folders: &FoldersOfARun,
    ) -> Result<RunningLege<'a>, Box<dyn Error>> {
        let mut command = program.command();
        command
            .args(book)
            .env(VARIABLE_OF_THE_DATA_HOME, folders.path().join("data"))
            .env(VARIABLE_OF_THE_CONFIG_HOME, folders.path().join("config"))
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
        lege.window = wait_until(PATIENCE_FOR_THE_WINDOW, || x_server.window_of(process_id))
            .ok_or("lege opened no window")?;
        x_server.watch_the_frames_of(lege.window)?;
        lege.first_page_at = lege
            .time_of_the_first_frame_after(
                started_at,
                PATIENCE_FOR_THE_FIRST_PAGE,
                |picture, parts| !picture.is_of_one_colour_in(parts),
            )
            .shown_at();
        Ok(lege)
    }

    fn new_frames_since(&self, earliest: MonotonicTime) -> impl Iterator<Item = FrameShown> {
        self.x_server
            .new_frames_of(self.window)
            .into_iter()
            .filter(move |frame| frame.at >= earliest)
    }

    fn time_of_the_first_frame_after(
        &self,
        earliest: MonotonicTime,
        patience: Duration,
        mut is_the_awaited_picture: impl FnMut(&PictureSamples, &PartsOfAPicture) -> bool,
    ) -> AwaitedPicture {
        let mut frames_not_yet_read: Vec<FrameShown> = Vec::new();
        let mut frames_after_the_earliest = 0;
        let shown_at = wait_until(patience, || {
            let frames_before = frames_not_yet_read.len();
            frames_not_yet_read.extend(self.new_frames_since(earliest));
            frames_after_the_earliest += frames_not_yet_read.len() - frames_before;
            if frames_not_yet_read.is_empty() {
                return None;
            }
            let picture = self.x_server.samples_of(self.window)?;
            let frames_before = frames_not_yet_read.len();
            frames_not_yet_read.extend(self.new_frames_since(earliest));
            frames_after_the_earliest += frames_not_yet_read.len() - frames_before;
            let mut frames_read = 0;
            for (index, frame) in frames_not_yet_read.iter().enumerate() {
                let parts = picture.parts_that_saw(frame, frames_not_yet_read.get(index + 1));
                if parts.is_empty() {
                    continue;
                }
                if is_the_awaited_picture(&picture, &parts) {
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
                frames_after_the_earliest,
            },
        }
    }

    fn picture_between_two_frames(&self) -> Result<PictureSamples, Box<dyn Error>> {
        wait_until(PATIENCE_FOR_A_KEY, || {
            let picture = self.x_server.samples_of(self.window)?;
            let frames = self.x_server.new_frames_of(self.window);
            (!picture.was_read_while_a_frame_came(&frames)).then_some(picture)
        })
        .ok_or_else(|| "the window of lege cannot be read".into())
    }

    pub fn time_from_start_to_the_first_page(&self) -> Result<Duration, Box<dyn Error>> {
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

    pub fn size_of_the_window(&self) -> Option<SizeInPixels> {
        self.x_server.size_of(self.window)
    }

    pub fn fill_the_screen(&mut self) -> Result<(), Box<dyn Error>> {
        self.x_server.ask_for_fullscreen(self.window)?;
        self.wait_for_a_still_picture();
        Ok(())
    }

    pub fn wait_for_a_still_picture(&self) {
        let mut last_samples = self.x_server.samples_of(self.window);
        let mut last_change = Instant::now();
        wait_until(PATIENCE_FOR_A_STILL_PICTURE, || {
            let samples = self.x_server.samples_of(self.window);
            if samples != last_samples {
                last_samples = samples;
                last_change = Instant::now();
            }
            (last_change.elapsed() > TIME_WITH_NO_CHANGE_OF_A_STILL_PICTURE).then_some(())
        });
    }

    fn press(&mut self, key: KeyToPress) -> Result<MonotonicTime, Box<dyn Error>> {
        let has_lege_the_keys = wait_until(PATIENCE_FOR_THE_KEYBOARD, || {
            (!self.x_server.has_another_window_the_keys(self.window)).then_some(())
        })
        .is_some();
        if !has_lege_the_keys {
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

    fn press_and_wait_for_a_new_picture(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<KeyAndItsPicture, Box<dyn Error>> {
        let picture_before = self.picture_between_two_frames()?;
        let shift_inside_a_frame = Duration::from_nanos(
            ((STEP_OF_THE_SHIFT_INSIDE_A_FRAME * self.keys_pressed).as_nanos()
                % FRAME_OF_THE_SCREEN.as_nanos()) as u64,
        );
        std::thread::sleep(shift_inside_a_frame);
        let pressed_at = self.press(key)?;
        let awaited = self.time_of_the_first_frame_after(pressed_at, patience, |picture, parts| {
            picture.differs_in(parts, &picture_before)
        });
        let shown_at = match awaited {
            AwaitedPicture::ShownAt(shown_at) => shown_at,
            AwaitedPicture::NotShown {
                frames_after_the_earliest,
            } => {
                let has_the_picture_changed = self
                    .x_server
                    .samples_of(self.window)
                    .is_some_and(|picture_now| picture_now != picture_before);
                return Err(format!(
                    "the picture did not change after {key:?}, key number {} of the run; frames shown after the key: {frames_after_the_earliest}; the picture now {}",
                    self.keys_pressed,
                    words_for_a_change(has_the_picture_changed)
                )
                .into());
            }
        };
        Ok(KeyAndItsPicture {
            pressed_at,
            shown_at,
        })
    }

    pub fn time_from_key_to_picture(
        &mut self,
        key: KeyToPress,
    ) -> Result<Duration, Box<dyn Error>> {
        self.time_from_key_to_picture_within(key, PATIENCE_FOR_A_KEY)
    }

    pub fn time_from_key_to_picture_within(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<Duration, Box<dyn Error>> {
        let key_and_its_picture = self.press_and_wait_for_a_new_picture(key, patience)?;
        Ok(key_and_its_picture
            .shown_at
            .since(key_and_its_picture.pressed_at))
    }

    pub fn time_from_start_to_the_picture_of(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<Duration, Box<dyn Error>> {
        let key_and_its_picture = self.press_and_wait_for_a_new_picture(key, patience)?;
        Ok(key_and_its_picture.shown_at.since(self.started_at))
    }

    pub fn quit(mut self) -> Result<(), Box<dyn Error>> {
        self.press(KeyToPress::Character(KEY_THAT_QUITS))?;
        wait_until(PATIENCE_FOR_THE_END, || {
            self.process.try_wait().ok().flatten()
        })
        .ok_or("lege did not quit")?;
        Ok(())
    }
}
