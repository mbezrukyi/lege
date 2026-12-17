use super::Percent;

#[test]
fn percent_is_number_up_to_100() {
    assert_eq!(Percent::of(0), Some(Percent::ZERO));
    assert_eq!(Percent::of(100), Some(Percent::WHOLE));
    assert_eq!(Percent::of(101), None);
}

#[test]
fn part_rounds_down_to_whole_percent() {
    assert_eq!(Percent::from_part(0, 300), Percent::ZERO);
    assert_eq!(Percent::from_part(299, 300), Percent(99));
    assert_eq!(Percent::from_part(300, 300), Percent::WHOLE);
}

#[test]
fn empty_whole_gives_zero_percent() {
    assert_eq!(Percent::from_part(0, 0), Percent::ZERO);
}

#[test]
fn percent_shows_with_its_sign() {
    assert_eq!(Percent(42).to_string(), "42%");
}
