use content::{ChapterIndex, CharacterCount, LinkTarget, WebAddress};
use layout::links::Link;

use super::{AfterLetter, LinkLabels};
use crate::test_session::{
    BOOK_WITH_FLOATED_PICTURES, BOOK_WITH_REPEATED_HEADS, NARROW_WINDOW, TestSession, test_folder,
};
use crate::{Event, Key, Start};

const KEEPERS_FIRST_LINE: &str = "Three keepers shared the lamp.";

fn links(count: usize) -> Vec<Link> {
    (0..count)
        .map(|index| Link {
            characters: CharacterCount(index * 10)..CharacterCount(index * 10 + 5),
            target: LinkTarget::InBook {
                chapter: ChapterIndex(index),
                anchor: None,
            },
        })
        .collect()
}

fn to_chapter(index: usize) -> AfterLetter {
    AfterLetter::Follow(LinkTarget::InBook {
        chapter: ChapterIndex(index),
        anchor: None,
    })
}

fn letters_of(labels: &LinkLabels) -> Vec<&str> {
    labels
        .that_still_fit()
        .iter()
        .map(|label| label.letters.as_str())
        .collect()
}

#[test]
fn page_with_no_link_has_no_link_labels() {
    assert!(LinkLabels::of(&[]).is_none());
}

#[test]
fn up_to_26_links_get_one_letter_each() {
    let labels = LinkLabels::of(&links(26)).unwrap();
    let letters = letters_of(&labels);
    assert_eq!(letters.len(), 26);
    assert_eq!(letters[0], "a");
    assert_eq!(letters[25], "z");
}

#[test]
fn past_26_links_every_link_gets_two_letters() {
    let labels = LinkLabels::of(&links(27)).unwrap();
    let letters = letters_of(&labels);
    assert_eq!(letters.len(), 27);
    assert_eq!(letters[0], "aa");
    assert_eq!(letters[25], "az");
    assert_eq!(letters[26], "ba");
}

#[test]
fn label_letter_follows_its_link() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('c'), to_chapter(2));
}

#[test]
fn label_with_two_letters_is_followed_at_its_last_letter() {
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterLetter::MoreLettersToCome);
    assert_eq!(letters_of(&labels), ["ba", "bb", "bc", "bd"]);
    assert_eq!(labels.type_letter('d'), to_chapter(29));
}

#[test]
fn letter_that_starts_no_label_fits_none() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('x'), AfterLetter::NoLabelFits);
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterLetter::MoreLettersToCome);
    assert_eq!(labels.type_letter('z'), AfterLetter::NoLabelFits);
}

const BOOK_WITH_LINKS: &str = "links";
const INDEX_CHAPTER: usize = 0;
const COAST_CHAPTER: usize = 1;
const GAZETTEER_CHAPTER: usize = 2;
const LIGHTHOUSE_LINK_LABEL: &str = "a";
const WEB_LINK_LABEL: &str = "b";
const MISSING_CHAPTER_LINK_LABEL: &str = "c";
const MISSING_ANCHOR_LINK_LABEL: &str = "d";
const GAZETTEER_LINK_LABEL: &str = "e";
const LAST_ENTRY_LINK_LABEL: &str = "f";
const MISSING_LINK_TARGET_ERROR: &str = "error: the link's target is not in the book";

#[test]
fn f_shows_one_letter_link_label_for_each_link_on_page() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    assert_eq!(session.link_labels(), None);
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        [
            "a the lighthouse",
            "b tide tables",
            "c the lost chart",
            "d torn note",
            "e the gazetteer",
            "f the last entry",
            "g [1]",
        ]
    );
}

#[test]
fn escape_or_key_that_fits_no_link_label_leaves_link_mode_and_does_nothing_else() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    let place = session.place();
    session.press("f");
    session.press_key(Key::Escape);
    assert_eq!(session.link_labels(), None);
    session.press("fj");
    assert_eq!(session.link_labels(), None);
    session.press("f");
    session.press_key(Key::Enter);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.place(), place);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn link_label_letter_follows_link_to_its_anchor_as_jump() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    let index_place = session.place();
    session.follow(LIGHTHOUSE_LINK_LABEL);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), COAST_CHAPTER);
    assert_ne!(session.first_line(), "The Coast");
    assert!(session.lines().contains(&"The Lighthouse".to_string()));
    session.press_control('o');
    assert_eq!(session.place(), index_place);
}

