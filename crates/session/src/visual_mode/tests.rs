use layout::{Pixels, pages};

use crate::test_session::{
    BOOK_WITH_EMPTY_CHAPTERS, HARBOUR_AFTER_EMPTY_CHAPTER, NARROW_WINDOW, TestSession, WINDOW,
};
use crate::{Event, HeldKey, Key, WheelDirection, WindowSize, boxes, keys_box};

const PAGE_AFTER_FIRST: &str = "Paragraph 5 of the harbour. The harbour lay quiet under a grey";

#[test]
fn v_shows_cursor_on_first_word_on_page() {
    let mut session = TestSession::open();
    assert_eq!(session.word_under_cursor(), None);
    session.press("jv");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Paragraph"));
    assert_eq!(session.character_under_cursor().as_deref(), Some("P"));
    assert_eq!(session.selected_on_page(), None);
}

#[test]
fn v_shows_cursor_on_current_match_when_there_is_one() {
    let mut session = TestSession::open();
    session.search("quay");
    session.press("v");
    assert_eq!(session.word_under_cursor().as_deref(), Some("quay,"));
    assert_eq!(session.character_under_cursor().as_deref(), Some("q"));
}

#[test]
fn visual_command_runs_by_its_name() {
    let mut session = TestSession::open();
    session.run("visual");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
}

#[test]
fn every_motion_moves_cursor() {
    let mut session = TestSession::open();
    session.press("v");
    let mut after = |keys: &str| {
        session.press(keys);
        (
            session.word_under_cursor().unwrap(),
            session.character_under_cursor().unwrap(),
        )
    };
    let on = |word: &str, character: &str| (word.to_string(), character.to_string());
    assert_eq!(after("w"), on("Harbour", "H"));
    assert_eq!(after("e"), on("Harbour", "r"));
    assert_eq!(after("b"), on("Harbour", "H"));
    assert_eq!(after("2l"), on("Harbour", "r"));
    assert_eq!(after("h"), on("Harbour", "a"));
    assert_eq!(after("0"), on("The", "T"));
    assert_eq!(after("j"), on("Paragraph", "a"));
    assert_eq!(after("$"), on("and", "d"));
    assert_eq!(after("3j"), on("it.", "."));
    assert_eq!(after("}"), on("Paragraph", "P"));
    assert_eq!(after("3w"), on("the", "t"));
    assert_eq!(after("{"), on("Paragraph", "P"));
    assert_eq!(after("2{"), on("The", "T"));
    assert_eq!(after("k"), on("The", "T"));
}

#[test]
fn motion_past_last_line_turns_page_and_lands_on_its_first_line() {
    let mut session = TestSession::open();
    session.press("v16j");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_cursor().as_deref(), Some("since"));
    session.press("j");
    assert_eq!(session.first_line(), PAGE_AFTER_FIRST);
    assert_eq!(session.word_under_cursor().as_deref(), Some("Paragraph"));
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_cursor().as_deref(), Some("since"));
}

#[test]
fn motion_past_chapter_end_lands_in_next_chapter() {
    let mut session = TestSession::open();
    session.press("v999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_cursor().as_deref(), Some("."));
    session.press("lk");
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_cursor(), None);
}

#[test]
fn no_motion_leaves_book_at_its_ends() {
    let mut session = TestSession::open();
    session.press("vk");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press("h{b");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
}

#[test]
fn v_selects_by_character_and_y_copies_and_leaves() {
    let mut session = TestSession::open();
    session.press("vv");
    assert_eq!(session.selected_on_page().as_deref(), Some("T"));
    session.press("2e");
    assert_eq!(session.selected_on_page().as_deref(), Some("The Harbour"));
    assert_eq!(session.copy().as_deref(), Some("The Harbour"));
    assert_eq!(session.word_under_cursor(), None);
    assert_eq!(session.selected_on_page(), None);
}

#[test]
fn y_with_no_selection_copies_nothing_and_leaves() {
    let mut session = TestSession::open();
    session.press("v");
    assert_eq!(session.copy(), None);
    assert_eq!(session.word_under_cursor(), None);
}

