use content::{Block, Chapter, CharacterCount, Heading, HeadingLevel, Paragraph, Span};

use super::{Page, PageSettings, lay_out, page_holding};
use crate::{FixedWidthMeasurer, Pixels};

const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    text_size: Pixels(10.0),
    line_spacing: 2.0,
    column_width_in_characters: 30,
    vertical_margin_in_lines: 1.0,
};

fn plain(text: &str) -> Vec<Span> {
    vec![Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
    }]
}

fn chapter() -> Chapter {
    let sentence = "The gulls walked along the harbour wall as if they owned it.";
    let mut blocks = vec![Block::Heading(Heading {
        level: HeadingLevel::One,
        spans: plain("The Harbour"),
    })];
    for _ in 0..5 {
        blocks.push(Block::Paragraph(Paragraph {
            spans: plain(sentence),
        }));
    }
    Chapter { blocks }
}

fn drawn(pages: &[Page]) -> String {
    let mut text = String::new();
    for (index, page) in pages.iter().enumerate() {
        text.push_str(&format!("page {index}, from character {}\n", page.start.0));
        for line in &page.lines {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            let left = line.words.first().map_or(0.0, |word| word.left.0);
            text.push_str(&format!(
                "  top {:>5} left {:>5}  {}\n",
                line.top.0,
                left,
                words.join(" ")
            ));
        }
    }
    text
}

#[test]
fn a_chapter_becomes_pages_of_whole_lines_in_a_centred_column() {
    insta::assert_snapshot!(drawn(&lay_out(&chapter(), &SETTINGS, &FixedWidthMeasurer)));
}

#[test]
fn a_narrow_window_shrinks_the_column() {
    let settings = PageSettings {
        window_width: Pixels(120.0),
        ..SETTINGS
    };
    let pages = lay_out(&chapter(), &settings, &FixedWidthMeasurer);
    let rightmost = pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| word.left.0 + word.text.chars().count() as f32 * 5.0)
        .fold(0.0, f32::max);
    assert!(rightmost <= 110.0, "a word ends at {rightmost}");
}

#[test]
fn an_empty_chapter_is_one_empty_page() {
    let pages = lay_out(&Chapter::default(), &SETTINGS, &FixedWidthMeasurer);
    assert_eq!(pages, vec![Page::default()]);
}

#[test]
fn the_page_of_a_place_is_the_last_one_that_starts_before_it() {
    let pages = lay_out(&chapter(), &SETTINGS, &FixedWidthMeasurer);
    assert!(pages.len() >= 3);
    assert_eq!(page_holding(&pages, CharacterCount(0)), 0);
    assert_eq!(page_holding(&pages, pages[1].start), 1);
    assert_eq!(
        page_holding(&pages, CharacterCount(pages[2].start.0 - 1)),
        1
    );
    assert_eq!(
        page_holding(&pages, CharacterCount(usize::MAX)),
        pages.len() - 1
    );
}
