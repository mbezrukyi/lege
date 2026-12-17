use std::time::Duration;

use layout::Pixels;

use crate::test_session::{
    BOOK_OF_EMPTY_CHAPTERS, CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE,
    MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES, TestSession, test_book, test_folder,
};
use crate::{Event, Key, KeyHeldWithTheWheel, NotchCount, Start, WheelDirection};

#[test]
fn j_and_k_turn_a_page_forward_and_back() {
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
fn k_on_the_first_page_of_the_book_does_nothing() {
    let mut session = TestSession::open();
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn j_past_the_last_page_of_a_chapter_opens_the_next_chapter() {
    let mut session = TestSession::open();
    let mut pages_of_first_chapter = 0;
    let mut last_page_of_first_chapter = String::new();
    while session.first_line() != "The Crossing" {
        last_page_of_first_chapter = session.first_line();
        session.press("j");
        pages_of_first_chapter += 1;
        assert!(pages_of_first_chapter < 50);
    }
    assert!(pages_of_first_chapter > 1);
    session.press("k");
    assert_eq!(session.first_line(), last_page_of_first_chapter);
    session.press("j");
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn j_on_the_last_page_of_the_book_does_nothing() {
    let mut session = TestSession::open();
    session.press(&"j".repeat(60));
    let last_page = session.first_line();
    session.press("j");
    assert_eq!(session.first_line(), last_page);
}

#[test]
fn a_count_turns_pages_across_chapters() {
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
fn a_count_past_the_end_of_the_book_stops_on_its_last_page() {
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
fn gg_and_capital_g_go_to_the_start_and_the_end_of_the_book() {
    let mut session = TestSession::open();
    session.press("G");
    let last_page = session.first_line();
    assert_ne!(last_page, "The Harbour");
    session.press("j");
    assert_eq!(session.first_line(), last_page);
    let place_at_the_end = session.place();
    assert_eq!(place_at_the_end.chapter, content::ChapterIndex(2));
    session.wait(Duration::from_secs(1));
    assert_eq!(session.start_again().place(), place_at_the_end);
    session.press("gg");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn double_brackets_go_to_the_first_page_of_the_next_and_the_previous_chapter() {
    let mut session = TestSession::open();
    session.press("j]]");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("[[");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("j");
    let second_page_of_the_crossing = session.first_line();
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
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
fn a_count_before_double_brackets_counts_chapters_and_stops_at_the_last() {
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
fn a_count_before_gg_or_capital_g_does_nothing() {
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
fn every_jump_goes_into_the_jump_list_and_ctrl_o_and_ctrl_i_go_through_it() {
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
fn a_jump_rests_on_the_start_of_the_page_it_shows() {
    let mut session = TestSession::open();
    session.press("30%");
    let place_in_the_shown_chapter = session.place();
    assert_eq!(
        place_in_the_shown_chapter.characters_from_chapter_start,
        session.view().page.unwrap().start
    );
    session.press("90%");
    assert_eq!(
        session.place().characters_from_chapter_start,
        session.view().page.unwrap().start
    );
    session.press_control('o');
    assert_eq!(session.place(), place_in_the_shown_chapter);
}

#[test]
fn a_page_turn_is_no_jump() {
    let mut session = TestSession::open();
    session.press("jjj");
    let fourth_page = session.first_line();
    session.press_control('o');
    assert_eq!(session.first_line(), fourth_page);
    session.press("''");
    assert_eq!(session.first_line(), fourth_page);
}

#[test]
fn a_count_before_ctrl_o_goes_several_jumps_back() {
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
fn a_new_jump_after_going_back_drops_the_way_forward() {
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
fn two_quotes_go_back_to_the_place_before_the_last_jump_and_back_again() {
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
fn the_jump_list_does_not_survive_a_restart() {
    let mut session = TestSession::open();
    session.press("Gq");
    let mut started_again = session.start_again();
    let last_page = started_again.first_line();
    started_again.press_control('o');
    assert_eq!(started_again.first_line(), last_page);
}

#[test]
fn m_sets_a_mark_and_a_quote_jumps_to_it() {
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
fn a_mark_in_the_shown_chapter_and_one_in_another_chapter_are_both_reached() {
    let mut session = TestSession::open();
    session.press("jmajjmb]]mc");
    session.press("'a");
    let page_of_a = session.place();
    session.press("'b");
    assert!(session.place() > page_of_a);
    assert_eq!(session.chapter(), 0);
    session.press("'c");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("'a");
    assert_eq!(session.place(), page_of_a);
}

#[test]
fn a_mark_that_is_not_set_is_an_error_that_keeps_the_typed_keys() {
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
fn m_on_a_used_letter_moves_the_mark() {
    let mut session = TestSession::open();
    session.press("majjma");
    let third_page = session.first_line();
    session.press("gg'a");
    assert_eq!(session.first_line(), third_page);
    assert_eq!(session.marks(), "a");
}

#[test]
fn a_mark_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = TestSession::open_book("page-structure");
    last_page_of_shorter_book.press("G");
    let mut session = TestSession::open();
    session.press("Gmaggq");
    std::fs::copy(last_page_of_shorter_book.book_path(), session.book_path()).unwrap();
    let mut started_again = session.start_again();
    started_again.press("'a");
    assert_eq!(started_again.lines(), last_page_of_shorter_book.lines());
}

#[test]
fn a_count_before_a_percent_sign_goes_to_that_percent_of_the_book() {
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
fn a_percent_sign_with_no_count_or_a_count_past_100_does_nothing() {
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
fn the_keys_that_move_through_the_book_do_nothing_in_the_empty_window() {
    let mut session = TestSession::start(
        Start::Path(test_folder::empty().join("no-such-book.epub")),
        &test_folder::empty(),
    );
    session.press("]][[Gggma'a''50%");
    session.press_control('o');
    session.press_control('i');
    assert!(session.view().command_box.is_none());
    assert!(session.view().hints_of_the_empty_window.is_some());
}

#[test]
fn one_notch_of_the_wheel_turns_one_page() {
    let mut session = TestSession::open();
    let first_page = session.lines();
    session.press("j");
    let second_page = session.lines();
    session.press("k");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.lines(), second_page);
    session.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.lines(), first_page);
}

#[test]
fn several_notches_of_the_wheel_turn_as_many_pages() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.lines();
    session.press("kk");
    session.send(Event::WheelTurned {
        direction: WheelDirection::TowardsTheUser,
        notches: NotchCount(2),
        held_key: KeyHeldWithTheWheel::None,
    });
    assert_eq!(session.lines(), third_page);
}

#[test]
fn the_wheel_with_control_changes_the_text_size_as_plus_and_minus_do() {
    let mut session = TestSession::open();
    session.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(session.text_size(), Pixels(20.0));
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    assert_eq!(session.text_size(), Pixels(16.0));
}

#[test]
fn the_wheel_turns_no_page_under_a_box() {
    let mut session = TestSession::open_book("nested-contents");
    let page = session.lines();
    session.press("t");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    session.press_key(Key::Escape);
    assert_eq!(session.lines(), page);
}

const CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE: usize = 3;
const CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES: usize = 6;

#[test]
fn a_book_opens_on_its_first_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
}

#[test]
fn j_and_k_pass_over_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    session.turn_to_the_page_that_starts_with("The Crossing");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE
    );
    session.press("k");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    session.turn_to_the_page_that_starts_with("The Island");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
    session.press("k");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE
    );
}

#[test]
fn j_on_the_last_page_that_shows_something_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = session.lines();
    let place_on_the_last_page = session.place();
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
    session.press("j");
    assert_eq!(session.lines(), last_page);
    session.press("5j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.place(), place_on_the_last_page);
}

#[test]
fn a_count_turns_pages_across_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    let mut turns_to_the_island = 0;
    while session.first_line() != "The Island" {
        session.press("j");
        turns_to_the_island += 1;
    }
    session.press("gg");
    session.press(&format!("{turns_to_the_island}j"));
    assert_eq!(session.first_line(), "The Island");
    session.press(&format!("{turns_to_the_island}k"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn gg_and_capital_g_go_to_the_first_and_the_last_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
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
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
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
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("]]j");
    let second_page_of_the_crossing = session.first_line();
    session.press("]]j");
    let second_page_of_the_island = session.first_line();
    session.press("]]");
    assert_eq!(session.first_line(), second_page_of_the_island);
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
    session.press("gg");
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
}

#[test]
fn a_saved_place_and_a_mark_in_an_empty_chapter_land_on_the_next_that_shows_something() {
    let mut session = TestSession::open();
    session.press("Gmaggq");
    let book_of_empty_chapters = test_book::zipped(BOOK_OF_EMPTY_CHAPTERS);
    std::fs::copy(&book_of_empty_chapters, session.book_path()).unwrap();
    let mut with_the_place_in_an_empty_chapter = session.start_again();
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Harbour"
    );
    with_the_place_in_an_empty_chapter.press("'a");
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Crossing"
    );
    with_the_place_in_an_empty_chapter.press("Gq");
    session.press("G");
    std::fs::copy(test_book::zipped("three-chapters"), session.book_path()).unwrap();
    std::fs::copy(&book_of_empty_chapters, session.book_path()).unwrap();
    assert_eq!(
        session.start_again().chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
}