#[test]
fn copied_lines_are_running_text_with_no_hyphen_that_layout_added() {
    let mut session = TestSession::open();
    session.search("west be");
    session.press("5n");
    assert!(
        session.lines().contains(
            &"Paragraph 13 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    session.press("vv2ew");
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("west be fore n")
    );
    assert_eq!(session.copy().as_deref(), Some("west before n"));
}

#[test]
fn capital_v_selects_whole_lines_and_copies_them_as_running_text() {
    let mut session = TestSession::open();
    session.press("vj3wV");
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    session.press("j");
    assert_eq!(
        session.copy().as_deref(),
        Some(
            "Paragraph 1 of the harbour. A boy sat on a coil of rope and \
             counted the masts, as he had done every day since the spring. The"
        )
    );
}

#[test]
fn cursor_copy_and_search_never_meet_marker() {
    let mut session = TestSession::open_book("list-markers");
    session.search("Buoy");
    session.press("v0");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Buoy"));
    session.press("kVj");
    assert_eq!(session.copy().as_deref(), Some("Anchor\nBuoy"));
    session.search("2. Buoy");
    assert_eq!(session.command_box(), "/2. Buoy, error: not found");
}

#[test]
fn two_copied_blocks_are_set_apart_by_line_break() {
    let mut session = TestSession::open();
    session.press("vVj");
    assert_eq!(
        session.copy().as_deref(),
        Some("The Harbour\nParagraph 1 of the harbour. A boy sat on a coil of rope and")
    );
}

#[test]
fn key_that_started_selection_drops_it_and_other_key_switches_its_kind() {
    let mut session = TestSession::open();
    session.press("vj0vw");
    assert_eq!(session.selected_on_page().as_deref(), Some("Paragraph 1"));
    session.press("V");
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    session.press("v");
    assert_eq!(session.selected_on_page().as_deref(), Some("Paragraph 1"));
    session.press("v");
    assert_eq!(session.selected_on_page(), None);
    assert_eq!(session.word_under_cursor().as_deref(), Some("1"));
}

#[test]
fn o_moves_cursor_to_other_selection_end() {
    let mut session = TestSession::open();
    session.press("vwvw");
    assert_eq!(session.selected_on_page().as_deref(), Some("Harbour P"));
    session.press("o");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Harbour"));
    session.press("b");
    assert_eq!(session.selected_on_page().as_deref(), Some("The Harbour P"));
}

#[test]
fn selection_runs_across_pages_and_chapters() {
    let mut session = TestSession::open();
    session.press("vwv999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.selected_on_page().as_deref(), Some("T"));
    session.press("e");
    let copied = session.copy().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn o_goes_to_other_end_in_another_chapter() {
    let mut session = TestSession::open();
    session.press("vwv999jo");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Harbour"));
    assert!(
        session
            .selected_on_page()
            .unwrap()
            .starts_with("Harbour Paragraph 1")
    );
}

#[test]
fn escape_leaves_visual_mode_at_any_step() {
    let mut session = TestSession::open();
    session.press("vv2w");
    session.press_key(Key::Escape);
    assert_eq!(session.word_under_cursor(), None);
    assert_eq!(session.selected_on_page(), None);
    session.press("j");
    assert_eq!(session.first_line(), PAGE_AFTER_FIRST);
}

#[test]
fn normal_mode_keys_missing_from_visual_mode_do_nothing_in_it() {
    let mut session = TestSession::open();
    session.press("Gggvwv");
    let page = session.lines();
    let cursor = session.view().cursor;
    let selected = session.selected_on_page();
    let does_nothing = |session: &mut TestSession| {
        assert_eq!(session.view().shown_box, None);
        assert_eq!(session.view().link_labels, None);
        assert_eq!(session.command_box(), "closed");
        assert_eq!(session.lines(), page);
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_page(), selected);
        assert_eq!(session.marks(), "");
    };
    for keys in ["ma", "'a", "''", ":", "t", "f", "q"] {
        for character in keys.chars() {
            let response = session.press_key(Key::Character(character));
            assert!(!response.should_quit);
        }
        does_nothing(&mut session);
    }
    for character in ['o', 'i'] {
        assert!(!session.press_control(character).should_quit);
        does_nothing(&mut session);
    }
}

#[test]
fn gg_capital_g_and_double_brackets_move_cursor_as_far_as_in_normal_mode() {
    let mut session = TestSession::open();
    session.press("v3wG");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.word_under_cursor().as_deref(), Some("sand."));
    assert_eq!(session.character_under_cursor().as_deref(), Some("."));
    session.press("gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
    session.press("]]");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
    session.press("[[");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
    session.press("3]]");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.first_line(), "The Island");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
}

#[test]
fn count_before_gg_or_capital_g_does_nothing() {
    let mut session = TestSession::open();
    session.press("vw");
    let cursor = session.view().cursor;
    session.press("5G5gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.view().cursor, cursor);
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn count_before_percent_sign_moves_cursor_to_that_book_percent() {
    let mut in_normal_mode = TestSession::open();
    in_normal_mode.press("50%");
    let mut session = TestSession::open();
    session.press("v50%");
    assert_eq!(session.place(), in_normal_mode.place());
    assert_eq!(session.lines(), in_normal_mode.lines());
    let cursor = session.view().cursor.unwrap();
    assert!(cursor.start >= session.place().distance_from_chapter_start);
    session.press("%101%");
    assert_eq!(session.view().cursor, Some(cursor));
}

#[test]
fn v_capital_g_and_y_copy_everything_to_book_last_character() {
    let mut session = TestSession::open();
    session.press("]]vvG");
    let copied = session.copy().unwrap();
    assert!(
        copied.starts_with("The Crossing\nParagraph 1 of the crossing."),
        "{copied}"
    );
    assert!(
        copied.ends_with("They found cafés where they had expected only sand."),
        "{copied}"
    );
}

#[test]
fn far_motion_is_jump_that_ctrl_o_goes_back_from_after_escape() {
    let mut session = TestSession::open();
    session.press("j");
    let page_left = session.lines();
    session.press("vG");
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.lines(), page_left);
    assert_eq!(session.word_under_cursor(), None);
}

fn half_page_line_count(session: &mut TestSession) -> usize {
    let text_size = session.text_size();
    let settings = session.view().settings;
    let page_dimensions = pages::Dimensions {
        window_width: WINDOW.width,
        window_height: WINDOW.height,
        line_spacing: settings.line_spacing,
        picked_alignment: settings.picked_alignment,
        long_words: settings.long_words,
        vertical_margin: settings.vertical_margin,
    };
    pages::lines_on_page(text_size, &page_dimensions) / 2
}

#[test]
fn ctrl_d_and_ctrl_u_move_cursor_by_half_as_many_lines_as_fit() {
    assert_ctrl_d_and_ctrl_u_go_as_far_as_lines(TestSession::open);
    assert_ctrl_d_and_ctrl_u_go_as_far_as_lines(|| {
        let mut session = TestSession::open();
        session.press("s");
        session.press_key(Key::Tab);
        session.press("99l");
        session.press_key(Key::Escape);
        session
    });
}

fn assert_ctrl_d_and_ctrl_u_go_as_far_as_lines(open: impl Fn() -> TestSession) {
    let mut session = open();
    let half = half_page_line_count(&mut session);
    assert!(half > 1);
    let mut by_lines = open();
    let mut is_where_lines_take_it = |session: &mut TestSession, lines: &str| {
        by_lines.press(lines);
        assert_eq!(session.view().cursor, by_lines.view().cursor);
        assert_eq!(session.selected_on_page(), by_lines.selected_on_page());
        assert_eq!(session.lines(), by_lines.lines());
    };
    session.press("vv");
    session.press_control('d');
    is_where_lines_take_it(&mut session, &format!("vv{half}j"));
    session.press("2");
    session.press_control('d');
    is_where_lines_take_it(&mut session, &format!("{}j", 2 * half));
    session.press_control('u');
    is_where_lines_take_it(&mut session, &format!("{half}k"));
}

#[test]
fn ctrl_d_past_chapter_end_stops_on_next_chapter_first_line_and_is_no_jump() {
    let mut session = TestSession::open();
    session.press("v99");
    session.press_control('d');
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press_control('u');
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_cursor(), None);
    session.press_control('d');
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn wheel_turns_page_and_puts_cursor_on_its_first_character() {
    let mut session = TestSession::open();
    session.press("vwv");
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    assert_eq!(session.first_line(), PAGE_AFTER_FIRST);
    assert_eq!(session.character_under_cursor().as_deref(), Some("P"));
    assert_eq!(session.selected_on_page().as_deref(), Some("P"));
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::None);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
    assert_eq!(session.selected_on_page().as_deref(), Some("The H"));
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.first_line(), PAGE_AFTER_FIRST);
}

