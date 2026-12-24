use laid_out_book::Direction;
use layout::{LineHeights, LineSpacing, ParagraphAlignment, Pixels};

use super::{Choice, Offer, Setting};
use crate::InterfaceScale;
use crate::book_look::BookLook;
use crate::config::DEFAULT_LINE_SPACING;
use crate::config::Settings;
use crate::jump_list::StepCount;
use crate::search::Step;

fn offer_with(book_look: BookLook) -> Offer {
    Offer {
        book_look,
        ..Offer::default()
    }
}

fn with_text_size(text_size: f32) -> Settings {
    Settings {
        text_size: Pixels(text_size),
        ..Settings::default()
    }
}

fn text_size_after_step(text_size: f32, direction: Direction, count: usize) -> f32 {
    let mut settings = with_text_size(text_size);
    let step = Step {
        direction,
        count: StepCount(count),
    };
    Setting::TextSize.step(&mut settings, step, &Offer::default());
    settings.text_size.0
}

fn text_sizes_in_sight(text_size: f32) -> String {
    in_sight(&Setting::TextSize.choices_in_sight(&with_text_size(text_size), &Offer::default()))
}

fn in_sight(choices: &[Choice]) -> String {
    let names: Vec<String> = choices
        .iter()
        .map(|choice| match choice.is_chosen {
            true => format!("[{}]", choice.name),
            false => choice.name.clone(),
        })
        .collect();
    names.join(" ")
}

#[test]
fn text_size_goes_two_pixels_at_each_step_and_stops_at_ends() {
    assert_eq!(text_size_after_step(18.0, Direction::Forward, 1), 20.0);
    assert_eq!(text_size_after_step(18.0, Direction::Back, 1), 16.0);
    assert_eq!(text_size_after_step(18.0, Direction::Forward, 5), 28.0);
    assert_eq!(text_size_after_step(36.0, Direction::Forward, 5), 40.0);
    assert_eq!(text_size_after_step(10.0, Direction::Back, 1), 10.0);
    for (direction, end) in [(Direction::Forward, 40.0), (Direction::Back, 10.0)] {
        assert_eq!(text_size_after_step(18.0, direction, usize::MAX), end);
    }
}

#[test]
fn text_size_between_two_choices_steps_to_nearest_one_in_direction() {
    assert_eq!(text_size_after_step(18.5, Direction::Forward, 1), 20.0);
    assert_eq!(text_size_after_step(18.5, Direction::Back, 1), 18.0);
    assert_eq!(text_size_after_step(18.5, Direction::Forward, 2), 22.0);
    assert_eq!(text_size_after_step(39.0, Direction::Forward, 1), 40.0);
}

#[test]
fn five_text_sizes_are_in_sight_with_chosen_one_in_middle_away_from_ends() {
    assert_eq!(text_sizes_in_sight(18.0), "14 16 [18] 20 22");
    assert_eq!(text_sizes_in_sight(14.0), "10 12 [14] 16 18");
    assert_eq!(text_sizes_in_sight(12.0), "10 [12] 14 16 18");
    assert_eq!(text_sizes_in_sight(10.0), "[10] 12 14 16 18");
    assert_eq!(text_sizes_in_sight(40.0), "32 34 36 38 [40]");
}

#[test]
fn text_size_between_two_choices_stands_between_them() {
    assert_eq!(text_sizes_in_sight(18.5), "16 18 [18.5] 20 22");
}

#[test]
fn number_written_by_hand_between_two_choices_is_in_sight_and_named() {
    let settings = Settings {
        vertical_margin: LineHeights(2.5),
        ..Settings::default()
    };
    assert_eq!(Setting::VerticalMargin.chosen_name(&settings), "2.5");
    assert_eq!(
        in_sight(&Setting::VerticalMargin.choices_in_sight(&settings, &Offer::default())),
        "1 2 [2.5] 3 4"
    );
}

