use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Column, Line, Page, rows_on_page, window_column};
use layout::{FixedWidthMeasurer, Pixels, Typeface};

use super::{BookOnOneThread, TEXT_SIZE, setup_with};

const BOOK_WITH_BLOCK_STYLES: &str = "block-styles";
const HTML_AND_BODY: ChapterIndex = ChapterIndex(0);
const SPACE: ChapterIndex = ChapterIndex(1);
const COLLAPSING_MARGINS: ChapterIndex = ChapterIndex(2);
const TEXT_INDENT: ChapterIndex = ChapterIndex(3);
const SIZES: ChapterIndex = ChapterIndex(4);
const ALIGNMENT: ChapterIndex = ChapterIndex(5);
const TITLES: ChapterIndex = ChapterIndex(6);
const HORIZONTAL_RULE: ChapterIndex = ChapterIndex(7);
const PRE: ChapterIndex = ChapterIndex(8);
const BLANK_LINES: ChapterIndex = ChapterIndex(9);
const PAGE_BREAK: ChapterIndex = ChapterIndex(10);
const PICTURES: ChapterIndex = ChapterIndex(11);
const ROUNDING_ERROR: Pixels = Pixels(0.01);
const PARAGRAPH_MARGIN: Pixels = TEXT_SIZE;
const BLOCK_QUOTE_MARGIN: Pixels = Pixels(40.0);
const TITLE_SIZES: [f32; 6] = [2.0, 1.5, 1.17, 1.0, 0.83, 0.67];
const TITLE_MARGINS: [f32; 6] = [0.67, 0.83, 1.0, 1.33, 1.67, 2.33];
const HORIZONTAL_RULE_MARGIN: f32 = 0.5;
const HORIZONTAL_RULE_BORDER: Pixels = Pixels(1.0);

fn pages_of(chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_BLOCK_STYLES);
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn column() -> Column {
    let setup = setup_with(TEXT_SIZE);
    window_column(
        setup.dimensions.window_width,
        TEXT_SIZE,
        setup.column_width,
        &FixedWidthMeasurer,
    )
}

fn column_left() -> Pixels {
    (setup_with(TEXT_SIZE).dimensions.window_width - column().width) / 2.0
}

fn column_right() -> Pixels {
    column_left() + column().width
}

fn line_height() -> Pixels {
    TEXT_SIZE * setup_with(TEXT_SIZE).dimensions.line_spacing
}

fn first_row_top() -> Pixels {
    let dimensions = setup_with(TEXT_SIZE).dimensions;
    let rows = rows_on_page(TEXT_SIZE, &dimensions);
    (dimensions.window_height - line_height() * rows as f32) / 2.0
}

fn line_starting<'a>(pages: &'a [Page], first_word: &str) -> &'a Line {
    pages
        .iter()
        .flat_map(|page| &page.lines)
        .find(|line| {
            line.words
                .first()
                .is_some_and(|word| word.text.trim() == first_word)
        })
        .unwrap_or_else(|| panic!("no line starts with {first_word}"))
}

fn left_of(line: &Line) -> Pixels {
    line.words[0].left
}

fn right_of(line: &Line) -> Pixels {
    let last = line.words.last().unwrap();
    last.left + last.width
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR.0,
        "{one:?} is not {other:?}"
    );
}

#[test]
fn margins_and_padding_of_html_and_body_do_not_count_but_their_indent_does() {
    let pages = pages_of(HTML_AND_BODY);
    let line = &pages[0].lines[0];
    assert_near(line.top, first_row_top() + PARAGRAPH_MARGIN);
    assert_near(left_of(line), column_left() + Pixels(36.0));
}

