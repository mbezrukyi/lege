use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

const BOOK: &str = "links";
const LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE: &str = "a";
const LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER: &str = "c";
const LABEL_OF_THE_LINK_TO_THE_GAZETTEER: &str = "e";
const LINKS_OF_THE_GAZETTEER: usize = 27;

#[test]
fn f_shows_a_link_label_of_one_letter_after_each_link() {
    let mut reader = TestReader::open(BOOK);
    assert!(reader.link_labels().is_empty());
    reader.press("f");
    assert_eq!(reader.link_labels(), ["a", "b", "c", "d", "e", "f"]);
    reader.press("escape");
    assert!(reader.link_labels().is_empty());
}

#[test]
fn typing_a_link_label_follows_the_link_and_ctrl_o_comes_back() {
    let mut reader = TestReader::open(BOOK);
    let page_of_the_index = reader.lines_of_the_page();
    reader.press("f");
    reader.press(LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE);
    assert!(reader.link_labels().is_empty());
    assert!(reader.lines_of_the_page().contains("The Lighthouse\n"));
    reader.press("ctrl-o");
    assert_eq!(reader.lines_of_the_page(), page_of_the_index);
}

#[test]
fn a_page_with_27_links_gives_every_link_label_two_letters() {
    let mut reader = TestReader::open(BOOK);
    reader.press("f");
    reader.press(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    assert!(reader.lines_of_the_page().contains("The Gazetteer\n"));
    reader.press("f");
    let link_labels = reader.link_labels();
    assert_eq!(link_labels.len(), LINKS_OF_THE_GAZETTEER);
    assert_eq!(link_labels[0], "aa");
    assert_eq!(link_labels[25], "az");
    assert_eq!(link_labels[26], "ba");
    reader.press("b");
    assert_eq!(reader.link_labels(), ["ba"]);
    reader.press("a");
    assert!(reader.lines_of_the_page().contains("The Index\n"));
}

#[test]
fn a_link_whose_target_is_missing_shows_an_error_and_keeps_the_page() {
    let mut reader = TestReader::open(BOOK);
    let page_of_the_index = reader.lines_of_the_page();
    reader.press("f");
    reader.press(LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER);
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box, error: the link's target is not in the book\n"
    );
    assert_eq!(reader.lines_of_the_page(), page_of_the_index);
}

#[test]
fn a_click_on_a_link_follows_it() {
    let mut reader = TestReader::open(BOOK);
    reader.click_on_the_word("pilot");
    assert!(reader.lines_of_the_page().contains("The Index\n"));
    reader.click_on_the_word("gazetteer");
    assert!(reader.lines_of_the_page().contains("The Gazetteer\n"));
}

#[test]
fn the_link_labels_grow_with_the_text_size() {
    let mut reader = TestReader::open(BOOK);
    reader.press("f");
    let accent_pixels_at_the_first_text_size = reader.pixel_count_of_the_accent();
    reader.press("escape");
    reader.type_keys("++++");
    reader.press("f");
    assert!(reader.pixel_count_of_the_accent() > accent_pixels_at_the_first_text_size * 3 / 2);
}

#[test]
fn the_link_labels_are_drawn_as_their_reference_image() {
    let mut reader = TestReader::open(BOOK);
    reader.press("f");
    assert_matches_reference("the-link-labels", &reader.picture_of_the_window());
}
