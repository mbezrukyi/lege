use std::time::Instant;

use super::{Cause, NextWrite, Unsaved, WAIT_AFTER_LAST_KEY, WriteTimer};

#[test]
fn key_starts_wait_again_and_other_event_does_not() {
    let mut write_timer = WriteTimer::default();
    let mut after =
        |now: Instant, cause: Cause| write_timer.after_event(now, cause, Unsaved::Something);
    let start = Instant::now();
    let first_due = start + WAIT_AFTER_LAST_KEY;
    assert_eq!(after(start, Cause::Key), NextWrite::At(first_due));
    let half_way = start + WAIT_AFTER_LAST_KEY / 2;
    assert_eq!(after(half_way, Cause::Other), NextWrite::At(first_due));
    let second_due = half_way + WAIT_AFTER_LAST_KEY;
    assert_eq!(after(half_way, Cause::Key), NextWrite::At(second_due));
    assert_eq!(after(first_due, Cause::Other), NextWrite::At(second_due));
    assert_eq!(after(second_due, Cause::Other), NextWrite::Now);
}

#[test]
fn nothing_unsaved_waits_for_no_write() {
    let mut write_timer = WriteTimer::default();
    let start = Instant::now();
    write_timer.after_event(start, Cause::Key, Unsaved::Something);
    assert_eq!(
        write_timer.after_event(start, Cause::Key, Unsaved::Nothing),
        NextWrite::None
    );
    let long_after = start + WAIT_AFTER_LAST_KEY * 2;
    assert_eq!(
        write_timer.after_event(long_after, Cause::Other, Unsaved::Something),
        NextWrite::At(long_after + WAIT_AFTER_LAST_KEY)
    );
}
