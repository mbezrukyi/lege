use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Line, Page, Picture, Word};
use layout::{FixedWidthMeasurer, Measurer, Pixels, TextStyle};

use super::{BookOnOneThread, TEXT_SIZE, setup_with};

const BOOK_WITH_INLINE_PICTURES: &str = "inline-pictures";
const SIGN: &str = "sign.png";
const BEACON: &str = "beacon.png";
const HARBOUR_BOARD: &str = "harbour-board.png";
const LIGHTHOUSE_TRUST: &str = "lighthouse-trust.png";
const COAST: &str = "coast.png";
const COAST_OWN_WIDTH: f32 = 1600.0;
const COAST_OWN_HEIGHT: f32 = 90.0;
const SIGN_WIDTH: Pixels = Pixels(9.0);
const SIGN_HEIGHT: Pixels = Pixels(12.0);
const BEACON_HEIGHT: Pixels = Pixels(40.0);
const LOGO_HEIGHT: Pixels = Pixels(60.0);
const ROUNDING_ERROR: Pixels = Pixels(0.001);

fn pages() -> Arc<[Page]> {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_INLINE_PICTURES);
    book.laid_out_book.pages_of(ChapterIndex(0)).unwrap()
}

fn pictures_named<'a>(pages: &'a [Page], name: &str) -> Vec<(&'a Page, &'a Picture)> {
    pages
        .iter()
        .flat_map(|page| page.pictures.iter().map(move |picture| (page, picture)))
        .filter(|(_, picture)| picture.href.0.ends_with(name))
        .collect()
}

fn line_holding<'a>(page: &'a Page, picture: &Picture) -> &'a Line {
    page.lines
        .iter()
        .find(|line| {
            line.top <= picture.top && picture.top + picture.height <= line.top + line.height
        })
        .unwrap()
}

fn baseline_of(line: &Line) -> Pixels {
    let metrics = FixedWidthMeasurer.font_metrics(TextStyle::reading(TEXT_SIZE));
    line.text_top + (line.text_height - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent
}

fn word_ending_at(line: &Line, right: Pixels) -> Option<&Word> {
    line.words
        .iter()
        .find(|word| word.left + word.width == right)
}

fn word_starting_at(line: &Line, left: Pixels) -> Option<&Word> {
    line.words.iter().find(|word| word.left == left)
}

fn right_of(picture: &Picture) -> Pixels {
    picture.left + picture.width
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR.0,
        "{one:?} is not {other:?}"
    );
}

#[test]
fn sign_in_sentence_stands_in_its_line_at_own_size_with_bottom_on_baseline() {
    let pages = pages();
    let (page, sign) = pictures_named(&pages, SIGN)[0];
    assert_eq!((sign.width, sign.height), (SIGN_WIDTH, SIGN_HEIGHT));
    let line = line_holding(page, sign);
    assert_near(sign.top + sign.height, baseline_of(line));
    let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    let word_before = line
        .words
        .iter()
        .rfind(|word| word.left + word.width < sign.left)
        .unwrap();
    let word_after = line
        .words
        .iter()
        .find(|word| word.left > right_of(sign))
        .unwrap();
    assert_eq!(
        (word_before.text.as_str(), word_after.text.as_str()),
        ("sign", "between")
    );
    assert!(words.contains(&"keeper"), "{words:?}");
}

#[test]
fn letters_of_formula_touch_signs_between_them() {
    let pages = pages();
    let signs = pictures_named(&pages, SIGN);
    let touching: Vec<(String, String)> = signs[1..4]
        .iter()
        .map(|(page, sign)| {
            let line = line_holding(page, sign);
            let text_of =
                |word: Option<&Word>| word.map_or(String::new(), |word| word.text.clone());
            (
                text_of(word_ending_at(line, sign.left)),
                text_of(word_starting_at(line, right_of(sign))),
            )
        })
        .collect();
    assert_eq!(
        touching,
        [
            ("a".to_string(), "b".to_string()),
            ("((a".to_string(), "b)".to_string()),
            ("b)".to_string(), "c)".to_string()),
        ]
    );
}

