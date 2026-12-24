mod text_direction;
mod wide_tables;

use std::time::Duration;

use layout::Pixels;

use crate::test_session::{
    BOOK_WITH_EMPTY_CHAPTERS, HARBOUR_AFTER_EMPTY_CHAPTER, MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES,
    TestSession, test_book, test_folder,
};
use crate::{Event, HeldKey, Key, NotchCount, Start, WheelDirection};

#[test]
fn j_and_k_turn_page_forward_and_back() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    assert_ne!(second_page, "The Harbour");
    session.press("j");
    assert_ne!(session.first_line(), second_page);
    session.press("k");
    assert_eq!(session.first_line(), second_page);
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn k_on_book_first_page_does_nothing() {
    let mut session = TestSession::open();
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn j_past_chapter_last_page_opens_next_chapter() {
    let mut session = TestSession::open();
    let mut first_chapter_page_count = 0;
    let mut first_chapter_last_page = String::new();
    while session.first_line() != "The Crossing" {
        first_chapter_last_page = session.first_line();
        session.press("j");
        first_chapter_page_count += 1;
        assert!(first_chapter_page_count < 50);
    }
    assert!(first_chapter_page_count > 1);
    session.press("k");
    assert_eq!(session.first_line(), first_chapter_last_page);
    session.press("j");
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn j_on_book_last_page_does_nothing() {
    let mut session = TestSession::open();
    session.press(&"j".repeat(60));
    let last_page = session.first_line();
    session.press("j");
    assert_eq!(session.first_line(), last_page);
}

#[test]
fn count_turns_pages_across_chapters() {
    let mut counted = TestSession::open();
    let mut one_by_one = TestSession::open();
    for pages in [7, 12, 25] {
        counted.press(&format!("{pages}j"));
        one_by_one.press(&"j".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages forward");
    }
    for pages in [9, 14, 30] {
        counted.press(&format!("{pages}k"));
        one_by_one.press(&"k".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages back");
    }
    assert_eq!(counted.first_line(), "The Harbour");
}

#[test]
fn count_past_book_end_stops_on_its_last_page() {
    let mut session = TestSession::open();
    session.press("G");
    let last_page = session.first_line();
    session.press("gg");
    session.press("99999j");
    assert_eq!(session.first_line(), last_page);
    session.press("99999k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn gg_and_capital_g_go_to_book_start_and_end() {
    let mut session = TestSession::open();
    session.press("G");
    let last_page = session.first_line();
    assert_ne!(last_page, "The Harbour");
    session.press("j");
    assert_eq!(session.first_line(), last_page);
    let end_place = session.place();
    assert_eq!(end_place.chapter, content::ChapterIndex(2));
    session.wait(Duration::from_secs(1));
    assert_eq!(session.start_again().place(), end_place);
    session.press("gg");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn double_brackets_go_to_first_page_in_next_and_previous_chapter() {
    let mut session = TestSession::open();
    session.press("j]]");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("[[");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("j");
    let crossing_second_page = session.first_line();
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), crossing_second_page);
}

#[test]
fn double_brackets_do_nothing_where_no_chapter_follows() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("[[");
    assert_eq!(session.first_line(), second_page);
    session.press("G");
    let last_page = session.first_line();
    session.press("]]");
    assert_eq!(session.first_line(), last_page);
    session.press_control('o');
    assert_eq!(session.first_line(), second_page);
}

#[test]
fn count_before_double_brackets_counts_chapters_and_stops_at_last() {
    let mut session = TestSession::open();
    session.press("2]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("2[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("9[[");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn count_before_gg_or_capital_g_does_nothing() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("3G");
    assert_eq!(session.first_line(), second_page);
    session.press("3gg");
    assert_eq!(session.first_line(), second_page);
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn every_jump_goes_into_jump_list_and_ctrl_o_and_ctrl_i_go_through_it() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("maj");
    let mut places = vec![session.place()];
    for jump in ["G", "gg", "]]", "50%", "90%", "'a"] {
        session.press(jump);
        assert!(
            !places.contains(&session.place()),
            "{jump} went nowhere new"
        );
        places.push(session.place());
    }
    assert_eq!(session.first_line(), second_page);
    for place in places.iter().rev().skip(1) {
        session.press_control('o');
        assert_eq!(session.place(), *place);
    }
    session.press_control('o');
    assert_eq!(session.place(), places[0]);
    for place in places.iter().skip(1) {
        session.press_control('i');
        assert_eq!(session.place(), *place);
    }
    session.press_control('i');
    assert_eq!(session.place(), places[places.len() - 1]);
}

#[test]
fn jump_rests_where_its_page_starts() {
    let mut session = TestSession::open();
    session.press("30%");
    let place_in_shown_chapter = session.place();
    assert_eq!(
        place_in_shown_chapter.distance_from_chapter_start,
        session.view().page.unwrap().start()
    );
    session.press("90%");
    assert_eq!(
        session.place().distance_from_chapter_start,
        session.view().page.unwrap().start()
    );
    session.press_control('o');
    assert_eq!(session.place(), place_in_shown_chapter);
}

#[test]
fn page_turn_is_no_jump() {
    let mut session = TestSession::open();
    session.press("jjj");
    let fourth_page = session.first_line();
    session.press_control('o');
    assert_eq!(session.first_line(), fourth_page);
    session.press("''");
    assert_eq!(session.first_line(), fourth_page);
}

#[test]
fn count_before_ctrl_o_goes_several_jumps_back() {
    let mut session = TestSession::open();
    session.press("]]]]gg");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("2");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
    session.press("2");
    session.press_control('i');
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn new_jump_after_going_back_drops_way_forward() {
    let mut session = TestSession::open();
    session.press("]]]]");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
    session.press("gg");
    session.press_control('i');
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn two_quotes_go_back_to_place_before_last_jump_and_back_again() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("G");
    let last_page = session.first_line();
    session.press("''");
    assert_eq!(session.first_line(), third_page);
    session.press("''");
    assert_eq!(session.first_line(), last_page);
    session.press_control('o');
    assert_eq!(session.first_line(), third_page);
    session.press("''");
    assert_eq!(session.first_line(), last_page);
}

#[test]
fn jump_list_does_not_survive_restart() {
    let mut session = TestSession::open();
    session.press("Gq");
    let mut started_again = session.start_again();
    let last_page = started_again.first_line();
    started_again.press_control('o');
    assert_eq!(started_again.first_line(), last_page);
}

#[test]
fn m_sets_mark_and_quote_jumps_to_it() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("m");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("m"));
    session.press("a");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("G'");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("'"));
    session.press("a");
    assert_eq!(session.first_line(), third_page);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn mark_in_shown_chapter_and_one_in_another_chapter_are_both_reached() {
    let mut session = TestSession::open();
    session.press("jmajjmb]]mc");
    session.press("'a");
    let first_mark_place = session.place();
    session.press("'b");
    assert!(session.place() > first_mark_place);
    assert_eq!(session.chapter(), 0);
    session.press("'c");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("'a");
    assert_eq!(session.place(), first_mark_place);
}

#[test]
fn unset_mark_is_error_that_keeps_typed_keys() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("'a");
    assert_eq!(session.command_box(), "'a, error: mark not set");
    assert_eq!(session.first_line(), second_page);
    session.press("j");
    assert_eq!(session.command_box(), "closed");
    session.run("jump b");
    assert_eq!(session.command_box(), ":jump b, error: mark not set");
}

#[test]
fn m_on_used_letter_moves_mark() {
    let mut session = TestSession::open();
    session.press("majjma");
    let third_page = session.first_line();
    session.press("gg'a");
    assert_eq!(session.first_line(), third_page);
    assert_eq!(session.marks(), "a");
}

#[test]
fn mark_past_changed_file_end_lands_on_last_page() {
    let mut shorter_book = TestSession::open_book("page-structure");
    shorter_book.press("G");
    let mut session = TestSession::open();
    session.press("Gmaggq");
    std::fs::copy(shorter_book.book_path(), session.book_path()).unwrap();
    let mut started_again = session.start_again();
    started_again.press("'a");
    assert_eq!(started_again.lines(), shorter_book.lines());
}

#[test]
fn count_before_percent_sign_goes_to_that_book_percent() {
    let mut session = TestSession::open();
    session.press("30%");
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.first_line(), "The Harbour");
    let place_at_30_percent = session.place();
    session.press("50%");
    assert!(session.place() > place_at_30_percent);
    session.press("90%");
    assert_eq!(session.chapter(), 1);
    session.press("100%");
    let page_at_100_percent = session.lines();
    session.press("G");
    assert_eq!(session.lines(), page_at_100_percent);
    session.run("percent 0");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn percent_100_opens_book_last_page_when_last_chapter_has_mistake() {
    let mut session = TestSession::open_book("mistake-in-xml");
    session.press("G");
    let last_page = session.lines();
    session.press("gg100%");
    assert_eq!(session.lines(), last_page);
}

#[test]
fn percent_sign_with_no_count_or_count_past_100_does_nothing() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("%");
    assert_eq!(session.first_line(), second_page);
    session.press("101%");
    assert_eq!(session.first_line(), second_page);
    assert_eq!(session.pending_key_and_count(), None);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn keys_that_move_through_book_do_nothing_in_empty_window() {
    let mut session = TestSession::start(
        Start::Path(test_folder::empty().join("no-such-book.epub")),
        &test_folder::empty(),
    );
    session.press("]][[Gggma'a''50%");
    session.press_control('o');
    session.press_control('i');
    assert!(session.view().command_box.is_none());
    assert!(session.view().empty_window_hints.is_some());
}

#[test]
fn one_wheel_notch_turns_one_page() {
    let mut session = TestSession::open();
    let first_page = session.lines();
    session.press("j");
    let second_page = session.lines();
    session.press("k");
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    assert_eq!(session.lines(), second_page);
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::None);
    assert_eq!(session.lines(), first_page);
}

#[test]
fn several_wheel_notches_turn_as_many_pages() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.lines();
    session.press("kk");
    session.send(Event::WheelTurned {
        direction: WheelDirection::TowardsUser,
        notches: NotchCount(2),
        held_key: HeldKey::None,
    });
    assert_eq!(session.lines(), third_page);
}

#[test]
fn wheel_with_control_changes_text_size_as_plus_and_minus_do() {
    let mut session = TestSession::open();
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::Control);
    assert_eq!(session.text_size(), Pixels(20.0));
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::Control);
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::Control);
    assert_eq!(session.text_size(), Pixels(16.0));
}

