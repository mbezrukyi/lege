use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Drawing, Line, Page, Picture, Word};
use layout::{Pixels, Tone};

use super::{BookOnOneThread, TEXT_SIZE, setup_with};
use crate::PageSetup;

const BOOK: &str = "pictures-that-cannot-be-shown";
const HALF_A_FILE: ChapterIndex = ChapterIndex(1);
const IN_A_LINE: ChapterIndex = ChapterIndex(2);
const ALONE: ChapterIndex = ChapterIndex(3);
const ONLY_FRAME: ChapterIndex = ChapterIndex(4);
const ONLY_RECTANGLE: ChapterIndex = ChapterIndex(5);
const ONLY_EMPTY_SPACE: ChapterIndex = ChapterIndex(6);
const ONLY_EMPTY_ROW: ChapterIndex = ChapterIndex(7);
const TALL_WINDOW: Pixels = Pixels(3000.0);
const RECTANGLE_WIDTH: f32 = 0.5;
const CAP_HEIGHT: f32 = 0.7;
const GIVEN_WIDTH: Pixels = Pixels(40.0);
const GIVEN_HEIGHT: Pixels = Pixels(20.0);
const GIVEN_HEIGHT_ALONE: Pixels = Pixels(30.0);
const BOX_WIDTH: Pixels = Pixels(120.0);
const BOX_HEIGHT: Pixels = Pixels(60.0);
const NARROW_BOX_WIDTH: Pixels = Pixels(60.0);
const NARROW_BLOCK_WIDTH: Pixels = Pixels(100.0);
const BLOCK_HEIGHT: Pixels = Pixels(100.0);
const HALF_HARBOUR_WIDTH: Pixels = Pixels(60.0);
const HALF_HARBOUR_HEIGHT: Pixels = Pixels(40.0);
const ROUNDING_ERROR: f32 = 0.01;

fn tall_setup() -> PageSetup {
    let mut setup = setup_with(TEXT_SIZE);
    setup.dimensions.window_height = TALL_WINDOW;
    setup
}

fn pages_of(chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::open(BOOK);
    book.lay_out_whole_for(tall_setup());
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn lines_of(chapter: ChapterIndex) -> Vec<Line> {
    pages_of(chapter)
        .iter()
        .flat_map(|page| page.lines.clone())
        .collect()
}

fn line_starting(lines: &[Line], first_word: &str) -> Line {
    lines
        .iter()
        .find(|line| {
            line.words
                .first()
                .is_some_and(|word| word.text == first_word)
        })
        .unwrap_or_else(|| panic!("no line starts with {first_word}"))
        .clone()
}

fn line_after(lines: &[Line], first_word: &str) -> Line {
    let index = lines
        .iter()
        .position(|line| {
            line.words
                .first()
                .is_some_and(|word| word.text == first_word)
        })
        .unwrap_or_else(|| panic!("no line starts with {first_word}"));
    lines[index + 1].clone()
}

fn word<'a>(line: &'a Line, text: &str) -> &'a Word {
    line.words
        .iter()
        .find(|word| word.text == text)
        .unwrap_or_else(|| panic!("the line holds no word {text}"))
}

fn right_of(word: &Word) -> Pixels {
    word.left + word.width
}

fn gap_between_a_and_b(line: &Line) -> Pixels {
    word(line, "b").left - right_of(word(line, "a"))
}

fn only_picture(line: &Line) -> &Picture {
    let [picture] = line.pictures.as_slice() else {
        panic!("the line holds {} pictures", line.pictures.len());
    };
    picture
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR,
        "{one:?} is not {other:?}"
    );
}

fn assert_frame(picture: &Picture, width: Pixels, height: Pixels) {
    assert_eq!(picture.drawing, Drawing::Frame);
    assert_near(picture.width, width);
    assert_near(picture.height, height);
}

fn assert_rectangle(picture: &Picture) {
    assert_frame(picture, TEXT_SIZE * RECTANGLE_WIDTH, TEXT_SIZE * CAP_HEIGHT);
}