#[test]
fn link_to_chapter_goes_to_its_first_page() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.follow(GAZETTEER_LINK_LABEL);
    assert_eq!(session.chapter(), GAZETTEER_CHAPTER);
    assert_eq!(session.first_line(), "The Gazetteer");
}

#[test]
fn link_to_anchor_in_shown_chapter_is_jump_too() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.follow(LAST_ENTRY_LINK_LABEL);
    assert_eq!(session.chapter(), INDEX_CHAPTER);
    assert_eq!(session.command_box(), "closed");
    session.follow(GAZETTEER_LINK_LABEL);
    session.press_control('o');
    session.press_control('o');
    assert_eq!(session.chapter(), INDEX_CHAPTER);
}

#[test]
fn web_link_asks_for_its_address_to_be_opened_and_keeps_place() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    let place = session.place();
    let response = session.follow(WEB_LINK_LABEL);
    assert_eq!(
        response.web_address_to_open,
        Some(WebAddress("https://example.org/tides".to_string()))
    );
    assert_eq!(session.place(), place);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.press_key(Key::Escape).web_address_to_open, None);
}

#[test]
fn link_whose_target_is_missing_shows_error_and_keeps_place() {
    for label in [MISSING_CHAPTER_LINK_LABEL, MISSING_ANCHOR_LINK_LABEL] {
        let mut session = TestSession::open_book(BOOK_WITH_LINKS);
        let place = session.place();
        let first_line = session.first_line();
        session.follow(label);
        assert_eq!(session.command_box(), MISSING_LINK_TARGET_ERROR);
        assert_eq!(session.place(), place);
        assert_eq!(session.first_line(), first_line);
        session.press_control('o');
        assert_eq!(session.place(), place);
        assert_eq!(session.command_box(), "closed");
    }
}

#[test]
fn past_26_links_every_link_label_has_two_letters_and_last_letter_follows() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.follow(GAZETTEER_LINK_LABEL);
    session.press("f");
    let labels = session.link_labels().unwrap();
    assert_eq!(labels.len(), 27);
    assert_eq!(labels[0], "aa Aldport");
    assert_eq!(labels[25], "az Ashby");
    assert_eq!(labels[26], "ba Byre");
    session.press("b");
    assert_eq!(session.link_labels().unwrap(), ["ba Byre"]);
    assert_eq!(session.chapter(), GAZETTEER_CHAPTER);
    session.press("a");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), INDEX_CHAPTER);
}

#[test]
fn click_on_link_follows_it_and_click_beside_it_does_nothing() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    let place = session.place();
    session.click_on_word("pilot");
    assert_eq!(session.place(), place);
    session.click_on_word("gazetteer");
    assert_eq!(session.chapter(), GAZETTEER_CHAPTER);
    session.press_control('o');
    assert_eq!(session.place(), place);
    let response = session.click_on_word("tide");
    assert_eq!(
        response.web_address_to_open,
        Some(WebAddress("https://example.org/tides".to_string()))
    );
    session.click_on_word("lost");
    assert_eq!(session.command_box(), MISSING_LINK_TARGET_ERROR);
}

#[test]
fn click_on_link_under_command_box_or_box_does_nothing() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    let place = session.place();
    session.press(":");
    session.click_on_word("gazetteer");
    assert_eq!(session.command_box(), ":[]");
    session.press_key(Key::Escape);
    session.press("t");
    session.click_on_word("gazetteer");
    assert!(session.view().shown_box.is_some());
    assert_eq!(session.place(), place);
}

#[test]
fn click_on_link_while_link_labels_show_follows_it_and_leaves_link_mode() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.press("f");
    session.click_on_word("gazetteer");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), GAZETTEER_CHAPTER);
}

