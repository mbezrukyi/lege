use std::sync::Arc;

use content::ChapterIndex;
use layout::Pixels;
use layout::pages::{Line, Page};

use super::{
    BookOnOneThread, LARGER_TEXT_SIZE, TEXT_SIZE, assert_near, column, column_left, column_right,
    line_with, lines_beside, setup_with, text_in, text_left, text_right,
};

const BOOK: &str = "floated-text";
const FIRST_LETTER: ChapterIndex = ChapterIndex(0);
const NOTES: ChapterIndex = ChapterIndex(1);
const SIDE_NOTE: ChapterIndex = ChapterIndex(2);
const NO_WIDTH: ChapterIndex = ChapterIndex(3);
const EMPTY_BOX: ChapterIndex = ChapterIndex(4);
const FIRST_LETTER_AT_PAGE_END: ChapterIndex = ChapterIndex(5);
const SIDE_NOTE_AT_PAGE_END: ChapterIndex = ChapterIndex(6);
const LETTER_SIZE: f32 = 3.0;
const LETTER_LINE_HEIGHT: f32 = 0.8;
const LETTER_MARGIN: f32 = 0.1;
const NOTE_INSET: f32 = 2.0;
const SIDE_NOTE_WIDTH: f32 = 0.25;
const SIDE_NOTE_MARGIN_LEFT: Pixels = Pixels(18.0);
const SIDE_NOTE_MARGIN_BELOW: Pixels = Pixels(9.0);
const TERM_MARGIN: Pixels = Pixels(9.0);
const ICON_WIDTH: f32 = 3.0;
const ICON_MARGIN: f32 = 1.0;

fn only_page(chapter: ChapterIndex) -> Page {
    BookOnOneThread::open(BOOK).only_page_in_tall_window(TEXT_SIZE, chapter)
}

fn pages_of(chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::laid_out_whole(BOOK);
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn line_that_is<'a>(page: &'a Page, text: &str) -> &'a Line {
    page.lines
        .iter()
        .find(|line| text_in(line) == text)
        .unwrap_or_else(|| panic!("no line is {text}"))
}

fn bottom_of(line: &Line) -> Pixels {
    line.top + line.height
}

fn texts_in<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<String> {
    lines.into_iter().map(text_in).collect()
}

#[test]
fn large_first_letter_has_size_line_height_and_margin_that_grow_with_text() {
    for text_size in [TEXT_SIZE, LARGER_TEXT_SIZE] {
        let page = BookOnOneThread::open(BOOK).only_page_in_tall_window(text_size, FIRST_LETTER);
        let letter = line_that_is(&page, "C");
        let letter_size = text_size * LETTER_SIZE;
        assert_eq!(letter.words[0].style.size, letter_size);
        assert_near(letter.height, letter_size * LETTER_LINE_HEIGHT);
        let first = line_with(&page, "all me Ishmael.");
        assert_eq!(
            (letter.top, text_left(letter)),
            (first.top, text_left(&page.lines[0]))
        );
        let text_edge = text_right(letter) + letter_size * LETTER_MARGIN;
        let beside = lines_beside(&page, &(letter.top..bottom_of(letter)));
        assert_eq!(beside.len(), 3);
        for line in &beside[1..] {
            assert_near(text_left(line), text_edge);
        }
        assert!(bottom_of(letter) < bottom_of(beside[2]));
        let below = page
            .lines
            .iter()
            .find(|line| line.top >= bottom_of(letter))
            .unwrap();
        assert_eq!(
            (below.top, text_left(below)),
            (bottom_of(beside[2]), text_left(letter))
        );
    }
}

#[test]
fn quotation_mark_before_first_letter_is_as_large_as_letter() {
    let page = only_page(FIRST_LETTER);
    let letter = line_that_is(&page, "\u{201c}I");
    assert_eq!(letter.words[0].style.size, TEXT_SIZE * LETTER_SIZE);
    assert_eq!(line_with(&page, "t is a way I have").top, letter.top);
}

#[test]
fn note_number_stands_at_column_edge_with_its_note_set_in() {
    let page = only_page(NOTES);
    let text_edge = column_left() + TEXT_SIZE * NOTE_INSET;
    for (number, first_words) in [
        ("1.", "The harbour was built"),
        ("2.", "The lamps came later."),
    ] {
        let number = line_that_is(&page, number);
        let first = line_with(&page, first_words);
        assert_eq!((number.top, number.baseline), (first.top, first.baseline));
        assert_eq!(text_left(number), column_left());
        assert_eq!(text_left(first), text_edge);
    }
    assert_eq!(text_left(line_with(&page, "many stones.")), text_edge);
}

