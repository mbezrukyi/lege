use super::CounterStyle;

fn markers(counter_style: CounterStyle, numbers: &[i64]) -> Vec<String> {
    numbers
        .iter()
        .map(|number| counter_style.marker_text(*number))
        .collect()
}

#[test]
fn bullets_are_followed_by_a_space_whatever_the_number() {
    assert_eq!(
        markers(CounterStyle::Disc, &[1, -4]),
        ["\u{2022} ", "\u{2022} "]
    );
    assert_eq!(markers(CounterStyle::Circle, &[2]), ["\u{25E6} "]);
    assert_eq!(markers(CounterStyle::Square, &[3]), ["\u{25AA} "]);
}

#[test]
fn numbers_are_followed_by_a_full_stop_and_a_space() {
    assert_eq!(
        markers(CounterStyle::Decimal, &[1, 0, -3, 1000]),
        ["1. ", "0. ", "-3. ", "1000. "]
    );
    assert_eq!(
        markers(CounterStyle::DecimalLeadingZero, &[7, 12, -7]),
        ["07. ", "12. ", "-07. "]
    );
}

#[test]
fn letters_go_on_after_the_last_one_with_two() {
    assert_eq!(
        markers(CounterStyle::LowerLatin, &[1, 26, 27, 28, 702, 703]),
        ["a. ", "z. ", "aa. ", "ab. ", "zz. ", "aaa. "]
    );
    assert_eq!(markers(CounterStyle::UpperLatin, &[3]), ["C. "]);
    assert_eq!(
        markers(CounterStyle::LowerGreek, &[1, 24, 25]),
        ["α. ", "ω. ", "αα. "]
    );
}

#[test]
fn roman_numbers_reach_from_one_to_3999() {
    assert_eq!(
        markers(CounterStyle::LowerRoman, &[1, 4, 9, 14, 40, 1994, 3999]),
        [
            "i. ",
            "iv. ",
            "ix. ",
            "xiv. ",
            "xl. ",
            "mcmxciv. ",
            "mmmcmxcix. "
        ]
    );
    assert_eq!(markers(CounterStyle::UpperRoman, &[2024]), ["MMXXIV. "]);
}

#[test]
fn numbers_out_of_range_are_digits() {
    assert_eq!(
        markers(CounterStyle::UpperRoman, &[4000, 0, -2]),
        ["4000. ", "0. ", "-2. "]
    );
    assert_eq!(markers(CounterStyle::LowerLatin, &[0, -1]), ["0. ", "-1. "]);
    assert_eq!(markers(CounterStyle::Armenian, &[10000]), ["10000. "]);
    assert_eq!(markers(CounterStyle::Georgian, &[20000]), ["20000. "]);
}

#[test]
fn armenian_and_georgian_add_their_letters() {
    assert_eq!(
        markers(CounterStyle::Armenian, &[1, 11, 1998]),
        ["Ա. ", "ԺԱ. ", "ՌՋՂԸ. "]
    );
    assert_eq!(markers(CounterStyle::LowerArmenian, &[2]), ["բ. "]);
    assert_eq!(
        markers(CounterStyle::Georgian, &[1, 8, 10000]),
        ["ა. ", "ჱ. ", "ჵ. "]
    );
}

#[test]
fn unknown_name_counts_in_digits() {
    assert_eq!(CounterStyle::named("hebrew"), CounterStyle::Decimal);
    assert_eq!(CounterStyle::named("lower-alpha"), CounterStyle::LowerLatin);
}

#[test]
fn representation_has_no_suffix() {
    let representations = |counter_style: CounterStyle, numbers: &[i64]| -> Vec<String> {
        numbers
            .iter()
            .map(|number| counter_style.representation(*number))
            .collect()
    };
    assert_eq!(
        representations(CounterStyle::Disc, &[1, 7]),
        ["\u{2022}", "\u{2022}"]
    );
    assert_eq!(
        representations(CounterStyle::Decimal, &[12, -3]),
        ["12", "-3"]
    );
    assert_eq!(
        representations(CounterStyle::LowerLatin, &[2, 27, 0]),
        ["b", "aa", "0"]
    );
    assert_eq!(representations(CounterStyle::UpperRoman, &[14]), ["XIV"]);
}
