use layout::{PageSettings, Pixels};

use crate::test_session::{
    BOOK_OF_EMPTY_CHAPTERS, CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE, NARROW_WINDOW, TestSession,
    WINDOW,
};
use crate::{Event, Key, KeyHeldWithTheWheel, KeysBoxRow, WheelDirection, WindowSize, boxes};

#[test]
fn v_shows_the_cursor_on_the_first_word_of_the_page() {
    let mut session = TestSession::open();
    assert_eq!(session.word_under_the_cursor(), None);
    session.press("jv");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("again,"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(session.selected_on_the_page(), None);
}

#[test]
fn v_shows_the_cursor_on_the_search_match_when_there_is_one() {
    let mut session = TestSession::open();
    session.search("quay");
    session.press("v");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("quay,"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("q"));
}

#[test]
fn the_visual_command_runs_by_its_name() {
    let mut session = TestSession::open();
    session.run("visual");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn every_motion_of_visual_mode_moves_the_cursor() {
    let mut session = TestSession::open();
    session.press("v");
    let mut after = |keys: &str| {
        session.press(keys);
        (
            session.word_under_the_cursor().unwrap(),
            session.character_under_the_cursor().unwrap(),
        )
    };
    let on = |word: &str, character: &str| (word.to_string(), character.to_string());
    assert_eq!(after("w"), on("Harbour", "H"));
    assert_eq!(after("e"), on("Harbour", "r"));
    assert_eq!(after("b"), on("Harbour", "H"));
    assert_eq!(after("2l"), on("Harbour", "r"));
    assert_eq!(after("h"), on("Harbour", "a"));
    assert_eq!(after("0"), on("The", "T"));
    assert_eq!(after("j"), on("Paragraph", "P"));
    assert_eq!(after("$"), on("and", "d"));
    assert_eq!(after("3j"), on("it.", "."));
    assert_eq!(after("}"), on("Paragraph", "P"));
    assert_eq!(after("3w"), on("the", "t"));
    assert_eq!(after("{"), on("Paragraph", "P"));
    assert_eq!(after("2{"), on("The", "T"));
    assert_eq!(after("k"), on("The", "T"));
}

#[test]
fn a_motion_past_the_last_line_turns_the_page_and_lands_on_its_first_line() {
    let mut session = TestSession::open();
    session.press("v19j");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("it."));
    session.press("j");
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("again,"));
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("it."));
}

#[test]
fn a_motion_past_the_end_of_a_chapter_lands_in_the_next_chapter() {
    let mut session = TestSession::open();
    session.press("v999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press("lk");
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_the_cursor(), None);
}

#[test]
fn no_motion_leaves_the_book_at_its_ends() {
    let mut session = TestSession::open();
    session.press("vk");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h{b");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn v_selects_by_character_and_y_copies_and_leaves() {
    let mut session = TestSession::open();
    session.press("vv");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("T"));
    session.press("2e");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour")
    );
    assert_eq!(session.copy().as_deref(), Some("The Harbour"));
    assert_eq!(session.word_under_the_cursor(), None);
    assert_eq!(session.selected_on_the_page(), None);
}

#[test]
fn y_with_no_selection_copies_nothing_and_leaves() {
    let mut session = TestSession::open();
    session.press("v");
    assert_eq!(session.copy(), None);
    assert_eq!(session.word_under_the_cursor(), None);
}

#[test]
fn copied_lines_are_running_text_with_no_hyphen_that_the_layout_added() {
    let mut session = TestSession::open();
    session.search("west be");
    session.press("n");
    assert!(
        session.lines().contains(
            &"Paragraph 3 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    session.press("vv2ew");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("west be fore n")
    );
    assert_eq!(session.copy().as_deref(), Some("west before n"));
}

#[test]
fn capital_v_selects_whole_lines_and_copies_them_as_running_text() {
    let mut session = TestSession::open();
    session.press("vj3wV");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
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
fn two_copied_blocks_are_set_apart_by_a_line_break() {
    let mut session = TestSession::open();
    session.press("vVj");
    assert_eq!(
        session.copy().as_deref(),
        Some("The Harbour\nParagraph 1 of the harbour. A boy sat on a coil of rope and")
    );
}

#[test]
fn the_key_of_the_selection_drops_it_and_the_other_key_switches_its_kind() {
    let mut session = TestSession::open();
    session.press("vjvw");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    session.press("V");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    session.press("v");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    session.press("v");
    assert_eq!(session.selected_on_the_page(), None);
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("1"));
}

#[test]
fn o_moves_the_cursor_to_the_other_end_of_the_selection() {
    let mut session = TestSession::open();
    session.press("vwvw");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("Harbour P"));
    session.press("o");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("Harbour"));
    session.press("b");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour P")
    );
}

