use content::{Block, BlockStyle, Inside};

use super::{
    COLUMN, COLUMN_LANE, DIMENSIONS, FOUR_WORDS, characters_of, line_and_word, long_word, page_in,
    page_of, paragraph, right_by, scrolled_by, shown_words, table_of,
    table_under_title_over_three_columns, table_with_long_words, to_left, to_right,
};
use crate::hebrew_letters::from_capitals;
use crate::pages::{Column, Page};
use crate::wide_tables::{Positions, Scroll};
use crate::{Pixels, TextDirection};

#[derive(Clone, Copy)]
enum Image {
    AsShown,
    Mirrored,
}

fn from_right_to_left(mut block: Block) -> Block {
    if let Inside::Table(table) = &mut block.inside {
        let rows = table.bodies.iter_mut().flat_map(|group| &mut group.rows);
        for cell in rows.flat_map(|row| &mut row.cells) {
            let blocks = std::mem::take(&mut cell.blocks);
            cell.blocks = blocks.into_iter().map(from_right_to_left).collect();
        }
    }
    Block {
        style: BlockStyle {
            text_direction: TextDirection::RightToLeft,
            ..block.style
        },
        ..block
    }
}

fn mirrored_scroll(scroll: &Scroll) -> Scroll {
    match scroll {
        Scroll::ToTableColumnAtRight { times } => to_left(*times),
        Scroll::ToTableColumnAtLeft { times } => to_right(*times),
        Scroll::RightBy(distance) => Scroll::RightBy(-*distance),
        Scroll::ToShow(characters) => Scroll::ToShow(characters.clone()),
    }
}

fn described(page: &Page, image: Image) -> Vec<String> {
    let edges_in_image = |left: Pixels, right: Pixels| match image {
        Image::AsShown => (left, right),
        Image::Mirrored => (
            DIMENSIONS.window_width - right,
            DIMENSIONS.window_width - left,
        ),
    };
    let sign_in_image = |sign: &str| match (image, sign) {
        (Image::Mirrored, "\u{2039}") => "\u{203a}".to_string(),
        (Image::Mirrored, "\u{203a}") => "\u{2039}".to_string(),
        _ => sign.to_string(),
    };
    let mut described: Vec<String> = page
        .lines
        .iter()
        .flat_map(|line| line.words.iter().map(move |word| (line, word)))
        .map(|(line, word)| {
            let first_letter: String = word.text.chars().take(1).collect();
            let shown = match line.cut().shown_part_of(word.edges()) {
                Some((left, right)) => {
                    let (left, right) = edges_in_image(left, right);
                    format!("shown from {:.1} to {:.1}", left.0, right.0)
                }
                None => "hidden".to_string(),
            };
            let lane = edges_in_image(line.lane.left, line.lane.right);
            format!(
                "{} {shown} at {:.1}, lane {:.1} to {:.1}",
                sign_in_image(&first_letter),
                line.top.0,
                lane.0.0,
                lane.1.0
            )
        })
        .collect();
    described.sort();
    described
}

#[test]
fn table_starts_at_right_with_its_hidden_part_at_left() {
    let page = page_of(vec![from_right_to_left(table_with_long_words(&[
        FOUR_WORDS,
    ]))]);
    assert_eq!(
        shown_words(&scrolled_by(&page, &[])),
        ["a 210-270", "b 145-205", "c 125-140", "\u{2039} 114-121"]
    );
}

#[test]
fn table_column_at_left_comes_whole_until_table_stops_at_its_end() {
    let page = page_of(vec![from_right_to_left(table_with_long_words(&[
        FOUR_WORDS,
    ]))]);
    let after = |times: usize| shown_words(&scrolled_by(&page, &[to_left(times)]));
    assert_eq!(
        after(1),
        [
            "a 255-275",
            "b 190-250",
            "c 125-185",
            "\u{2039} 114-121",
            "\u{203a} 279-286",
        ]
    );
    let at_end = ["b 260-275", "c 195-255", "d 130-190", "\u{203a} 279-286"];
    assert_eq!(after(2), at_end);
    assert_eq!(after(3), at_end);
}

#[test]
fn table_from_right_to_left_is_mirror_image_after_every_scroll() {
    let very_long_word = || {
        table_of(vec![vec![
            paragraph(&"a".repeat(80), None),
            paragraph(&long_word("b"), None),
        ]])
    };
    let tables: [&dyn Fn() -> Block; 3] = [
        &|| table_with_long_words(&[FOUR_WORDS, "e f g"]),
        &|| table_under_title_over_three_columns("t"),
        &very_long_word,
    ];
    for table in tables {
        let page = page_of(vec![table()]);
        let mirror_page = page_of(vec![from_right_to_left(table())]);
        let to = |letter: &str| Scroll::ToShow(characters_of(&page, letter));
        let mut scrolls: Vec<Vec<Scroll>> = vec![
            vec![],
            vec![right_by(42.0), to_right(1)],
            vec![right_by(73.0), to_left(1)],
            vec![right_by(-20.0)],
            vec![to("b")],
            vec![right_by(1000.0), to("a")],
            vec![right_by(1000.0), to("b")],
        ];
        for times in 1..5 {
            scrolls.push(vec![to_right(times)]);
            scrolls.push(vec![right_by(1000.0), to_left(times)]);
        }
        for scrolls in scrolls {
            let mirrored_scrolls: Vec<Scroll> = scrolls.iter().map(mirrored_scroll).collect();
            assert_eq!(
                described(
                    &scrolled_by(&mirror_page, &mirrored_scrolls),
                    Image::AsShown
                ),
                described(&scrolled_by(&page, &scrolls), Image::Mirrored),
                "after {scrolls:?}"
            );
        }
    }
}

#[test]
fn word_wider_than_column_shows_its_first_letters_at_its_own_side() {
    let first = long_word("a");
    let words = format!("{first} {} {}", "b".repeat(40), "C".repeat(40));
    let page = page_of(vec![table_of(vec![vec![paragraph(
        &from_capitals(&words),
        None,
    )]])]);
    let edges_after_search_for = |first_letter: &str| {
        let characters = characters_of(&page, &from_capitals(first_letter));
        let shown = scrolled_by(&page, &[Scroll::ToShow(characters)]);
        let word = line_and_word(&shown, &from_capitals(first_letter)).1;
        (word.left, word.left + word.width)
    };
    assert_eq!(edges_after_search_for("b").0, COLUMN_LANE.left);
    assert_eq!(edges_after_search_for("C").1, COLUMN_LANE.right);
}

#[test]
fn position_holds_after_text_size_change_and_table_stops_at_its_end() {
    let blocks = || vec![from_right_to_left(table_with_long_words(&[FOUR_WORDS]))];
    let page = page_of(blocks());
    let mut positions = Positions::default();
    positions.scroll(&page, &right_by(-50.0));
    let twice_as_large = Column {
        text_size: COLUMN.text_size * 2.0,
        ..COLUMN
    };
    let shown = positions
        .scrolled(&page_in(twice_as_large, None, blocks()))
        .unwrap();
    let (_, first_word) = line_and_word(&shown, "a");
    assert_eq!(first_word.left + first_word.width, Pixels(370.0));
    let wider = Column {
        width: Pixels(250.0),
        ..COLUMN
    };
    let shown = positions.scrolled(&page_in(wider, None, blocks())).unwrap();
    assert_eq!(line_and_word(&shown, "d").1.left, Pixels(80.0));
}
