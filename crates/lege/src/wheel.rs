use gpui::{Pixels, Point, ScrollDelta, ScrollEvent, point, px};
use session::{Event, HeldKey, NotchCount, WheelDirection};

const NOTCH_LINES: f32 = 3.0;
const NOTCH_LENGTH: Pixels = px(60.0);

#[derive(Default)]
pub(crate) struct Wheel {
    unfinished_notch: f32,
}

impl Wheel {
    pub(crate) fn turn(&mut self, event: &ScrollEvent) -> Option<Event> {
        let notches = notches_of(event.delta);
        if notches.x.abs() > notches.y.abs() {
            return Some(Event::WheelTurnedSideways {
                rightwards: layout::Pixels(f32::from(NOTCH_LENGTH * -notches.x)),
            });
        }
        let notches_away_from_user = notches.y;
        let is_direction_kept = notches_away_from_user * self.unfinished_notch >= 0.0;
        if !is_direction_kept {
            self.unfinished_notch = 0.0;
        }
        self.unfinished_notch += notches_away_from_user;
        let whole_notches = self.unfinished_notch.trunc();
        if whole_notches == 0.0 {
            return None;
        }
        self.unfinished_notch -= whole_notches;
        Some(Event::WheelTurned {
            direction: if whole_notches > 0.0 {
                WheelDirection::AwayFromUser
            } else {
                WheelDirection::TowardsUser
            },
            notches: NotchCount(whole_notches.abs() as usize),
            held_key: if event.modifiers.control {
                HeldKey::Control
            } else {
                HeldKey::None
            },
        })
    }
}

fn notches_of(delta: ScrollDelta) -> Point<f32> {
    match delta {
        ScrollDelta::Lines(lines) => point(lines.x / NOTCH_LINES, lines.y / NOTCH_LINES),
        ScrollDelta::Pixels(pixels) => point(pixels.x / NOTCH_LENGTH, pixels.y / NOTCH_LENGTH),
    }
}