#[test]
fn a_selection_runs_across_pages_and_chapters() {
    let mut session = TestSession::open();
    session.press("vwv999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.selected_on_the_page().as_deref(), Some("T"));
    session.press("e");
    let copied = session.copy().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn o_goes_to_the_other_end_in_another_chapter() {
    let mut session = TestSession::open();
    session.press("vwv999jo");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("Harbour"));
    assert!(
        session
            .selected_on_the_page()
            .unwrap()
            .starts_with("Harbour Paragraph 1")
    );
}

#[test]
fn escape_leaves_visual_mode_at_any_step() {
    let mut session = TestSession::open();
    session.press("vv2w");
    session.press_key(Key::Escape);
    assert_eq!(session.word_under_the_cursor(), None);
    assert_eq!(session.selected_on_the_page(), None);
    session.press("j");
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_keys_of_normal_mode_left_out_of_visual_mode_do_nothing_in_it() {
    let mut session = TestSession::open();
    session.press("Gggvwv");
    let page = session.lines();
    let cursor = session.view().cursor;
    let selected = session.selected_on_the_page();
    let does_nothing = |session: &mut TestSession| {
        assert_eq!(session.view().shown_box, None);
        assert_eq!(session.view().link_labels, None);
        assert_eq!(session.command_box(), "closed");
        assert_eq!(session.lines(), page);
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_the_page(), selected);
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
fn gg_capital_g_and_double_brackets_move_the_cursor_as_far_as_in_normal_mode() {
    let mut session = TestSession::open();
    session.press("v3wG");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("sand."));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press("gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("]]");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("[[");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("3]]");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.first_line(), "The Island");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn a_count_before_gg_or_capital_g_does_nothing_in_visual_mode() {
    let mut session = TestSession::open();
    session.press("vw");
    let cursor = session.view().cursor;
    session.press("5G5gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.view().cursor, cursor);
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn a_count_before_a_percent_sign_moves_the_cursor_to_that_percent_of_the_book() {
    let mut in_normal_mode = TestSession::open();
    in_normal_mode.press("50%");
    let mut session = TestSession::open();
    session.press("v50%");
    assert_eq!(session.place(), in_normal_mode.place());
    assert_eq!(session.lines(), in_normal_mode.lines());
    let cursor = session.view().cursor.unwrap();
    assert!(cursor.start >= session.place().characters_from_chapter_start);
    session.press("%101%");
    assert_eq!(session.view().cursor, Some(cursor));
}

#[test]
fn v_capital_g_and_y_copy_everything_to_the_last_character_of_the_book() {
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
fn a_far_motion_of_visual_mode_is_a_jump_that_ctrl_o_goes_back_from_after_escape() {
    let mut session = TestSession::open();
    session.press("j");
    let page_left = session.lines();
    session.press("vG");
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.lines(), page_left);
    assert_eq!(session.word_under_the_cursor(), None);
}

fn half_rows_on_page(session: &mut TestSession) -> usize {
    let text_size = session.text_size();
    let settings = session.view().settings;
    let page_settings = PageSettings {
        window_width: WINDOW.width,
        window_height: WINDOW.height,
        line_spacing: settings.line_spacing,
        vertical_margin_in_lines: settings.vertical_margin_in_lines,
    };
    layout::rows_on_a_page(text_size, &page_settings) / 2
}

#[test]
fn ctrl_d_and_ctrl_u_move_the_cursor_by_half_the_lines_of_a_page() {
    let mut session = TestSession::open();
    let half = half_rows_on_page(&mut session);
    assert!(half > 1);
    let mut by_lines = TestSession::open();
    let mut is_where_lines_take_it = |session: &mut TestSession, lines: &str| {
        by_lines.press(lines);
        assert_eq!(session.view().cursor, by_lines.view().cursor);
        assert_eq!(
            session.selected_on_the_page(),
            by_lines.selected_on_the_page()
        );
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
fn ctrl_d_past_the_end_of_a_chapter_stops_on_its_first_line_and_is_no_jump() {
    let mut session = TestSession::open();
    session.press("v99");
    session.press_control('d');
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press_control('u');
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_the_cursor(), None);
    session.press_control('d');
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn the_wheel_in_visual_mode_turns_a_page_and_puts_the_cursor_on_its_first_character() {
    let mut session = TestSession::open();
    session.press("vwv");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(session.selected_on_the_page().as_deref(), Some("a"));
    session.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    assert_eq!(session.selected_on_the_page().as_deref(), Some("The H"));
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_look_keys_and_the_wheel_with_control_keep_the_cursor_and_the_selection() {
    let mut session = TestSession::open();
    session.press("vwv2w");
    let cursor = session.view().cursor;
    let selected = session.selected_on_the_page();
    assert_eq!(selected.as_deref(), Some("Harbour Paragraph 1"));
    let keeps_them = |session: &TestSession| {
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_the_page(), selected);
    };
    session.press("+");
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
    session.press("-");
    assert_eq!(session.text_size(), Pixels(18.0));
    keeps_them(&session);
    let theme = session.view().theme;
    session.press_control('r');
    assert_ne!(session.view().theme, theme);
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
    session.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
}

const WINDOW_TALL_ENOUGH_FOR_EVERY_KEY: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(1400.0),
};

fn rows_of_the_keys_box(session: &TestSession) -> Vec<String> {
    let Some(boxes::View::Keys(keys_box)) = session.view().shown_box else {
        return Vec::new();
    };
    keys_box
        .shown_rows
        .iter()
        .map(|row| match row {
            KeysBoxRow::GroupName(name) => name.to_string(),
            KeysBoxRow::Keys {
                keys,
                what_the_keys_do,
            } => {
                let squares: Vec<&str> = keys
                    .iter()
                    .map(|keys_of_a_binding| keys_of_a_binding.in_the_square.as_str())
                    .collect();
                format!("  {}: {what_the_keys_do}", squares.join(" "))
            }
        })
        .collect()
}

#[test]
fn the_keys_box_of_visual_mode_lists_the_new_keys_in_their_groups() {
    let mut session = TestSession::open();
    session.send(Event::Resized(WINDOW_TALL_ENOUGH_FOR_EVERY_KEY));
    session.press("v?");
    assert_eq!(
        rows_of_the_keys_box(&session),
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
fn a_search_in_visual_mode_moves_the_cursor_and_stretches_the_selection() {
    let mut session = TestSession::open();
    session.press("vv");
    session.search("coil");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("coil"));
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
    session.press("n");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("coil"));
    assert!(session.selected_on_the_page().unwrap().len() > 500);
    session.press("N");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
}

#[test]
fn the_cursor_keeps_its_character_when_the_window_changes() {
    let mut session = TestSession::open();
    session.press("v30j");
    let cursor_before = session.view().cursor;
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(300.0),
    }));
    assert_eq!(session.view().cursor, cursor_before);
    assert_ne!(session.word_under_the_cursor(), None);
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
fn a_motion_of_visual_mode_passes_over_empty_chapters_and_stays_in_the_book() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("vk");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("999j");
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press_key(Key::Escape);
    session.press("Gv999j");
    let last_page = session.lines();
    let last_word = session.word_under_the_cursor();
    assert_ne!(last_word, None);
    session.press("999j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.word_under_the_cursor(), last_word);
}

#[test]
fn gg_and_capital_g_of_visual_mode_land_on_the_ends_of_the_text_that_shows() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("G");
    let last_page = session.lines();
    session.press("ggvG");
    assert_eq!(session.lines(), last_page);
    let cursor = session.view().cursor;
    assert_ne!(cursor, None);
    session.press("l");
    assert_eq!(session.view().cursor, cursor);
    session.press("gg");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}
