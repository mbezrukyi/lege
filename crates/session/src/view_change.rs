use layout::Page;

use crate::{SharedPage, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewChange {
    Changed,
    #[default]
    Unchanged,
}

impl ViewChange {
    pub(crate) fn and(self, other: ViewChange) -> ViewChange {
        match (self, other) {
            (ViewChange::Unchanged, ViewChange::Unchanged) => ViewChange::Unchanged,
            _ => ViewChange::Changed,
        }
    }
}

pub(crate) struct LookOfTheView {
    page: Option<SharedPage>,
    everything_but_the_page: String,
}

impl LookOfTheView {
    pub(crate) fn of(view: &View<'_>) -> LookOfTheView {
        let View {
            title,
            page,
            matches_on_the_page,
            current_match,
            link_labels,
            cursor,
            selection,
            theme,
            settings,
            hints_of_the_empty_window,
            command_box,
            shown_box,
            pending_key_and_count,
        } = view;
        LookOfTheView {
            page: page.cloned(),
            everything_but_the_page: format!(
                "{:?}",
                (
                    title,
                    matches_on_the_page,
                    current_match,
                    link_labels,
                    cursor,
                    selection,
                    theme,
                    settings,
                    hints_of_the_empty_window,
                    command_box,
                    shown_box,
                    pending_key_and_count,
                )
            ),
        }
    }

    pub(crate) fn change_to(&self, later: &LookOfTheView) -> ViewChange {
        let is_the_same_page = match (&self.page, &later.page) {
            (Some(earlier_page), Some(later_page)) => {
                std::ptr::eq::<Page>(&**earlier_page, &**later_page)
            }
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if is_the_same_page && self.everything_but_the_page == later.everything_but_the_page {
            ViewChange::Unchanged
        } else {
            ViewChange::Changed
        }
    }
}