#[test]
fn wheel_turns_no_page_under_box() {
    let mut session = TestSession::open_book("nested-contents");
    let page = session.lines();
    session.press("t");
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    session.press_key(Key::Escape);
    assert_eq!(session.lines(), page);
}

const CROSSING_AFTER_EMPTY_CHAPTER: usize = 3;
const ISLAND_AFTER_TWO_EMPTY_CHAPTERS: usize = 6;

#[test]
fn book_opens_on_its_first_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.chapter(), HARBOUR_AFTER_EMPTY_CHAPTER);
}

#[test]
fn j_and_k_pass_over_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    session.turn_to_page_starting_with("The Crossing");
    assert_eq!(session.chapter(), CROSSING_AFTER_EMPTY_CHAPTER);
    session.press("k");
    assert_eq!(session.chapter(), HARBOUR_AFTER_EMPTY_CHAPTER);
    session.turn_to_page_starting_with("The Island");
    assert_eq!(session.chapter(), ISLAND_AFTER_TWO_EMPTY_CHAPTERS);
    session.press("k");
    assert_eq!(session.chapter(), CROSSING_AFTER_EMPTY_CHAPTER);
}

#[test]
fn j_on_last_page_that_shows_something_does_nothing() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = session.lines();
    let last_page_place = session.place();
    assert_eq!(session.chapter(), ISLAND_AFTER_TWO_EMPTY_CHAPTERS);
    session.press("j");
    assert_eq!(session.lines(), last_page);
    session.press("5j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.place(), last_page_place);
}

