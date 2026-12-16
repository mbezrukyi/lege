use content::{ChapterIndex, CharacterCount, Place};

use super::{JumpList, StepCount};

const ONE_STEP: StepCount = StepCount(1);

fn place(characters: usize) -> Place {
    Place {
        chapter: ChapterIndex(0),
        characters_from_chapter_start: CharacterCount(characters),
    }
}

fn list_left_at(places: std::ops::Range<usize>) -> JumpList {
    let mut jump_list = JumpList::default();
    for characters in places {
        jump_list.leave(place(characters));
    }
    jump_list
}

#[test]
fn an_empty_jump_list_goes_nowhere() {
    let mut jump_list = JumpList::default();
    assert_eq!(jump_list.go_back(place(5), ONE_STEP), None);
    assert_eq!(jump_list.go_forward(place(5), ONE_STEP), None);
    assert_eq!(jump_list.place_before_the_last_jump(), None);
}

#[test]
fn back_goes_through_the_places_from_the_newest_and_forward_returns() {
    let mut jump_list = list_left_at(0..3);
    assert_eq!(jump_list.go_back(place(9), ONE_STEP), Some(place(2)));
    assert_eq!(jump_list.go_back(place(2), ONE_STEP), Some(place(1)));
    assert_eq!(jump_list.go_back(place(1), ONE_STEP), Some(place(0)));
    assert_eq!(jump_list.go_back(place(0), ONE_STEP), None);
    assert_eq!(jump_list.go_forward(place(0), ONE_STEP), Some(place(1)));
    assert_eq!(jump_list.go_forward(place(1), ONE_STEP), Some(place(2)));
    assert_eq!(jump_list.go_forward(place(2), ONE_STEP), Some(place(9)));
    assert_eq!(jump_list.go_forward(place(9), ONE_STEP), None);
}

#[test]
fn it_holds_100_entries_and_drops_the_oldest_first() {
    let mut jump_list = list_left_at(0..100);
    assert_eq!(jump_list.entry_count(), 100);
    assert_eq!(
        jump_list.go_back(place(500), StepCount(100)),
        Some(place(0))
    );

    let mut jump_list = list_left_at(0..101);
    assert_eq!(jump_list.entry_count(), 100);
    assert_eq!(
        jump_list.go_back(place(500), StepCount(100)),
        Some(place(1))
    );
    assert_eq!(jump_list.go_back(place(1), ONE_STEP), None);
}

#[test]
fn going_back_and_forward_never_holds_more_than_100_entries() {
    let mut jump_list = list_left_at(0..100);
    let mut here = place(500);
    for _ in 0..100 {
        here = jump_list.go_back(here, ONE_STEP).unwrap();
        assert_eq!(jump_list.entry_count(), 100);
    }
    for _ in 0..100 {
        here = jump_list.go_forward(here, ONE_STEP).unwrap();
        assert_eq!(jump_list.entry_count(), 100);
    }
    assert_eq!(here, place(500));
}

#[test]
fn a_new_jump_after_going_back_drops_the_forward_entries() {
    let mut jump_list = list_left_at(0..3);
    assert_eq!(jump_list.go_back(place(9), StepCount(2)), Some(place(1)));
    jump_list.leave(place(1));
    assert_eq!(jump_list.go_forward(place(7), ONE_STEP), None);
    assert_eq!(jump_list.go_back(place(7), ONE_STEP), Some(place(1)));
    assert_eq!(jump_list.go_back(place(1), ONE_STEP), Some(place(0)));
}

#[test]
fn a_count_goes_several_steps_and_stops_at_the_oldest() {
    let mut jump_list = list_left_at(0..5);
    assert_eq!(jump_list.go_back(place(9), StepCount(3)), Some(place(2)));
    assert_eq!(jump_list.go_back(place(2), StepCount(50)), Some(place(0)));
    assert_eq!(
        jump_list.go_forward(place(0), StepCount(50)),
        Some(place(9))
    );
}

#[test]
fn a_place_left_twice_is_one_entry() {
    let mut jump_list = JumpList::default();
    jump_list.leave(place(1));
    jump_list.leave(place(2));
    jump_list.leave(place(1));
    assert_eq!(jump_list.entry_count(), 2);
    assert_eq!(jump_list.go_back(place(9), ONE_STEP), Some(place(1)));
    assert_eq!(jump_list.go_back(place(1), ONE_STEP), Some(place(2)));
}

#[test]
fn back_passes_over_the_place_the_user_is_at() {
    let mut jump_list = list_left_at(0..3);
    assert_eq!(jump_list.go_back(place(2), ONE_STEP), Some(place(1)));
}

#[test]
fn the_place_before_the_last_jump_follows_every_jump() {
    let mut jump_list = JumpList::default();
    jump_list.leave(place(1));
    assert_eq!(jump_list.place_before_the_last_jump(), Some(place(1)));
    jump_list.leave(place(2));
    assert_eq!(jump_list.place_before_the_last_jump(), Some(place(2)));
    jump_list.go_back(place(3), ONE_STEP);
    assert_eq!(jump_list.place_before_the_last_jump(), Some(place(3)));
    jump_list.go_forward(place(2), ONE_STEP);
    assert_eq!(jump_list.place_before_the_last_jump(), Some(place(2)));
}
