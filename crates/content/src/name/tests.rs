use crate::{Name, TextDirection};

fn text_direction_of(text: &str, from_book: Option<TextDirection>) -> TextDirection {
    Name::new(text.to_string(), from_book).text_direction
}

#[test]
fn name_runs_as_book_sets_whatever_its_first_letter() {
    for text in ["Harbour נמל", "נמל Harbour", "1633", ""] {
        for text_direction in [TextDirection::LeftToRight, TextDirection::RightToLeft] {
            assert_eq!(
                text_direction_of(text, Some(text_direction)),
                text_direction,
                "{text}"
            );
        }
    }
}

#[test]
fn name_with_no_text_direction_from_book_runs_by_its_first_letter() {
    for text in ["נמל.", "1633. נמל, Harbour", "«ميناء» Harbour"] {
        assert_eq!(
            text_direction_of(text, None),
            TextDirection::RightToLeft,
            "{text}"
        );
    }
    for text in ["Harbour, נמל", "1633. Harbour, נמל"] {
        assert_eq!(
            text_direction_of(text, None),
            TextDirection::LeftToRight,
            "{text}"
        );
    }
}

#[test]
fn name_with_no_letter_and_no_text_direction_from_book_runs_from_left_to_right() {
    for text in ["1633", "[ 1 ]", "١٦٣٣", ""] {
        assert_eq!(
            text_direction_of(text, None),
            TextDirection::LeftToRight,
            "{text}"
        );
    }
}
