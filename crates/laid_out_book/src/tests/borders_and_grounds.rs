use std::sync::Arc;

use content::{BorderStyle, ChapterIndex};
use layout::Pixels;
use layout::pages::{Border, Line, Page, Side};

use super::{BookOnOneThread, TEXT_SIZE, column, column_left};

const BOOK: &str = "borders-and-grounds";
const BLOCKS: ChapterIndex = ChapterIndex(0);
const LINES: ChapterIndex = ChapterIndex(1);
const PAGE_END: ChapterIndex = ChapterIndex(2);
const ROUNDING_ERROR: Pixels = Pixels(0.01);

fn pages_of(chapter: ChapterIndex) -> Arc<[Page]> {
    BookOnOneThread::laid_out_whole(BOOK)
        .laid_out_book
        .pages_of(chapter)
        .unwrap()
}

fn page_with<'a>(pages: &'a [Page], word: &str) -> &'a Page {
    pages
        .iter()
        .find(|page| page.lines.iter().any(|line| line.words[0].text == word))
        .unwrap()
}

fn line_starting<'a>(page: &'a Page, word: &str) -> &'a Line {
    page.lines
        .iter()
        .find(|line| line.words[0].text == word)
        .unwrap()
}

fn borders_around<'a>(page: &'a Page, line: &Line) -> Vec<&'a Border> {
    let gap = TEXT_SIZE;
    page.borders
        .iter()
        .filter(|border| {
            border.top + border.height + gap > line.top && border.top < line.top + line.height + gap
        })
        .collect()
}

fn assert_near(actual: Pixels, expected: Pixels) {
    assert!(
        (actual - expected).0.abs() < ROUNDING_ERROR.0,
        "{actual:?} is not {expected:?}"
    );
}

fn border_at(page: &Page, style: BorderStyle, side: Side) -> &Border {
    page.borders
        .iter()
        .find(|border| border.style == style && border.side == side)
        .unwrap()
}

#[test]
fn frame_stands_around_block_at_width_and_style_book_gives() {
    let pages = pages_of(BLOCKS);
    let line = line_starting(&pages[0], "Notice");
    let top = border_at(&pages[0], BorderStyle::Solid, Side::Top);
    assert_eq!((top.left, top.width), (column_left(), column().width));
    assert_eq!(top.height, Pixels(1.0));
    assert_near(line.top, top.top + top.height + TEXT_SIZE * 0.4);
    assert_near(line.words[0].left, top.left + Pixels(1.0) + TEXT_SIZE * 0.8);
    let bottom = border_at(&pages[0], BorderStyle::Solid, Side::Bottom);
    assert_near(bottom.top, line.top + line.height + TEXT_SIZE * 0.4);
}

#[test]
fn block_shows_only_borders_book_gives_it() {
    let pages = pages_of(BLOCKS);
    let dashed: Vec<&Border> = pages[0]
        .borders
        .iter()
        .filter(|border| border.style == BorderStyle::Dashed)
        .collect();
    let [dashed] = dashed.as_slice() else {
        panic!("the page has {} dashed borders", dashed.len());
    };
    let line = line_starting(&pages[0], "Letters");
    assert_eq!((dashed.side, dashed.height), (Side::Bottom, Pixels(2.0)));
    assert_near(dashed.top, line.top + line.height + TEXT_SIZE * 0.3);
    let watch = line_starting(&pages[0], "The");
    let thick: Vec<Side> = borders_around(&pages[0], watch)
        .iter()
        .filter(|border| border.height == Pixels(3.0))
        .map(|border| border.side)
        .collect();
    assert_eq!(thick, [Side::Top]);
}

#[test]
fn groove_frame_takes_its_width_in_middle() {
    let pages = pages_of(BLOCKS);
    let page = page_with(&pages, "Harbour");
    let top = border_at(page, BorderStyle::Groove, Side::Top);
    let space_inside = Pixels(6.0) + TEXT_SIZE * 0.4;
    assert_near(top.width, column().width * 0.6 + space_inside * 2.0);
    assert_near(top.left - column_left(), (column().width - top.width) / 2.0);
}

#[test]
fn ground_stands_behind_words_and_only_there() {
    let pages = pages_of(BLOCKS);
    let page = page_with(&pages, "High");
    let [ground] = page.grounds.as_slice() else {
        panic!("the page has {} grounds", page.grounds.len());
    };
    let line = line_starting(page, "High");
    assert_eq!((ground.left, ground.width), (column_left(), column().width));
    assert_near(line.top, ground.top + TEXT_SIZE * 0.4);
    assert!(page.has_ground_at(line.words[0].left, line.baseline));
    assert!(!page.has_ground_at(line.words[0].left, ground.top - Pixels(1.0)));
}

#[test]
fn link_shows_dashed_border_under_each_line_it_takes() {
    let pages = pages_of(LINES);
    let lines_with_dashes: Vec<&Line> = pages[0]
        .lines
        .iter()
        .filter(|line| {
            line.borders
                .iter()
                .any(|border| border.style == BorderStyle::Dashed)
        })
        .collect();
    assert!(lines_with_dashes.len() > 1);
    for line in lines_with_dashes {
        assert_eq!(line.borders.len(), 1);
        assert_eq!(line.borders[0].side, Side::Bottom);
        assert!(line.borders[0].top > line.baseline);
    }
}

#[test]
fn frame_goes_on_over_page_end_with_no_border_there() {
    let pages = pages_of(PAGE_END);
    let sides: Vec<Vec<Side>> = pages
        .iter()
        .filter(|page| !page.grounds.is_empty())
        .map(|page| page.borders.iter().map(|border| border.side).collect())
        .collect();
    let (first, last) = (&sides[0], &sides[sides.len() - 1]);
    assert!(sides.len() > 1);
    assert_eq!(*first, [Side::Top, Side::Left, Side::Right]);
    assert_eq!(*last, [Side::Bottom, Side::Left, Side::Right]);
}
