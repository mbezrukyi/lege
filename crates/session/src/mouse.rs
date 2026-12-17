use layout::links;

use crate::{PointInTheWindow, RequestsToTheWindow, Session};

const CLICK: PressCount = PressCount(1);
const DOUBLE_CLICK: PressCount = PressCount(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Gesture {
    Click(PointInTheWindow),
    DoubleClick(PointInTheWindow),
    Drag {
        press: PointInTheWindow,
        pointer: PointInTheWindow,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    point: PointInTheWindow,
    count: PressCount,
    has_dragged: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Mouse {
    press: Option<Press>,
}

impl Mouse {
    pub(crate) fn press(&mut self, point: PointInTheWindow, count: PressCount) -> Option<Gesture> {
        self.press = Some(Press {
            point,
            count,
            has_dragged: false,
        });
        (count == DOUBLE_CLICK).then_some(Gesture::DoubleClick(point))
    }

    pub(crate) fn move_to(&mut self, point: PointInTheWindow) -> Option<Gesture> {
        let press = self.press.as_mut().filter(|press| press.count == CLICK)?;
        press.has_dragged |= press.point != point;
        press.has_dragged.then_some(Gesture::Drag {
            press: press.point,
            pointer: point,
        })
    }

    pub(crate) fn release(&mut self, point: PointInTheWindow) -> Option<Gesture> {
        let press = self.press.take()?;
        (press.count == CLICK && !press.has_dragged).then_some(Gesture::Click(point))
    }
}

impl Session {
    pub(crate) fn press_mouse(
        &mut self,
        point: PointInTheWindow,
        count: PressCount,
    ) -> RequestsToTheWindow {
        self.pending_keys.drop();
        self.command_box.clear();
        let gesture = self.mouse.press(point, count);
        self.respond_to_gesture(gesture)
    }

    pub(crate) fn respond_to_gesture(&mut self, gesture: Option<Gesture>) -> RequestsToTheWindow {
        match gesture.filter(|_| !self.is_the_page_under_a_box()) {
            Some(Gesture::Click(point)) => return self.click(point),
            Some(Gesture::DoubleClick(point)) => self.select_the_word_at(point),
            Some(Gesture::Drag { press, pointer }) => self.select_between(press, pointer),
            None => {}
        }
        RequestsToTheWindow::default()
    }

    fn click(&mut self, point: PointInTheWindow) -> RequestsToTheWindow {
        if self.visual_mode.is_some() {
            self.click_in_visual_mode(point);
            return RequestsToTheWindow::default();
        }
        let target = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .and_then(|shown| links::link_at(&shown.page, point.left, point.top))
            .map(|link| link.target.clone());
        let Some(target) = target else {
            return RequestsToTheWindow::default();
        };
        self.leave_what_the_mouse_interrupts();
        self.follow(target)
    }
}

#[cfg(test)]
mod tests;
