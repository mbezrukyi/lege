use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use x11rb::protocol::xproto::Window;

use crate::x_server::{
    KeyToPress, PictureSamples, Polling, ProcessId, SizeInPixels, XServer, wait_until,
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

pub struct RunningLege<'a> {
    x_server: &'a XServer,
    process: Child,
    window: Window,
    started_at: Instant,
    first_page_at: Option<Instant>,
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
        let started_at = Instant::now();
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
        let (window, _) = wait_until(PATIENCE_FOR_THE_WINDOW, Polling::WithAPause, || {
            x_server.window_of(process_id)
        })
        .ok_or("lege opened no window")?;
        lege.window = window;
        let mut picture_before_lege_drew = None;
        let mut has_lege_drawn = false;
        let mut last_picture = None;
        let mut last_change = Instant::now();
        lege.first_page_at = wait_until(PATIENCE_FOR_THE_FIRST_PAGE, Polling::WithNoPause, || {
            let samples = x_server.samples_of(window)?;
            let picture_before = picture_before_lege_drew.get_or_insert_with(|| samples.clone());
            has_lege_drawn |= samples != *picture_before;
            let is_a_page = has_lege_drawn && !samples.are_of_one_colour();
            if last_picture.as_ref() != Some(&samples) {
                last_picture = Some(samples);
                last_change = Instant::now();
            }
            (is_a_page && last_change.elapsed() > TIME_WITH_NO_CHANGE_OF_A_STILL_PICTURE)
                .then_some(last_change)
        })
        .map(|(shown_at, _)| shown_at);
        Ok(lege)
    }

    pub fn time_from_start_to_the_first_page(&self) -> Result<Duration, Box<dyn Error>> {
        let first_page_at = self
            .first_page_at
            .ok_or("the window showed no page in time")?;
        Ok(first_page_at.duration_since(self.started_at))
    }

    pub fn started_at(&self) -> Instant {
        self.started_at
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

    fn samples(&self) -> Result<PictureSamples, Box<dyn Error>> {
        self.x_server
            .samples_of(self.window)
            .ok_or_else(|| "the window of lege cannot be read".into())
    }

    pub fn wait_for_a_still_picture(&self) {
        let mut last_samples = self.x_server.samples_of(self.window);
        let mut last_change = Instant::now();
        wait_until(PATIENCE_FOR_A_STILL_PICTURE, Polling::WithAPause, || {
            let samples = self.x_server.samples_of(self.window);
            if samples != last_samples {
                last_samples = samples;
                last_change = Instant::now();
            }
            (last_change.elapsed() > TIME_WITH_NO_CHANGE_OF_A_STILL_PICTURE).then_some(())
        });
    }

    fn press(&mut self, key: KeyToPress) -> Result<Instant, Box<dyn Error>> {
        let has_lege_the_keys = wait_until(PATIENCE_FOR_THE_KEYBOARD, Polling::WithAPause, || {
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

    pub fn press_and_wait_for_a_new_picture(
        &mut self,
        key: KeyToPress,
        patience: Duration,
    ) -> Result<Duration, Box<dyn Error>> {
        let samples_before = self.samples()?;
        let shift_inside_a_frame = Duration::from_nanos(
            ((STEP_OF_THE_SHIFT_INSIDE_A_FRAME * self.keys_pressed).as_nanos()
                % FRAME_OF_THE_SCREEN.as_nanos()) as u64,
        );
        std::thread::sleep(shift_inside_a_frame);
        let polling = if patience > PATIENCE_FOR_A_KEY {
            Polling::WithAPause
        } else {
            Polling::WithNoPause
        };
        let pressed_at = self.press(key)?;
        let (_, changed_at) = wait_until(patience, polling, || {
            self.x_server
                .samples_of(self.window)
                .filter(|samples| *samples != samples_before)
        })
        .ok_or_else(|| {
            format!(
                "the picture did not change after {key:?}, key number {} of the run",
                self.keys_pressed
            )
        })?;
        Ok(changed_at.duration_since(pressed_at))
    }

    pub fn time_from_key_to_picture(
        &mut self,
        key: KeyToPress,
    ) -> Result<Duration, Box<dyn Error>> {
        self.press_and_wait_for_a_new_picture(key, PATIENCE_FOR_A_KEY)
    }

    pub fn quit(mut self) -> Result<(), Box<dyn Error>> {
        self.press(KeyToPress::Character(KEY_THAT_QUITS))?;
        wait_until(PATIENCE_FOR_THE_END, Polling::WithAPause, || {
            self.process.try_wait().ok().flatten()
        })
        .ok_or("lege did not quit")?;
        Ok(())
    }
}