#[test]
fn look_keys_and_wheel_with_control_keep_cursor_and_selection() {
    let mut session = TestSession::open();
    session.press("vwv2w");
    let cursor = session.view().cursor;
    let selected = session.selected_on_page();
    assert_eq!(selected.as_deref(), Some("Harbour Paragraph 1"));
    let keeps_them = |session: &TestSession| {
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_page(), selected);
    };
    session.press("+");
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
    session.press("-");
    assert_eq!(session.text_size(), Pixels(18.0));
    keeps_them(&session);
    let theme = session.view().settings.theme;
    session.press_control('r');
    assert_ne!(session.view().settings.theme, theme);
    keeps_them(&session);
    assert!(
        session
            .press_key(Key::Character('F'))
            .should_toggle_fullscreen
    );
    keeps_them(&session);
    session.press_control('g');
    assert!(matches!(
        session.view().shown_box,
        Some(boxes::View::Position(_))
    ));
    keeps_them(&session);
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::Control);
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
}

const WINDOW_TALL_ENOUGH_FOR_EVERY_KEY: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(1400.0),
};

fn keys_box_rows(session: &TestSession) -> Vec<String> {
    let Some(boxes::View::Keys(keys_box)) = session.view().shown_box else {
        return Vec::new();
    };
    keys_box
        .shown_rows
        .iter()
        .map(|row| match row {
            keys_box::Row::GroupName(name) => name.to_string(),
            keys_box::Row::Keys { keys, effect } => {
                let squares: Vec<&str> = keys
                    .iter()
                    .map(|binding_keys| binding_keys.square_text.as_str())
                    .collect();
                format!("  {}: {effect}", squares.join(" "))
            }
        })
        .collect()
}

