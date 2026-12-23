use content::ChapterIndex;
use layout::pages::Page;
use layout::{LongWords, ParagraphAlignment, Pixels};

use super::{
    BookOnOneThread, ROUNDING_ERROR, TALL_WINDOW_HEIGHT, TEXT_SIZE, column, column_left,
    column_right, line_with, setup_with, start_of, text_in, text_right,
};
use crate::PageSetup;

const BOOK: &str = "alignments";
const KINDS: ChapterIndex = ChapterIndex(1);
const WORDS: ChapterIndex = ChapterIndex(2);
const LIST_INSET: Pixels = Pixels(40.0);
const PICKED: [ParagraphAlignment; 2] = [ParagraphAlignment::Justified, ParagraphAlignment::Uneven];
const TEXTS_LEFT_ALONE: [&str; 15] = [
    "Title", "Subtitle", "Inner", "Centred", "Flush", "Ended", "Typed", "Program", "Snippet",
    "Command", "Opposite", "נמל", "Caption", "Cell", "Inside",
];

#[derive(Debug, PartialEq, Eq)]
enum Edge {
    Even,
    Uneven,
}

fn tall_setup() -> PageSetup {
    let mut setup = setup_with(TEXT_SIZE);
    setup.dimensions.window_height = TALL_WINDOW_HEIGHT;
    setup
}

fn page_with(setup: PageSetup, chapter: ChapterIndex) -> Page {
    let book = BookOnOneThread::open(BOOK);
    book.laid_out_book.lay_out_for(setup);
    book.laid_out_book.pages_of(chapter).unwrap()[0].clone()
}

fn kinds_with(picked_alignment: Option<ParagraphAlignment>) -> Page {
    let mut setup = tall_setup();
    setup.dimensions.picked_alignment = picked_alignment;
    page_with(setup, KINDS)
}

fn words_with(long_words: LongWords) -> Vec<String> {
    let mut setup = tall_setup();
    setup.dimensions.long_words = long_words;
    let page = page_with(setup, WORDS);
    page.lines.iter().map(text_in).collect()
}

fn edges_of(page: &Page, text: &str, inset: Pixels) -> (Edge, Edge) {
    let line = line_with(page, text);
    let first_word = line.words.iter().find(|word| word.text == text).unwrap();
    let edge = |distance: Pixels| match distance.0.abs() <= ROUNDING_ERROR.0 {
        true => Edge::Even,
        false => Edge::Uneven,
    };
    (
        edge(first_word.left - column_left() - inset),
        edge(text_right(line) - column_right()),
    )
}

#[test]
fn paragraphs_are_aligned_as_in_book_until_user_picks_alignment() {
    let page = kinds_with(None);
    let edges = |text| edges_of(&page, text, Pixels::ZERO);
    for text in ["Unset", "Started", "Lefted"] {
        assert_eq!(edges(text), (Edge::Even, Edge::Uneven), "{text}");
    }
    for text in ["Justified", "Stretched"] {
        assert_eq!(edges(text), (Edge::Even, Edge::Even), "{text}");
    }
    for text in ["Hebrew", "Righted"] {
        assert_eq!(edges(text), (Edge::Uneven, Edge::Even), "{text}");
    }
}

#[test]
fn picked_alignment_holds_in_paragraphs_justified_or_aligned_at_start() {
    let justified = kinds_with(Some(ParagraphAlignment::Justified));
    let uneven = kinds_with(Some(ParagraphAlignment::Uneven));
    for (texts, inset, uneven_edges) in [
        (
            &["Unset", "Started", "Lefted", "Justified", "Partly"][..],
            Pixels::ZERO,
            (Edge::Even, Edge::Uneven),
        ),
        (&["Listed"], LIST_INSET, (Edge::Even, Edge::Uneven)),
        (
            &["Hebrew", "Righted", "Stretched"],
            Pixels::ZERO,
            (Edge::Uneven, Edge::Even),
        ),
    ] {
        for text in texts {
            let edges = edges_of(&justified, text, inset);
            assert_eq!(edges, (Edge::Even, Edge::Even), "{text}");
            assert_eq!(edges_of(&uneven, text, inset), uneven_edges, "{text}");
        }
    }
}

#[test]
fn picked_alignment_leaves_titles_cells_code_and_other_alignments() {
    let in_book = kinds_with(None);
    for picked in PICKED {
        let page = kinds_with(Some(picked));
        for text in TEXTS_LEFT_ALONE {
            assert_eq!(
                line_with(&page, text),
                line_with(&in_book, text),
                "{picked:?} {text}"
            );
        }
    }
}

#[test]
fn whole_words_break_only_at_soft_hyphen_or_hyphen_of_book() {
    assert_eq!(
        words_with(LongWords::Split),
        [
            "A lighthouse keeper occasionally wrote extraordi-",
            "narily about it",
            "A lighthouse keeper occasionally wrote extra\u{ad}ordi-",
            "narily about",
            "A lighthouse keeper once wrote in the weather-",
            "beaten logbook",
        ]
    );
    assert_eq!(
        words_with(LongWords::Whole),
        [
            "A lighthouse keeper occasionally wrote",
            "extraordinarily about it",
            "A lighthouse keeper occasionally wrote extra\u{ad}-",
            "ordinarily about",
            "A lighthouse keeper once wrote in the weather-",
            "beaten logbook",
        ]
    );
}

#[test]
fn specimen_knows_how_book_aligns_paragraphs_in_sight() {
    let book = BookOnOneThread::open(BOOK);
    let setup = setup_with(TEXT_SIZE);
    book.laid_out_book.lay_out_for(setup.clone());
    let alignment_from = |chapter| {
        let page = book.page_holding(start_of(chapter));
        let specimen = book.laid_out_book.specimen_from(&page);
        specimen.alignment_in_book(&specimen.laid_out_for(&setup, column().width))
    };
    assert_eq!(alignment_from(0), ParagraphAlignment::Justified);
    assert_eq!(alignment_from(1), ParagraphAlignment::Uneven);
    assert_eq!(alignment_from(3), ParagraphAlignment::Uneven);
}
