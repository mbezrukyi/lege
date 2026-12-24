use content::CharacterCount;
use layout::pages::{Line, LineKind, Page, Word};
use layout::{Pixels, TextStyle};

use super::{spacing_of, usual_spacing_on};

fn line(text: &str, text_size: f32, text_height: f32) -> Line {
    let words = text.split_whitespace().map(|word| Word {
        left: Pixels::ZERO,
        width: Pixels::ZERO,
        text: word.to_string(),
        style: TextStyle::reading(Pixels(text_size)),
        characters_in_chapter: None,
    });
    Line {
        top: Pixels::ZERO,
        height: Pixels(text_height),
        baseline: Pixels::ZERO,
        text_top: Pixels::ZERO,
        text_height: Pixels(text_height),
        text_size: Pixels(text_size),
        start: CharacterCount(0),
        kind: LineKind::FirstInBlock,
        lane: Default::default(),
        words: words.collect(),
        pictures: Vec::new(),
        grounds: Vec::new(),
        borders: Vec::new(),
        wide_table_cell: None,
        floated_line_starts: Vec::new(),
    }
}

fn line_spacing_on(lines: Vec<Line>) -> f32 {
    let page = Page {
        lines,
        ..Page::default()
    };
    usual_spacing_on(&page)
}

#[test]
fn line_spacing_is_that_which_most_letters_have() {
    let spacing = line_spacing_on(vec![
        line("Title", 30.0, 30.0),
        line("Two", 30.0, 30.0),
        line("The gulls walked along the wall.", 15.0, 18.0),
    ]);
    assert_eq!(spacing, 1.2);
}

#[test]
fn page_with_no_text_has_spacing_for_book_that_sets_none() {
    assert_eq!(line_spacing_on(Vec::new()), 1.45);
    assert_eq!(line_spacing_on(vec![line("", 15.0, 18.0)]), 1.45);
}

#[test]
fn spacing_is_rounded_to_hundredths() {
    assert_eq!(spacing_of(&line("Gulls", 15.0, 18.0)), Some(1.2));
    assert_eq!(spacing_of(&line("Gulls", 18.0, 24.0)), Some(1.33));
    assert_eq!(spacing_of(&line("Gulls", 0.0, 24.0)), None);
}
