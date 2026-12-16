use crate::{SharedPage, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewChange {
    Changed,
    Unchanged,
}

pub(crate) struct ViewToCompare {
    page: Option<SharedPage>,
    everything_but_the_page: String,
}

impl ViewToCompare {
    pub(crate) fn of(view: &View<'_>) -> ViewToCompare {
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
        ViewToCompare {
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

    pub(crate) fn change_to(&self, later: &ViewToCompare) -> ViewChange {
        let is_the_same_page = match (&self.page, &later.page) {
            (Some(earlier_page), Some(later_page)) => earlier_page.is_the_same_page_as(later_page),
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
