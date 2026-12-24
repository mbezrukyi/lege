use laid_out_book::Direction;

use super::OfferedFonts;
use crate::Key;
use crate::config::FontFamily;
use crate::jump_list::StepCount;
use crate::search::Step;

const NAMES: [&str; 6] = [
    "Noto Serif",
    "Adwaita Sans",
    "Literata",
    "free mono",
    "Noto Sans",
    "FreeSerif",
];

fn family(name: &str) -> FontFamily {
    FontFamily(name.to_string())
}

fn offered(names: &[&str]) -> OfferedFonts {
    OfferedFonts::of(
        names.iter().map(|name| family(name)).collect(),
        Some("Literata"),
    )
}

fn narrowed_to(typed: &str) -> OfferedFonts {
    let mut fonts = offered(&NAMES);
    fonts.start_narrowing();
    for character in typed.chars() {
        assert!(fonts.takes_key_into_narrowing(Key::Character(character)));
    }
    fonts
}

fn in_sight(fonts: &OfferedFonts, picked: Option<&str>, font_in_book: Option<&str>) -> String {
    let picked = picked.map(family);
    let names: Vec<String> = fonts
        .in_sight(picked.as_ref(), font_in_book)
        .into_iter()
        .map(|choice| match choice.is_chosen {
            true => format!("[{}]", choice.name),
            false => choice.name,
        })
        .collect();
    names.join(", ")
}

fn after(
    fonts: &OfferedFonts,
    picked: Option<&str>,
    direction: Direction,
    count: usize,
) -> Option<String> {
    let step = Step {
        direction,
        count: StepCount(count),
    };
    let after_step = fonts.after_step(picked.map(family).as_ref(), step, None);
    after_step.map(|FontFamily(name)| name)
}

#[test]
fn three_fonts_in_order_of_their_names_stand_around_picked_one() {
    let fonts = offered(&NAMES);
    for (picked, shown) in [
        ("Adwaita Sans", "[Adwaita Sans], free mono, FreeSerif"),
        ("free mono", "Adwaita Sans, [free mono], FreeSerif"),
        ("Noto Sans", "Literata, [Noto Sans], Noto Serif"),
        ("Noto Serif", "Literata, Noto Sans, [Noto Serif]"),
    ] {
        assert_eq!(in_sight(&fonts, Some(picked), None), shown);
    }
    assert_eq!(in_sight(&offered(&["Literata"]), None, None), "Literata");
}

#[test]
fn fonts_stand_around_that_of_book_or_one_where_book_sets_none() {
    let fonts = offered(&NAMES);
    assert_eq!(
        in_sight(&fonts, None, Some("noto sans")),
        "Literata, Noto Sans, Noto Serif"
    );
    for font_in_book in [None, Some("Minion Pro")] {
        assert_eq!(
            in_sight(&fonts, None, font_in_book),
            "FreeSerif, Literata, Noto Sans"
        );
    }
}

#[test]
fn first_step_from_book_takes_its_font_or_one_where_book_sets_none() {
    let fonts = offered(&NAMES);
    let forward = Step {
        direction: Direction::Forward,
        count: StepCount(1),
    };
    assert_eq!(
        fonts.after_step(None, forward, Some("Noto Serif")),
        Some(family("Noto Serif"))
    );
    assert_eq!(
        fonts.after_step(None, forward, Some("Minion Pro")),
        Some(family("Literata"))
    );
    assert_eq!(
        after(&fonts, None, Direction::Forward, 2).as_deref(),
        Some("Noto Sans")
    );
    assert_eq!(after(&fonts, None, Direction::Back, 1), None);
}

#[test]
fn steps_stop_at_last_font_and_go_back_to_book_before_first() {
    let fonts = offered(&NAMES);
    let from = |picked, direction, count| after(&fonts, Some(picked), direction, count);
    assert_eq!(
        from("Noto Sans", Direction::Forward, usize::MAX).as_deref(),
        Some("Noto Serif")
    );
    assert_eq!(
        from("FreeSerif", Direction::Back, 2).as_deref(),
        Some("Adwaita Sans")
    );
    assert_eq!(from("FreeSerif", Direction::Back, 3), None);
    assert_eq!(from("Adwaita Sans", Direction::Back, 1), None);
}

#[test]
fn picked_font_that_lacks_letters_stands_between_its_neighbours() {
    let fonts = offered(&NAMES);
    assert_eq!(
        in_sight(&fonts, Some("Gentium"), None),
        "FreeSerif, [Gentium], Literata"
    );
    let from = |direction| after(&fonts, Some("Gentium"), direction, 1);
    assert_eq!(from(Direction::Forward).as_deref(), Some("Literata"));
    assert_eq!(from(Direction::Back).as_deref(), Some("FreeSerif"));
}

#[test]
fn typed_part_leaves_fonts_that_hold_it() {
    assert_eq!(
        in_sight(&narrowed_to("noto"), None, None),
        "Noto Sans, Noto Serif"
    );
    assert_eq!(
        in_sight(&narrowed_to("Free"), Some("FreeSerif"), None),
        "[FreeSerif]"
    );
    assert_eq!(in_sight(&narrowed_to("x"), Some("FreeSerif"), None), "");
}

#[test]
fn step_from_picked_font_that_did_not_stay_takes_first_that_did() {
    let fonts = narrowed_to("noto");
    for picked in ["Adwaita Sans", "Zilla Slab"] {
        assert_eq!(
            in_sight(&fonts, Some(picked), None),
            "Noto Sans, Noto Serif"
        );
        assert_eq!(
            after(&fonts, Some(picked), Direction::Forward, 1).as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(after(&fonts, Some(picked), Direction::Back, 1), None);
    }
}

#[test]
fn step_forward_among_no_fonts_keeps_picked_one() {
    let fonts = narrowed_to("x");
    let forward = |picked| after(&fonts, picked, Direction::Forward, 1);
    assert_eq!(forward(Some("FreeSerif")).as_deref(), Some("FreeSerif"));
    assert_eq!(forward(None), None);
}

#[test]
fn keys_go_to_narrowing_only_while_it_is_typed() {
    let mut fonts = offered(&NAMES);
    assert!(!fonts.takes_key_into_narrowing(Key::Character('n')));
    fonts.start_narrowing();
    assert!(fonts.takes_key_into_narrowing(Key::Character('n')));
    assert!(fonts.takes_key_into_narrowing(Key::Enter));
    assert!(!fonts.takes_key_into_narrowing(Key::Character('n')));
    assert_eq!(fonts.narrowing().unwrap().typed, "n");
}