#[test]
fn comma_after_sign_touches_it_with_no_space() {
    let pages = pages();
    let (page, sign) = pictures_named(&pages, SIGN)[4];
    let line = line_holding(page, sign);
    let comma = word_starting_at(line, right_of(sign)).unwrap();
    assert_eq!(comma.text, ",");
}

#[test]
fn sign_taller_than_its_line_makes_it_taller_by_what_sticks_out_and_lines_below_lower() {
    let pages = pages();
    let (page, beacon) = pictures_named(&pages, BEACON)[0];
    assert_eq!(beacon.height, BEACON_HEIGHT);
    let line = line_holding(page, beacon);
    let row_height = TEXT_SIZE * setup_with(TEXT_SIZE).dimensions.line_spacing;
    let sticking_out = beacon.height - (baseline_of(line) - line.text_top);
    assert_near(line.height, row_height + sticking_out);
    assert_eq!(beacon.top, line.top);
    assert_near(beacon.top + beacon.height, baseline_of(line));
    let line_index = page
        .lines
        .iter()
        .position(|other| std::ptr::eq(other, line))
        .unwrap();
    let line_below = &page.lines[line_index + 1];
    assert_eq!(line_below.top, line.top + line.height);
    assert_eq!(line_below.height, row_height);
}

#[test]
fn every_page_starts_at_its_usual_height_and_no_line_ends_below_it() {
    let pages = pages();
    assert!(pages.len() > 2);
    let dimensions = setup_with(TEXT_SIZE).dimensions;
    let row_height = TEXT_SIZE * dimensions.line_spacing;
    let margin = row_height * dimensions.vertical_margin;
    let first_tops: Vec<Pixels> = pages.iter().map(|page| page.lines[0].top).collect();
    assert!(
        first_tops.iter().all(|top| *top == first_tops[0]),
        "{first_tops:?}"
    );
    for line in pages.iter().flat_map(|page| &page.lines) {
        assert!(line.top + line.height <= dimensions.window_height - margin);
    }
}

#[test]
fn pictures_side_by_side_with_no_words_share_their_line() {
    let pages = pages();
    let (page, harbour_board) = pictures_named(&pages, HARBOUR_BOARD)[0];
    let (_, lighthouse_trust) = pictures_named(&pages, LIGHTHOUSE_TRUST)[0];
    assert_eq!(harbour_board.top, lighthouse_trust.top);
    assert_eq!(harbour_board.height, LOGO_HEIGHT);
    assert!(right_of(harbour_board) < lighthouse_trust.left);
    let line = line_holding(page, harbour_board);
    assert!(line.words.is_empty());
    assert_near(harbour_board.top + harbour_board.height, baseline_of(line));
}

#[test]
fn picture_wider_than_column_shrinks_to_it_and_keeps_its_shape() {
    let pages = pages();
    let (page, coast) = pictures_named(&pages, COAST)[0];
    let line = line_holding(page, coast);
    let column_width = page
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .map(|word| word.left + word.width)
        .fold(Pixels::ZERO, Pixels::max)
        - page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .map(|word| word.left)
            .fold(Pixels(f32::MAX), Pixels::min);
    assert!(coast.width <= column_width + Pixels(1.0));
    assert!(coast.width < Pixels(COAST_OWN_WIDTH));
    assert_eq!(
        coast.height,
        coast.width * (COAST_OWN_HEIGHT / COAST_OWN_WIDTH)
    );
    assert!(line.words.is_empty());
}

#[test]
fn pages_show_signs_in_their_lines() {
    let pages = pages();
    let mut drawn = String::new();
    for (index, page) in pages.iter().enumerate() {
        drawn.push_str(&format!("page {index}\n"));
        for line in &page.lines {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            drawn.push_str(&format!(
                "  top {:>6.1} height {:>5.1}  {}\n",
                line.top.0,
                line.height.0,
                words.join(" ")
            ));
        }
        for picture in &page.pictures {
            drawn.push_str(&format!(
                "  top {:>6.1} from {:>6.1} to {:>6.1}  picture {:.1} high, {}\n",
                picture.top.0,
                picture.left.0,
                right_of(picture).0,
                picture.height.0,
                picture.href.0.rsplit('/').next().unwrap_or_default()
            ));
        }
    }
    insta::assert_snapshot!(drawn);
}