fn grey_words(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .flat_map(|line| &line.words)
        .filter(|word| word.style.tone == Tone::Grey)
        .map(|word| word.text.clone())
        .collect()
}

#[test]
fn description_of_picture_that_cannot_be_shown_is_grey_words_of_its_line() {
    let lines = lines_of(IN_A_LINE);
    for (first_word, description) in [("Words", "xor"), ("Unknown", "tif"), ("Spoiled", "bad")] {
        let line = line_starting(&lines, first_word);
        let grey = word(&line, description);
        assert_eq!(grey.style.tone, Tone::Grey);
        assert!(grey.characters_in_chapter.is_some());
        assert_eq!(grey.left, right_of(word(&line, "a")));
        assert_eq!(word(&line, "b").left, right_of(grey));
        assert!(line.pictures.is_empty());
    }
}

#[test]
fn picture_with_both_sides_and_no_words_is_empty_frame_of_that_size() {
    let lines = lines_of(IN_A_LINE);
    for first_word in ["Framed", "Outlined"] {
        let line = line_starting(&lines, first_word);
        assert_frame(only_picture(&line), GIVEN_WIDTH, GIVEN_HEIGHT);
        assert_near(gap_between_a_and_b(&line), GIVEN_WIDTH);
    }
}

#[test]
fn one_side_stays_as_empty_space_or_with_small_rectangle_in_it() {
    let lines = lines_of(IN_A_LINE);
    let row_height = line_starting(&lines, "Words").height;
    let gap = line_starting(&lines, "Gap");
    assert!(gap.pictures.is_empty());
    assert_near(gap_between_a_and_b(&gap), GIVEN_WIDTH);
    let tall = line_starting(&lines, "Tall");
    assert!(tall.pictures.is_empty());
    assert!(tall.height > row_height);
    assert_near(gap_between_a_and_b(&tall), Pixels::ZERO);
    let spaced = line_starting(&lines, "Spaced");
    assert_rectangle(only_picture(&spaced));
    assert_eq!(only_picture(&spaced).left, right_of(word(&spaced, "a")));
    assert_near(gap_between_a_and_b(&spaced), GIVEN_WIDTH);
    let lifted = line_starting(&lines, "Lifted");
    let rectangle = only_picture(&lifted);
    assert_rectangle(rectangle);
    assert_near(lifted.baseline - rectangle.top, GIVEN_HEIGHT_ALONE);
}

#[test]
fn picture_with_no_side_shows_nothing_with_empty_description_and_rectangle_with_none() {
    let lines = lines_of(IN_A_LINE);
    for first_word in ["Closed", "Limited"] {
        let line = line_starting(&lines, first_word);
        assert!(line.pictures.is_empty());
        assert_near(gap_between_a_and_b(&line), Pixels::ZERO);
    }
    let marked = line_starting(&lines, "Marked");
    assert_rectangle(only_picture(&marked));
    assert_near(
        only_picture(&marked).top + only_picture(&marked).height,
        marked.baseline,
    );
}

#[test]
fn picture_that_keeps_its_place_shows_its_words_at_its_top() {
    let lines = lines_of(IN_A_LINE);
    let boxed = line_starting(&lines, "Boxed");
    assert!(boxed.pictures.is_empty());
    assert_near(gap_between_a_and_b(&boxed), BOX_WIDTH);
    assert!(boxed.height >= BOX_HEIGHT);
    let chart = line_starting(&lines, "chart");
    assert_eq!(chart.words[0].style.tone, Tone::Grey);
    assert_eq!(chart.words[0].left, right_of(word(&boxed, "a")));
    assert_near(chart.top, boxed.baseline - BOX_HEIGHT);
}