fn line_spacing_after(chosen: LineSpacing, steps: &[(Direction, usize)]) -> LineSpacing {
    let mut settings = Settings {
        line_spacing: chosen,
        ..Settings::default()
    };
    let book_look = BookLook {
        line_spacing: 1.2,
        ..BookLook::default()
    };
    for (direction, count) in steps {
        let step = Step {
            direction: *direction,
            count: StepCount(*count),
        };
        Setting::LineSpacing.step(&mut settings, step, &offer_with(book_look.clone()));
    }
    settings.line_spacing
}

fn line_spacings_in_sight(line_spacing: LineSpacing, in_book: f32) -> String {
    let settings = Settings {
        line_spacing,
        ..Settings::default()
    };
    let book_look = BookLook {
        line_spacing: in_book,
        ..BookLook::default()
    };
    let book_choice = Setting::LineSpacing.book_choice(&settings);
    let choices = Setting::LineSpacing.choices_in_sight(&settings, &offer_with(book_look));
    in_sight(&book_choice.into_iter().chain(choices).collect::<Vec<_>>())
}

#[test]
fn first_step_from_line_spacing_of_book_takes_number_nearest_to_it() {
    let after = |count| line_spacing_after(DEFAULT_LINE_SPACING, &[(Direction::Forward, count)]);
    assert_eq!(after(1), LineSpacing::InEveryBook(1.2));
    assert_eq!(after(3), LineSpacing::InEveryBook(1.3));
    assert_eq!(after(usize::MAX), LineSpacing::InEveryBook(3.0));
    let back = line_spacing_after(DEFAULT_LINE_SPACING, &[(Direction::Back, 1)]);
    assert_eq!(back, DEFAULT_LINE_SPACING);
}

#[test]
fn step_back_from_smallest_line_spacing_goes_to_book() {
    let after = |factor, count| {
        line_spacing_after(
            LineSpacing::InEveryBook(factor),
            &[(Direction::Back, count)],
        )
    };
    assert_eq!(after(1.05, 1), LineSpacing::InEveryBook(1.0));
    assert_eq!(after(1.03, 1), LineSpacing::InEveryBook(1.0));
    assert_eq!(after(1.0, 1), DEFAULT_LINE_SPACING);
    assert_eq!(after(1.1, 3), DEFAULT_LINE_SPACING);
    assert_eq!(after(3.0, usize::MAX), DEFAULT_LINE_SPACING);
}

#[test]
fn every_line_spacing_is_reached_once_in_steps_of_five_hundredths() {
    let mut line_spacing = LineSpacing::InEveryBook(1.0);
    for index in 0..=40 {
        let expected = (100 + index * 5) as f32 / 100.0;
        assert_eq!(line_spacing, LineSpacing::InEveryBook(expected));
        line_spacing = line_spacing_after(line_spacing, &[(Direction::Forward, 1)]);
    }
    assert_eq!(line_spacing, LineSpacing::InEveryBook(3.0));
}

#[test]
fn line_spacings_stand_around_chosen_one_or_one_of_book() {
    assert_eq!(
        line_spacings_in_sight(DEFAULT_LINE_SPACING, 1.2),
        "[the book’s] 1.1 1.15 1.2 1.25 1.3"
    );
    assert_eq!(
        line_spacings_in_sight(DEFAULT_LINE_SPACING, 0.8),
        "[the book’s] 1 1.05 1.1 1.15 1.2"
    );
    assert_eq!(
        line_spacings_in_sight(LineSpacing::InEveryBook(1.45), 1.2),
        "the book’s 1.35 1.4 [1.45] 1.5 1.55"
    );
    assert_eq!(
        line_spacings_in_sight(LineSpacing::InEveryBook(1.33), 1.2),
        "the book’s 1.25 1.3 [1.33] 1.35 1.4"
    );
}

