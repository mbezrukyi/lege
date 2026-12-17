use content::{ChapterIndex, CharacterCount, LinkTarget};
use layout::LinkOfThePage;

use super::{AfterALetter, LinkLabels};
use crate::test_session::{NARROW_WINDOW, TestSession, test_folder};
use crate::{Event, Key, Start};

fn links(count: usize) -> Vec<LinkOfThePage> {
    (0..count)
        .map(|index| LinkOfThePage {
            characters: CharacterCount(index * 10)..CharacterCount(index * 10 + 5),
            target: LinkTarget::InBook {
                chapter: ChapterIndex(index),
                anchor: None,
            },
        })
        .collect()
}

fn to_chapter(index: usize) -> AfterALetter {
    AfterALetter::Follow(LinkTarget::InBook {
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
fn a_page_with_no_link_has_no_link_labels() {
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
fn the_letter_of_a_label_follows_its_link() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('c'), to_chapter(2));
}

#[test]
fn a_label_of_two_letters_is_followed_at_its_last_letter() {
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterALetter::MoreLettersToCome);
    assert_eq!(letters_of(&labels), ["ba", "bb", "bc", "bd"]);
    assert_eq!(labels.type_letter('d'), to_chapter(29));
}

#[test]
fn a_letter_that_starts_no_label_fits_none() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('x'), AfterALetter::NoLabelFits);
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterALetter::MoreLettersToCome);
    assert_eq!(labels.type_letter('z'), AfterALetter::NoLabelFits);
}

const BOOK_OF_LINKS: &str = "links";
const CHAPTER_OF_THE_INDEX: usize = 0;
const CHAPTER_OF_THE_COAST: usize = 1;
const CHAPTER_OF_THE_GAZETTEER: usize = 2;
const LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE: &str = "a";
const LABEL_OF_THE_WEB_LINK: &str = "b";
const LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER: &str = "c";
const LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR: &str = "d";
const LABEL_OF_THE_LINK_TO_THE_GAZETTEER: &str = "e";
const LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY: &str = "f";
const ERROR_OF_A_LINK_WITH_NO_TARGET: &str = "error: the link's target is not in the book";

#[test]
fn f_shows_a_link_label_of_one_letter_for_each_link_of_the_page() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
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
        ]
    );
}

#[test]
fn escape_or_a_key_that_fits_no_link_label_leaves_link_mode_and_does_nothing_else() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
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
fn the_letter_of_a_link_label_follows_the_link_to_its_anchor_as_a_jump() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place_of_the_index = session.place();
    session.follow(LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_COAST);
    assert_ne!(session.first_line(), "The Coast");
    assert!(session.lines().contains(&"The Lighthouse".to_string()));
    session.press_control('o');
    assert_eq!(session.place(), place_of_the_index);
}

#[test]
fn a_link_to_a_chapter_goes_to_its_first_page() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    assert_eq!(session.first_line(), "The Gazetteer");
}

#[test]
fn a_link_to_an_anchor_of_the_shown_chapter_is_a_jump_too() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
    assert_eq!(session.command_box(), "closed");
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    session.press_control('o');
    session.press_control('o');
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_web_link_asks_for_its_address_to_be_opened_and_keeps_the_place() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    let response = session.follow(LABEL_OF_THE_WEB_LINK);
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    assert_eq!(session.place(), place);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.press_key(Key::Escape).web_address_to_open, None);
}

#[test]
fn a_link_whose_target_is_missing_shows_an_error_and_keeps_the_place() {
    for label in [
        LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER,
        LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR,
    ] {
        let mut session = TestSession::open_book(BOOK_OF_LINKS);
        let place = session.place();
        let first_line = session.first_line();
        session.follow(label);
        assert_eq!(session.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
        assert_eq!(session.place(), place);
        assert_eq!(session.first_line(), first_line);
        session.press_control('o');
        assert_eq!(session.place(), place);
        assert_eq!(session.command_box(), "closed");
    }
}

#[test]
fn past_26_links_every_link_label_has_two_letters_and_the_last_letter_follows() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    session.press("f");
    let labels = session.link_labels().unwrap();
    assert_eq!(labels.len(), 27);
    assert_eq!(labels[0], "aa Aldport");
    assert_eq!(labels[25], "az Ashby");
    assert_eq!(labels[26], "ba Byre");
    session.press("b");
    assert_eq!(session.link_labels().unwrap(), ["ba Byre"]);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    session.press("a");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_click_on_a_link_follows_it_and_a_click_beside_it_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    session.click_on_the_word("pilot");
    assert_eq!(session.place(), place);
    session.click_on_the_word("gazetteer");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    session.press_control('o');
    assert_eq!(session.place(), place);
    let response = session.click_on_the_word("tide");
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    session.click_on_the_word("lost");
    assert_eq!(session.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
}

#[test]
fn a_click_on_a_link_under_the_command_box_or_a_box_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    session.press(":");
    session.click_on_the_word("gazetteer");
    assert_eq!(session.command_box(), ":[]");
    session.press_key(Key::Escape);
    session.press("t");
    session.click_on_the_word("gazetteer");
    assert!(session.view().shown_box.is_some());
    assert_eq!(session.place(), place);
}

#[test]
fn a_click_on_a_link_while_link_labels_show_follows_it_and_leaves_link_mode() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.press("f");
    session.click_on_the_word("gazetteer");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
}

#[test]
fn links_runs_by_its_name() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.run("links");
    assert_eq!(session.link_labels().unwrap().len(), 6);
}

#[test]
fn f_on_a_page_with_no_link_or_in_the_empty_window_does_nothing() {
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
fn the_link_labels_go_away_when_the_page_is_laid_out_again() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.press("f");
    session.send(Event::Resized(NARROW_WINDOW));
    assert_eq!(session.link_labels(), None);
}