#[test]
fn keys_box_lists_new_keys_in_their_groups() {
    let mut session = TestSession::open();
    session.send(Event::Resized(WINDOW_TALL_ENOUGH_FOR_EVERY_KEY));
    session.press("v?");
    assert_eq!(
        keys_box_rows(&session),
        [
            "Cursor",
            "  h l: character",
            "  w b e: word",
            "  j k: line",
            "  0 $: ends of the line",
            "  { }: paragraph",
            "  Ctrl-d Ctrl-u: half a page down, up",
            "  gg G: start, end of the book",
            "  ]] [[: next, previous chapter",
            "  N%: percent of the book",
            "  / n N: search",
            "Selection",
            "  v: select by character",
            "  V: select by line",
            "  o: other end",
            "  y: copy and leave",
            "  Esc: leave",
            "Boxes",
            "  Ctrl-g: position",
            "Look",
            "  + -: larger, smaller text",
            "  Ctrl-r: switch the theme",
            "  F: fullscreen",
        ]
    );
}

#[test]
fn search_moves_cursor_and_stretches_selection() {
    let mut session = TestSession::open();
    session.press("vv");
    session.search("coil");
    assert_eq!(session.word_under_cursor().as_deref(), Some("coil"));
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
    session.press("n");
    assert_eq!(session.word_under_cursor().as_deref(), Some("coil"));
    assert!(session.selected_on_page().unwrap().len() > 500);
    session.press("N");
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
}

#[test]
fn cursor_keeps_its_character_when_window_changes() {
    let mut session = TestSession::open();
    session.press("v30j");
    let cursor_before = session.view().cursor;
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(300.0),
    }));
    assert_eq!(session.view().cursor, cursor_before);
    assert_ne!(session.word_under_cursor(), None);
}

#[test]
fn text_copied_after_new_window_size_is_whole_selection() {
    let mut session = TestSession::open();
    session.press("vwv999je");
    session.send(Event::Resized(NARROW_WINDOW));
    let copied = session
        .send(Event::Key(Key::Character('y')))
        .text_to_copy
        .unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn motion_passes_over_empty_chapters_and_stays_in_book() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("vk");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("999j");
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), HARBOUR_AFTER_EMPTY_CHAPTER);
    assert_eq!(session.character_under_cursor().as_deref(), Some("."));
    session.press_key(Key::Escape);
    session.press("Gv999j");
    let last_page = session.lines();
    let last_word = session.word_under_cursor();
    assert_ne!(last_word, None);
    session.press("999j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.word_under_cursor(), last_word);
}

mod code;
mod floated_pictures;
mod floated_text;
mod pictures;
mod pictures_that_cannot_be_shown;
mod table_cells;
mod text_direction;
mod wide_tables;

#[test]
fn gg_and_capital_g_land_on_shown_text_ends() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("G");
    let last_page = session.lines();
    session.press("ggvG");
    assert_eq!(session.lines(), last_page);
    let cursor = session.view().cursor;
    assert_ne!(cursor, None);
    session.press("l");
    assert_eq!(session.view().cursor, cursor);
    session.press("gg");
    assert_eq!(session.chapter(), HARBOUR_AFTER_EMPTY_CHAPTER);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_cursor().as_deref(), Some("T"));
}