#[test]
fn links_runs_by_its_name() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.run("links");
    assert_eq!(session.link_labels().unwrap().len(), 7);
}

#[test]
fn f_on_page_with_no_link_or_in_empty_window_does_nothing() {
    let mut session = TestSession::open();
    session.press("f");
    assert_eq!(session.link_labels(), None);
    session.press("j");
    assert_ne!(session.first_line(), "The Harbour");
    let mut session = TestSession::start(Start::LastBook, &test_folder::empty());
    session.press_key(Key::Character('f'));
    assert!(session.view().link_labels.is_none());
}

#[test]
fn link_labels_go_away_when_page_is_laid_out_again() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKS);
    session.press("f");
    session.send(Event::Resized(NARROW_WINDOW));
    assert_eq!(session.link_labels(), None);
}

const BOOK_WITH_LINKED_PICTURES: &str = "pictures-that-are-links";
const HARBOUR_BOARD_CHAPTER: usize = 1;
const CAPTION_CHAPTER: usize = 1;
const HARBOUR_BOARD_PICTURE: usize = 0;
const SIGN_PICTURE: usize = 1;
const TRUST_LINK_LABELS: [&str; 3] = ["d", "e", "f"];

fn web_address(address: &str) -> Option<WebAddress> {
    Some(WebAddress(address.to_string()))
}

#[test]
fn f_gives_every_picture_in_link_its_own_link_label() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKED_PICTURES);
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        [
            "a [harbour-board.png]",
            "b [sign.png]",
            "c the [beacon.png] keeper",
            "d 12 Quay Street",
            "e [lighthouse-trust.png]",
            "f [harbour-board.png]",
            "g the lost chart",
            "h [beacon.png]",
        ]
    );
}

#[test]
fn link_label_on_link_with_only_picture_follows_it() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKED_PICTURES);
    session.follow("a");
    assert_eq!(session.chapter(), HARBOUR_BOARD_CHAPTER);
    assert_eq!(session.first_line(), "The Harbour Board");
}

#[test]
fn link_label_on_floated_picture_in_link_follows_it() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_PICTURES);
    session.press("]]]]]]f");
    assert_eq!(session.link_labels().unwrap(), ["a [keeper.png]"]);
    session.press("a");
    assert_eq!(session.chapter(), CAPTION_CHAPTER);
}

#[test]
fn links_with_one_target_that_touch_keep_link_label_each_that_follows_it() {
    for label in TRUST_LINK_LABELS {
        let mut session = TestSession::open_book(BOOK_WITH_LINKED_PICTURES);
        assert_eq!(
            session.follow(label).web_address_to_open,
            web_address("https://example.org/trust")
        );
    }
}

#[test]
fn click_anywhere_on_picture_in_link_follows_it() {
    let mut session = TestSession::open_book(BOOK_WITH_LINKED_PICTURES);
    assert_eq!(
        session.click_on_picture(SIGN_PICTURE).web_address_to_open,
        web_address("https://example.org/sign")
    );
    session.click_on_picture(HARBOUR_BOARD_PICTURE);
    assert_eq!(session.chapter(), HARBOUR_BOARD_CHAPTER);
}

#[test]
fn link_in_repeated_head_or_foot_is_followed_by_its_link_label_or_click() {
    let next_page = || {
        let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
        session.press("j");
        assert!(session.first_line().starts_with("Hour"));
        session
    };
    let mut session = next_page();
    let first_line = session.first_line();
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        ["a Keeper\u{2019}s sky", "b by hand"]
    );
    session.press("a");
    assert_eq!(session.first_line(), KEEPERS_FIRST_LINE);
    session.press_control('o');
    assert_eq!(session.first_line(), first_line);
    session.follow("b");
    assert_eq!(session.first_line(), KEEPERS_FIRST_LINE);
    for word_in_link in ["sky", "hand"] {
        let mut session = next_page();
        session.click_on_word(word_in_link);
        assert_eq!(session.first_line(), KEEPERS_FIRST_LINE);
    }
}