#[test]
fn place_grows_until_every_word_of_description_shows() {
    let lines = lines_of(IN_A_LINE);
    let grown = line_starting(&lines, "Grown");
    let box_left = right_of(word(&grown, "a"));
    let rows: Vec<Line> = lines
        .iter()
        .filter(|line| line.words.iter().all(|word| word.style.tone == Tone::Grey))
        .filter(|line| line.words.first().is_some_and(|word| word.left == box_left))
        .filter(|line| line.top >= grown.top && line.top < grown.top + grown.height)
        .cloned()
        .collect();
    assert_eq!(
        grey_words(&rows).concat().replace('-', ""),
        "achartofthewholeharbour"
    );
    let last = rows.last().unwrap();
    assert!(last.top + last.height <= grown.top + grown.height + Pixels(ROUNDING_ERROR));
    assert!(
        rows.iter()
            .flat_map(|row| &row.words)
            .all(|word| right_of(word) <= box_left + NARROW_BOX_WIDTH)
    );
    let alone = lines_of(ALONE);
    let after = line_starting(&alone, "After");
    let grown_rows: Vec<&Line> = alone
        .iter()
        .filter(|line| line.top > line_starting(&alone, "Grown").top && line.top < after.top)
        .collect();
    assert!(grown_rows.len() > 1);
    for row in &grown_rows {
        assert!(
            row.words
                .iter()
                .all(|word| right_of(word) <= row.words[0].left + NARROW_BLOCK_WIDTH)
        );
    }
    let last_row = grown_rows.last().unwrap();
    assert!(after.top >= last_row.top + last_row.height);
}

#[test]
fn block_picture_with_words_keeps_its_height_below_them() {
    let lines = lines_of(ALONE);
    let words = line_after(&lines, "Block");
    assert_eq!(
        grey_words(std::slice::from_ref(&words)),
        ["The", "lost", "chart"]
    );
    let next = line_starting(&lines, "Grown");
    assert!(next.top >= words.top + BLOCK_HEIGHT);
}

#[test]
fn picture_alone_shows_words_or_rectangle_in_middle_and_empty_one_leaves_one_row() {
    let lines = lines_of(ALONE);
    let column_middle = tall_setup().dimensions.window_width / 2.0;
    let words = line_after(&lines, "Words");
    assert!(words.words.iter().all(|word| word.style.tone == Tone::Grey));
    let words_left = words.words[0].left;
    let words_right = right_of(words.words.last().unwrap());
    assert_near((words_left + words_right) / 2.0, column_middle);
    let rectangle = only_picture(&line_after(&lines, "Marked")).clone();
    assert_rectangle(&rectangle);
    assert_near(rectangle.left + rectangle.width / 2.0, column_middle);
    for first_word in ["Closed", "Gap"] {
        let row = line_after(&lines, first_word);
        assert!(
            row.words.is_empty() && row.pictures.is_empty(),
            "{first_word}"
        );
        assert_near(row.height, words.height);
    }
    assert_eq!(line_after(&lines, "Hidden").words[0].text, "After");
}

#[test]
fn picture_whose_file_holds_mistake_further_on_keeps_its_space() {
    let lines = lines_of(HALF_A_FILE);
    let pictures: Vec<&Picture> = lines.iter().flat_map(|line| &line.pictures).collect();
    assert_eq!(pictures.len(), 2);
    for picture in pictures {
        assert!(
            matches!(&picture.drawing, Drawing::File(href) if href.0.ends_with("half-harbour.png"))
        );
        assert_near(picture.width, HALF_HARBOUR_WIDTH);
        assert_near(picture.height, HALF_HARBOUR_HEIGHT);
    }
    assert!(grey_words(&lines).is_empty());
}

#[test]
fn chapter_with_only_frame_or_rectangle_shows_it_and_one_with_only_empty_space_or_row_is_empty() {
    assert_frame(
        only_picture(&lines_of(ONLY_FRAME)[0]),
        GIVEN_WIDTH,
        GIVEN_HEIGHT,
    );
    assert_rectangle(only_picture(&lines_of(ONLY_RECTANGLE)[0]));
    assert!(pages_of(ONLY_EMPTY_SPACE).is_empty());
    assert!(pages_of(ONLY_EMPTY_ROW).is_empty());
}
