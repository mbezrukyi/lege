use content::{Name, TextDirection};
use unicode_bidi::BidiInfo;

use super::{LEFT_TO_RIGHT_MARK, RIGHT_TO_LEFT_MARK, characters_of};

fn shown_from_left(text: &str, text_direction_from_book: Option<TextDirection>) -> String {
    let characters = characters_of(&Name::new(text.to_string(), text_direction_from_book));
    let order = BidiInfo::new(&characters, None);
    let [paragraph] = order.paragraphs.as_slice() else {
        panic!("{text} is not one paragraph");
    };
    order
        .reorder_line(paragraph, paragraph.range.clone())
        .replace([LEFT_TO_RIGHT_MARK, RIGHT_TO_LEFT_MARK], "")
}

#[test]
fn name_stands_in_order_that_book_sets() {
    let from_right_to_left = Some(TextDirection::RightToLeft);
    assert_eq!(
        shown_from_left("Harbour, נמל.", from_right_to_left),
        ".למנ ,Harbour"
    );
    assert_eq!(shown_from_left("1633.", from_right_to_left), ".1633");
    let from_left_to_right = Some(TextDirection::LeftToRight);
    assert_eq!(
        shown_from_left("נמל, Harbour.", from_left_to_right),
        "למנ, Harbour."
    );
}

#[test]
fn name_with_no_text_direction_from_book_is_ordered_by_its_first_letter() {
    assert_eq!(shown_from_left("נמל, Harbour.", None), ".Harbour ,למנ");
    assert_eq!(shown_from_left("Harbour, נמל.", None), "Harbour, למנ.");
    assert_eq!(shown_from_left("1633.", None), "1633.");
}