#[test]
fn margins_and_padding_come_from_stylesheet_and_from_html_default_style() {
    let pages = pages_of(SPACE);
    let boxed = line_starting(&pages, "Boxed");
    assert_near(boxed.top, first_row_top() + Pixels(9.0));
    assert_near(left_of(boxed), column_left() + Pixels(36.0 + 18.0));
    let quoted = line_starting(&pages, "Quoted");
    assert_near(quoted.top, boxed.top + line_height() + PARAGRAPH_MARGIN);
    assert_near(left_of(quoted), column_left() + BLOCK_QUOTE_MARGIN);
    assert!(right_of(quoted) <= column_right() - BLOCK_QUOTE_MARGIN);
}

#[test]
fn margins_side_by_side_become_larger_one() {
    let pages = pages_of(COLLAPSING_MARGINS);
    let one = line_starting(&pages, "One.");
    let two = line_starting(&pages, "Two.");
    let three = line_starting(&pages, "Three.");
    assert_near(one.top, first_row_top() + PARAGRAPH_MARGIN);
    assert_near(two.top, one.top + line_height() + PARAGRAPH_MARGIN);
    assert_near(three.top, two.top + line_height() + Pixels(36.0));
}

#[test]
fn text_indent_moves_first_line_and_negative_one_hangs() {
    let pages = pages_of(TEXT_INDENT);
    let lines = &pages[0].lines;
    let indented = [left_of(&lines[0]), left_of(&lines[1])];
    assert_eq!(indented[0], column_left() + TEXT_SIZE * 2.0);
    assert_eq!(indented[1], column_left());
    let hanging = line_starting(&pages, "Hanging");
    let hanging_index = lines
        .iter()
        .position(|line| std::ptr::eq(line, hanging))
        .unwrap();
    assert_eq!(left_of(hanging), column_left() + TEXT_SIZE);
    assert_eq!(
        left_of(&lines[hanging_index + 1]),
        column_left() + TEXT_SIZE * 2.0
    );
}

#[test]
fn size_and_line_height_come_in_pixels_and_in_em() {
    let pages = pages_of(SIZES);
    let small = line_starting(&pages, "Small");
    assert_eq!(small.words[0].style.size, Pixels(12.0));
    assert_eq!(small.height, Pixels(20.0));
    let large = line_starting(&pages, "Large");
    assert_eq!(large.words[0].style.size, TEXT_SIZE * 1.5);
    assert_near(large.height, TEXT_SIZE * 1.5 * 2.0);
    assert_near(large.top, small.top + small.height + TEXT_SIZE * 1.5);
}

#[test]
fn each_text_align_value_places_its_line() {
    let pages = pages_of(ALIGNMENT);
    let middle_of = |line: &Line| (left_of(line) + right_of(line)) / 2.0;
    assert_eq!(left_of(line_starting(&pages, "Start")), column_left());
    assert_near(right_of(line_starting(&pages, "End")), column_right());
    assert_eq!(left_of(line_starting(&pages, "Left")), column_left());
    assert_near(right_of(line_starting(&pages, "Right")), column_right());
    assert_near(
        middle_of(line_starting(&pages, "Centre")),
        (column_left() + column_right()) / 2.0,
    );
    assert_eq!(left_of(line_starting(&pages, "Nothing")), column_left());
    let justified: Vec<&Line> = pages
        .iter()
        .flat_map(|page| &page.lines)
        .skip_while(|line| line.words[0].text != "Justified")
        .take_while(|line| line.words[0].text != "Nothing")
        .collect();
    assert!(justified.len() > 1);
    assert_near(right_of(justified[0]), column_right());
    let last = justified.last().unwrap();
    assert_eq!(left_of(last), column_left());
    assert!(right_of(last) < column_right() - TEXT_SIZE);
}