#[test]
fn count_turns_pages_across_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    let mut turns_to_island = 0;
    while session.first_line() != "The Island" {
        session.press("j");
        turns_to_island += 1;
    }
    session.press("gg");
    session.press(&format!("{turns_to_island}j"));
    assert_eq!(session.first_line(), "The Island");
    session.press(&format!("{turns_to_island}k"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn gg_and_capital_g_go_to_first_and_last_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = session.lines();
    session.press("gg");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("G");
    assert_eq!(session.lines(), last_page);
    assert_ne!(session.first_line(), "The Island");
}

#[test]
fn double_brackets_pass_over_empty_chapters_and_count_only_chapters_that_show_something() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("]]");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("[[");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("2]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("2[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("9[[");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn double_brackets_do_nothing_where_only_empty_chapters_follow() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("]]j");
    let crossing_second_page = session.first_line();
    session.press("]]j");
    let island_second_page = session.first_line();
    session.press("]]");
    assert_eq!(session.first_line(), island_second_page);
    session.press_control('o');
    assert_eq!(session.first_line(), crossing_second_page);
    session.press("gg");
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), crossing_second_page);
}

#[test]
fn saved_place_and_mark_in_empty_chapter_land_on_next_that_shows_something() {
    let mut session = TestSession::open();
    session.press("Gmaggq");
    let book_with_empty_chapters = test_book::zipped(BOOK_WITH_EMPTY_CHAPTERS);
    std::fs::copy(&book_with_empty_chapters, session.book_path()).unwrap();
    let mut started_in_empty_chapter = session.start_again();
    assert_eq!(started_in_empty_chapter.first_line(), "The Harbour");
    started_in_empty_chapter.press("'a");
    assert_eq!(started_in_empty_chapter.first_line(), "The Crossing");
    started_in_empty_chapter.press("Gq");
    session.press("G");
    std::fs::copy(test_book::zipped("three-chapters"), session.book_path()).unwrap();
    std::fs::copy(&book_with_empty_chapters, session.book_path()).unwrap();
    assert_eq!(
        session.start_again().chapter(),
        ISLAND_AFTER_TWO_EMPTY_CHAPTERS
    );
}
