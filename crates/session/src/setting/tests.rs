use laid_out_book::Direction;
use layout::{LineHeights, Pixels};

use super::{Choice, Setting};
use crate::config::Settings;
use crate::jump_list::StepCount;
use crate::search::Step;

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
    Setting::TextSize.step(&mut settings, step);
    settings.text_size.0
}

fn text_sizes_in_sight(text_size: f32) -> String {
    in_sight(&Setting::TextSize.choices_in_sight(&with_text_size(text_size)))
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
        in_sight(&Setting::VerticalMargin.choices_in_sight(&settings)),
        "1 2 [2.5] 3 4"
    );
}
