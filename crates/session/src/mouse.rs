use layout::links;

use crate::{Session, WindowPoint, WindowRequests};

const CLICK: PressCount = PressCount(1);
const DOUBLE_CLICK: PressCount = PressCount(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Gesture {
    Click(WindowPoint),
    DoubleClick(WindowPoint),
    Drag {
        press: WindowPoint,
        pointer: WindowPoint,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    point: WindowPoint,
    count: PressCount,
    has_dragged: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Mouse {
    press: Option<Press>,
}

impl Mouse {
    pub(crate) fn press(&mut self, point: WindowPoint, count: PressCount) -> Option<Gesture> {
        self.press = Some(Press {
            point,
            count,
            has_dragged: false,
        });
        (count == DOUBLE_CLICK).then_some(Gesture::DoubleClick(point))
    }

    pub(crate) fn move_to(&mut self, point: WindowPoint) -> Option<Gesture> {
        let press = self.press.as_mut().filter(|press| press.count == CLICK)?;
        press.has_dragged |= press.point != point;
        press.has_dragged.then_some(Gesture::Drag {
            press: press.point,
            pointer: point,
        })
    }

    pub(crate) fn release(&mut self, point: WindowPoint) -> Option<Gesture> {
        let press = self.press.take()?;
        (press.count == CLICK && !press.has_dragged).then_some(Gesture::Click(point))
    }
}

impl Session {
    pub(crate) fn press_mouse(&mut self, point: WindowPoint, count: PressCount) -> WindowRequests {
        self.pending_keys.drop();
        self.command_box.clear();
        let gesture = self.mouse.press(point, count);
        self.respond_to_gesture(gesture)
    }

    pub(crate) fn release_mouse(&mut self, point: WindowPoint) -> WindowRequests {
        let gesture = self.mouse.release(point);
        let requests = self.respond_to_gesture(gesture);
        if let (Some(open_book), Some(visual_mode)) = (&mut self.open_book, &self.visual_mode) {
            open_book.scroll_wide_table_to_cursor_of(visual_mode);
        }
        requests
    }

    pub(crate) fn respond_to_gesture(&mut self, gesture: Option<Gesture>) -> WindowRequests {
        match gesture.filter(|_| !self.is_page_covered()) {
            Some(Gesture::Click(point)) => return self.click(point),
            Some(Gesture::DoubleClick(point)) => self.select_word_at(point),
            Some(Gesture::Drag { press, pointer }) => self.select_between(press, pointer),
            None => {}
        }
        WindowRequests::default()
    }

    fn click(&mut self, point: WindowPoint) -> WindowRequests {
        if self.visual_mode.is_some() {
            self.click_in_visual_mode(point);
            return WindowRequests::default();
        }
        let target = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .and_then(|shown| links::link_at(&shown.page, point.left, point.top))
            .map(|link| link.target.clone());
        let Some(target) = target else {
            return WindowRequests::default();
        };
        self.leave_what_mouse_interrupts();
        self.follow(target)
    }
}

#[cfg(test)]
mod tests;