#[test]
fn titles_with_no_style_take_html_sizes_and_margins() {
    let pages = pages_of(TITLES);
    let titles = ["One", "Two", "Three", "Four", "Five", "Six"];
    for (title, share) in titles.iter().zip(TITLE_SIZES) {
        let line = line_starting(&pages, title);
        assert_near(line.words[0].style.size, TEXT_SIZE * share);
        assert_near(line.height, TEXT_SIZE * share * 1.5);
        assert!(line.words[0].style.is_bold);
    }
    let one = line_starting(&pages, "One");
    let two = line_starting(&pages, "Two");
    let margin_of = |level: usize| TEXT_SIZE * TITLE_SIZES[level] * TITLE_MARGINS[level];
    assert_near(one.top, first_row_top() + margin_of(0));
    assert_near(
        two.top,
        one.top + one.height + margin_of(0).max(margin_of(1)),
    );
}

#[test]
fn horizontal_rule_is_one_pixel_line_across_column() {
    let pages = pages_of(HORIZONTAL_RULE);
    let [horizontal_rule] = pages[0].horizontal_rules.as_slice() else {
        panic!("the page holds no one horizontal rule");
    };
    assert_eq!(horizontal_rule.left, column_left());
    assert_eq!(horizontal_rule.width, column().width);
    let before = line_starting(&pages, "Before");
    let after = line_starting(&pages, "After");
    let rule_margin = PARAGRAPH_MARGIN.max(TEXT_SIZE * HORIZONTAL_RULE_MARGIN);
    assert_near(
        horizontal_rule.vertical_centre,
        before.top + before.height + rule_margin + HORIZONTAL_RULE_BORDER,
    );
    assert_near(
        after.top,
        horizontal_rule.vertical_centre + HORIZONTAL_RULE_BORDER + rule_margin,
    );
}

#[test]
fn pre_keeps_its_spaces_and_line_breaks_in_code_font() {
    let pages = pages_of(PRE);
    let lines: Vec<String> = pages[0]
        .lines
        .iter()
        .map(|line| line.words.iter().map(|word| word.text.as_str()).collect())
        .collect();
    assert_eq!(lines, ["  let tide = high;", "  let boats = 3;"]);
    let word = &pages[0].lines[0].words[0];
    assert_eq!(word.style.typeface, Typeface::Code);
    assert_eq!(word.style.size, TEXT_SIZE);
    assert_eq!(word.left, column_left());
}

#[test]
fn line_of_spaces_and_lone_line_break_are_blank_lines() {
    let pages = pages_of(BLANK_LINES);
    let lines = &pages[0].lines;
    let tops: Vec<Pixels> = lines
        .iter()
        .map(|line| line.top - first_row_top())
        .collect();
    let rows: Vec<Pixels> = (0..5).map(|row| line_height() * row as f32).collect();
    assert_eq!(tops, rows);
    assert!(
        lines[1]
            .words
            .iter()
            .all(|word| word.text.chars().all(char::is_whitespace))
    );
    assert!(lines[3].words.is_empty());
}

#[test]
fn page_break_starts_next_page_with_margin_of_title_after_it() {
    let pages = pages_of(PAGE_BREAK);
    assert_eq!(pages.len(), 2);
    let second_title_margin = TEXT_SIZE * TITLE_SIZES[1] * TITLE_MARGINS[1];
    assert_near(pages[1].lines[0].top, first_row_top() + second_title_margin);
}

#[test]
fn picture_alone_in_paragraph_stands_in_its_line_and_one_with_display_block_is_block() {
    let pages = pages_of(PICTURES);
    let page = &pages[0];
    let [line, block_line] = page.lines.as_slice() else {
        panic!("the page holds no two lines");
    };
    let ([in_line], [block]) = (line.pictures.as_slice(), block_line.pictures.as_slice()) else {
        panic!("each line holds no one picture");
    };
    assert!(block_line.words.is_empty());
    assert_eq!(block_line.height, block.height);
    assert_eq!(in_line.top, line.top);
    assert_eq!(in_line.top + in_line.height, line.baseline);
    assert_eq!(in_line.left, column_left());
    assert!(block.top >= line.top + line.height);
    assert_near(block.top, line.top + line.height + PARAGRAPH_MARGIN);
    assert_eq!(block.left, column_left());
}
