use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Column, Line, Page, Picture, rows_on_page, window_column};
use layout::{FixedWidthMeasurer, Pixels};

use super::{BookOnOneThread, LARGER_TEXT_SIZE, TEXT_SIZE, setup_with};

const BOOK_WITH_PICTURE_SIZES: &str = "picture-sizes";
const SIZES: ChapterIndex = ChapterIndex(0);
const VERTICAL_ALIGN: ChapterIndex = ChapterIndex(1);
const HARBOUR_BOARD: &str = "harbour-board.png";
const SIGN_OWN_WIDTH: f32 = 9.0;
const SIGN_OWN_HEIGHT: f32 = 12.0;
const COAST_SHAPE: f32 = 90.0 / 1600.0;
const BEACON_SHAPE: f32 = 40.0 / 14.0;
const FIGURE_MARGIN: Pixels = Pixels(40.0);
const NARROW_BLOCK_WIDTH: Pixels = Pixels(200.0);
const ASCENT: f32 = 0.8;
const DESCENT: f32 = 0.2;
const X_HEIGHT: f32 = 0.5;
const SUBSCRIPT_DROP: f32 = 1.0 / 5.0;
const SUPERSCRIPT_RISE: f32 = 1.0 / 3.0;
const ROUNDING_ERROR: Pixels = Pixels(0.01);

fn pages_at(text_size: Pixels, chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::open(BOOK_WITH_PICTURE_SIZES);
    book.lay_out_whole_for(setup_with(text_size));
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn column_at(text_size: Pixels) -> Column {
    let setup = setup_with(text_size);
    window_column(
        setup.dimensions.window_width,
        text_size,
        setup.column_width,
        &FixedWidthMeasurer,
    )
}

fn page_height_at(text_size: Pixels) -> Pixels {
    let dimensions = setup_with(text_size).dimensions;
    text_size * dimensions.line_spacing * rows_on_page(text_size, &dimensions) as f32
}

fn line_and_picture<'a>(pages: &'a [Page], first_word: &str) -> (&'a Line, &'a Picture) {
    pages
        .iter()
        .find_map(|page| {
            let line = page.lines.iter().find(|line| {
                line.words
                    .first()
                    .is_some_and(|word| word.text.trim() == first_word)
            })?;
            let picture = page
                .pictures
                .iter()
                .filter(|picture| {
                    picture.top >= line.top - ROUNDING_ERROR
                        && picture.top + picture.height <= line.top + line.height + ROUNDING_ERROR
                })
                .min_by(|one, other| one.left.0.total_cmp(&other.left.0))?;
            Some((line, picture))
        })
        .unwrap_or_else(|| panic!("no line that starts with {first_word} holds a picture"))
}

fn picture_after<'a>(pages: &'a [Page], first_word: &str) -> &'a Picture {
    line_and_picture(pages, first_word).1
}

fn picture_named<'a>(pages: &'a [Page], name: &str) -> &'a Picture {
    pages
        .iter()
        .flat_map(|page| &page.pictures)
        .find(|picture| picture.href.0.ends_with(name))
        .unwrap_or_else(|| panic!("no picture is named {name}"))
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR.0,
        "{one:?} is not {other:?}"
    );
}

fn assert_extent(picture: &Picture, width: Pixels, height: Pixels) {
    assert_near(picture.width, width);
    assert_near(picture.height, height);
}

#[test]
fn picture_with_no_size_shows_at_its_own_size() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    assert_extent(
        picture_after(&pages, "Own"),
        Pixels(SIGN_OWN_WIDTH),
        Pixels(SIGN_OWN_HEIGHT),
    );
}

#[test]
fn size_in_pixels_holds_also_when_larger_than_its_file() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    assert_extent(picture_after(&pages, "Pixels"), Pixels(27.0), Pixels(36.0));
}

#[test]
fn em_counts_from_letters_around_in_paragraph_and_in_title() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    let in_paragraph = TEXT_SIZE * 2.0;
    assert_extent(
        picture_after(&pages, "Ems"),
        in_paragraph * (SIGN_OWN_WIDTH / SIGN_OWN_HEIGHT),
        in_paragraph,
    );
    let in_title = TEXT_SIZE * 1.5 * 2.0;
    assert_extent(
        picture_after(&pages, "Title"),
        in_title * (SIGN_OWN_WIDTH / SIGN_OWN_HEIGHT),
        in_title,
    );
}

#[test]
fn rem_counts_from_text_size_whatever_letters_around() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    assert_extent(
        picture_after(&pages, "Rems"),
        TEXT_SIZE * (SIGN_OWN_WIDTH / SIGN_OWN_HEIGHT),
        TEXT_SIZE,
    );
}