fn alignment_after(
    picked: Option<ParagraphAlignment>,
    in_book: ParagraphAlignment,
    (direction, count): (Direction, usize),
) -> Option<ParagraphAlignment> {
    let mut settings = Settings {
        picked_alignment: picked,
        ..Settings::default()
    };
    let book_look = BookLook {
        alignment: in_book,
        ..BookLook::default()
    };
    let step = Step {
        direction,
        count: StepCount(count),
    };
    Setting::Alignment.step(&mut settings, step, &offer_with(book_look.clone()));
    settings.picked_alignment
}

#[test]
fn first_step_from_alignment_of_book_takes_same_one() {
    let (justified, uneven) = (ParagraphAlignment::Justified, ParagraphAlignment::Uneven);
    let after = |in_book, count| alignment_after(None, in_book, (Direction::Forward, count));
    assert_eq!(after(justified, 1), Some(justified));
    assert_eq!(after(justified, 2), Some(uneven));
    assert_eq!(after(uneven, 1), Some(uneven));
    assert_eq!(after(uneven, usize::MAX), Some(uneven));
    assert_eq!(alignment_after(None, uneven, (Direction::Back, 1)), None);
}

#[test]
fn step_back_from_justified_goes_to_alignment_of_book() {
    let (justified, uneven) = (ParagraphAlignment::Justified, ParagraphAlignment::Uneven);
    let back_from = |picked, count| alignment_after(Some(picked), uneven, (Direction::Back, count));
    assert_eq!(back_from(uneven, 1), Some(justified));
    assert_eq!(back_from(uneven, 2), None);
    assert_eq!(back_from(justified, 1), None);
    let forward = (Direction::Forward, 1);
    assert_eq!(
        alignment_after(Some(justified), uneven, forward),
        Some(uneven)
    );
}

fn with_interface_scale(scale: f32) -> Settings {
    Settings {
        interface_scale: InterfaceScale(scale),
        ..Settings::default()
    }
}

fn interface_scale_after(scale: f32, direction: Direction, count: usize) -> f32 {
    let mut settings = with_interface_scale(scale);
    let step = Step {
        direction,
        count: StepCount(count),
    };
    Setting::InterfaceScale.step(&mut settings, step, &Offer::default());
    settings.interface_scale.0
}

fn interface_scales_in_sight(scale: f32) -> String {
    let settings = with_interface_scale(scale);
    in_sight(&Setting::InterfaceScale.choices_in_sight(&settings, &Offer::default()))
}

#[test]
fn interface_scale_goes_through_its_eight_choices_and_stops_at_ends() {
    let choices = [80.0, 90.0, 100.0, 110.0, 125.0, 150.0, 175.0, 200.0];
    for pair in choices.windows(2) {
        let [smaller, larger] = [pair[0], pair[1]];
        assert_eq!(
            interface_scale_after(smaller, Direction::Forward, 1),
            larger
        );
        assert_eq!(interface_scale_after(larger, Direction::Back, 1), smaller);
    }
    assert_eq!(interface_scale_after(100.0, Direction::Forward, 3), 150.0);
    assert_eq!(
        interface_scale_after(100.0, Direction::Forward, usize::MAX),
        200.0
    );
    assert_eq!(
        interface_scale_after(100.0, Direction::Back, usize::MAX),
        80.0
    );
}

#[test]
fn interface_scale_between_two_choices_stands_between_them_and_steps_to_nearest_one() {
    assert_eq!(interface_scale_after(130.0, Direction::Forward, 1), 150.0);
    assert_eq!(interface_scale_after(130.0, Direction::Back, 1), 125.0);
    assert_eq!(interface_scale_after(130.0, Direction::Back, 2), 110.0);
    assert_eq!(interface_scale_after(85.0, Direction::Back, 1), 80.0);
    assert_eq!(interface_scales_in_sight(130.0), "110 125 [130] 150 175");
    assert_eq!(interface_scales_in_sight(100.0), "80 90 [100] 110 125");
    assert_eq!(interface_scales_in_sight(200.0), "110 125 150 175 [200]");
}
