use std::time::{Duration, Instant};

const WAIT_AFTER_LAST_KEY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    Key,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsaved {
    Nothing,
    Something,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NextWrite {
    None,
    Now,
    At(Instant),
}

#[derive(Default)]
pub(crate) struct WriteTimer {
    due: Option<Instant>,
}

impl WriteTimer {
    pub(crate) fn after_event(
        &mut self,
        now: Instant,
        cause: Cause,
        unsaved: Unsaved,
    ) -> NextWrite {
        let due = match (unsaved, cause, self.due) {
            (Unsaved::Nothing, _, _) => {
                self.due = None;
                return NextWrite::None;
            }
            (Unsaved::Something, Cause::Other, Some(due)) if due <= now => {
                self.due = None;
                return NextWrite::Now;
            }
            (Unsaved::Something, Cause::Other, Some(due)) => due,
            (Unsaved::Something, _, _) => now + WAIT_AFTER_LAST_KEY,
        };
        self.due = Some(due);
        NextWrite::At(due)
    }
}

#[cfg(test)]
mod tests;