#[test]
fn side_note_has_width_that_book_gives_and_text_runs_down_beside_it() {
    let page = only_page(SIDE_NOTE);
    let note_left = column_right() - column().width * SIDE_NOTE_WIDTH;
    let (note, text): (Vec<&Line>, Vec<&Line>) = page
        .lines
        .iter()
        .partition(|line| line.words[0].style.size < TEXT_SIZE);
    assert_eq!(
        texts_in(note.iter().copied()),
        [
            "The keeper lights the",
            "lamps at dusk and puts",
            "them out at dawn."
        ]
    );
    assert_eq!(note[0].top, text[0].top);
    for line in &note {
        assert_eq!(text_left(line), note_left);
        assert!(text_right(line) <= column_right());
    }
    let note_end = bottom_of(note[2]) + SIDE_NOTE_MARGIN_BELOW;
    let (beside, below): (Vec<&Line>, Vec<&Line>) =
        text.into_iter().partition(|line| line.top < note_end);
    assert_eq!(beside.len(), 3);
    for line in beside {
        assert_eq!(text_left(line), column_left());
        assert!(text_right(line) <= note_left - SIDE_NOTE_MARGIN_LEFT);
    }
    assert!(below.iter().any(|line| text_right(line) > note_left));
}

#[test]
fn floated_text_with_no_width_is_as_wide_as_its_words() {
    let page = only_page(NO_WIDTH);
    let term = line_that_is(&page, "Fathom");
    let meaning = line_with(&page, "Six feet of water");
    assert_eq!((term.top, text_left(term)), (meaning.top, column_left()));
    assert_eq!(text_left(meaning), text_right(term) + TERM_MARGIN);
    let number = line_that_is(&page, "Seven");
    let name = line_that_is(&page, "The Lamps");
    assert_eq!((number.top, text_left(number)), (name.top, column_left()));
    assert_eq!(text_right(name), column_right());
    assert_eq!(line_with(&page, "Below the title.").top, bottom_of(name));
}

#[test]
fn floated_box_with_no_words_keeps_its_place() {
    let page = only_page(EMPTY_BOX);
    let text_edge = column_left() + TEXT_SIZE * (ICON_WIDTH + ICON_MARGIN);
    let lefts: Vec<Pixels> = page.lines.iter().map(text_left).collect();
    assert_eq!(lefts, [text_edge, text_edge, column_left()]);
}

#[test]
fn large_first_letter_that_does_not_fit_at_page_end_goes_on_with_lines_beside_it() {
    let pages = pages_of(FIRST_LETTER_AT_PAGE_END);
    let last = pages[0].lines.last().unwrap();
    assert_eq!(text_in(last), "The sixth line of the page.");
    let first_top = pages[0].lines[0].top;
    let page_bottom = setup_with(TEXT_SIZE).dimensions.window_height - first_top;
    assert!(bottom_of(last) + last.height <= page_bottom);
    let letter = line_that_is(&pages[1], "Q");
    let first = line_with(&pages[1], "ueequeg was a native");
    assert_eq!((letter.top, first.top), (first_top, first_top));
    assert_eq!(pages[1].start(), letter.start);
}

#[test]
fn side_note_is_cut_between_two_lines_at_page_end() {
    let pages = pages_of(SIDE_NOTE_AT_PAGE_END);
    let note_on = |page: &Page| {
        texts_in(
            page.lines
                .iter()
                .filter(|line| line.words[0].style.size < TEXT_SIZE),
        )
    };
    assert_eq!(
        note_on(&pages[0]),
        [
            "The keeper lights the",
            "lamps at dusk and puts",
            "them out at dawn, and he",
            "writes both hours in his",
        ]
    );
    assert_eq!(
        note_on(&pages[1]),
        ["book, which nobody reads", "but the gulls."]
    );
    let note_left = column_right() - column().width * SIDE_NOTE_WIDTH;
    let rest = line_with(&pages[1], "book, which nobody");
    let text = line_with(&pages[1], "glass, fills the oil");
    assert_eq!(
        (rest.top, text.top),
        (pages[0].lines[0].top, pages[0].lines[0].top)
    );
    assert_eq!(
        (text_left(rest), text_left(text)),
        (note_left, column_left())
    );
    assert!(text_right(text) <= note_left - SIDE_NOTE_MARGIN_LEFT);
    assert_eq!(pages[1].start(), text.start);
}