#[test]
fn percent_counts_from_block_around_and_from_width_that_book_gives_it() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    let column_width = column_at(TEXT_SIZE).width;
    let in_column = column_width / 2.0;
    assert_extent(
        picture_after(&pages, "Percent"),
        in_column,
        in_column * COAST_SHAPE,
    );
    let in_figure = (column_width - FIGURE_MARGIN * 2.0) / 2.0;
    assert_extent(
        picture_after(&pages, "Figure"),
        in_figure,
        in_figure * COAST_SHAPE,
    );
    assert_extent(
        picture_after(&pages, "Narrow"),
        NARROW_BLOCK_WIDTH,
        NARROW_BLOCK_WIDTH * COAST_SHAPE,
    );
    let block_picture = picture_named(&pages, HARBOUR_BOARD);
    assert_extent(block_picture, in_column, in_column / 2.0);
}

#[test]
fn max_width_shrinks_picture_and_keeps_its_shape() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    let width = column_at(TEXT_SIZE).width / 4.0;
    assert_extent(picture_after(&pages, "Limited"), width, width * COAST_SHAPE);
}

#[test]
fn both_sides_that_book_gives_change_shape_of_picture() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    assert_extent(
        picture_after(&pages, "Stretched"),
        Pixels(40.0),
        Pixels(20.0),
    );
}

#[test]
fn width_in_html_holds_until_stylesheet_gives_another() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    assert_extent(
        picture_after(&pages, "Attribute"),
        Pixels(18.0),
        Pixels(24.0),
    );
    assert_extent(
        picture_after(&pages, "Overridden"),
        Pixels(27.0),
        Pixels(36.0),
    );
}

#[test]
fn picture_taller_than_page_shrinks_until_its_whole_line_fits_and_keeps_its_shape() {
    let pages = pages_at(TEXT_SIZE, SIZES);
    let (line, tall) = line_and_picture(&pages, "Tall");
    assert_near(line.height, page_height_at(TEXT_SIZE));
    assert!(tall.height < Pixels(400.0));
    assert_near(tall.height, tall.width * BEACON_SHAPE);
    assert!(line.baseline > tall.top + tall.height - ROUNDING_ERROR);
}

#[test]
fn only_size_in_em_or_rem_follows_text_size() {
    let pages = pages_at(LARGER_TEXT_SIZE, SIZES);
    assert_extent(
        picture_after(&pages, "Own"),
        Pixels(SIGN_OWN_WIDTH),
        Pixels(SIGN_OWN_HEIGHT),
    );
    assert_extent(picture_after(&pages, "Pixels"), Pixels(27.0), Pixels(36.0));
    let in_ems = LARGER_TEXT_SIZE * 2.0;
    assert_extent(
        picture_after(&pages, "Ems"),
        in_ems * (SIGN_OWN_WIDTH / SIGN_OWN_HEIGHT),
        in_ems,
    );
    assert_extent(
        picture_after(&pages, "Rems"),
        LARGER_TEXT_SIZE * (SIGN_OWN_WIDTH / SIGN_OWN_HEIGHT),
        LARGER_TEXT_SIZE,
    );
}

#[test]
fn each_vertical_align_value_stands_picture_where_it_asks() {
    let pages = pages_at(TEXT_SIZE, VERTICAL_ALIGN);
    let line_height = TEXT_SIZE * setup_with(TEXT_SIZE).dimensions.line_spacing;
    let bottoms_below_baseline = [
        ("Nothing", Pixels::ZERO),
        ("Baseline", Pixels::ZERO),
        ("Sub", TEXT_SIZE * SUBSCRIPT_DROP),
        ("Super", -(TEXT_SIZE * SUPERSCRIPT_RISE)),
        ("Text-top", Pixels(SIGN_OWN_HEIGHT) - TEXT_SIZE * ASCENT),
        ("Text-bottom", TEXT_SIZE * DESCENT),
        (
            "Middle",
            (Pixels(SIGN_OWN_HEIGHT) - TEXT_SIZE * X_HEIGHT) / 2.0,
        ),
        ("Raised", Pixels(-5.0)),
        ("Lowered", TEXT_SIZE * 0.5),
        ("Half-line", -(line_height * 0.5)),
    ];
    for (first_word, below_baseline) in bottoms_below_baseline {
        let (line, sign) = line_and_picture(&pages, first_word);
        assert_eq!(
            (sign.width, sign.height),
            (Pixels(SIGN_OWN_WIDTH), Pixels(SIGN_OWN_HEIGHT))
        );
        assert!(
            ((sign.top + sign.height - line.baseline) - below_baseline)
                .0
                .abs()
                <= ROUNDING_ERROR.0,
            "{first_word}: the bottom stands {:?} below the baseline, not {below_baseline:?}",
            sign.top + sign.height - line.baseline
        );
        assert!(line.top <= sign.top && sign.top + sign.height <= line.top + line.height);
    }
    let (top_line, at_top) = line_and_picture(&pages, "Top");
    assert_eq!(at_top.top, top_line.top);
    let (bottom_line, at_bottom) = line_and_picture(&pages, "Bottom");
    assert_near(
        at_bottom.top + at_bottom.height,
        bottom_line.top + bottom_line.height,
    );
}
