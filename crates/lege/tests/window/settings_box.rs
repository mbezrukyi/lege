use std::time::Duration;

use gpui::{px, size};
use image::{Rgba, RgbaImage};
use session::Start;

use crate::reference_picture::assert_matches_reference;
use crate::{test_book, test_window::TestWindow};

const BOOK: &str = "three-chapters";
const WRITE_WAIT: Duration = Duration::from_secs(1);
const SPECIMEN_LEFT: u32 = 364;
const SPECIMEN_TOP: u32 = 440;
const SPECIMEN_WIDTH: u32 = 1072;
const SPECIMEN_HEIGHT: u32 = 432;
const LETTERS_TAB_LEFT: u32 = 368;
const LETTERS_TAB_TOP: u32 = 318;
const LETTERS_TAB_WIDTH: u32 = 254;
const LETTERS_TAB_HEIGHT: u32 = 76;
const AA_WIDTH: u32 = 48;
const PAGE_ABOVE_BOX_HEIGHT: u32 = 400;
const BOOK_WITH_PICTURES: &str = "code-tables-pictures";
const BOOK_WITH_LINE_HEIGHTS: &str = "line-heights";
const BOOK_WITH_ALIGNMENTS: &str = "alignments";
const BOOK_WITH_FONTS: &str = "fonts-to-replace";
const BOOK_WITH_CODE_IN_TWO_FONTS: &str = "code-in-two-chapters";
const FIRST_PICTURE: usize = 0;
const LIGHTHOUSE_MIDDLE: Rgba<u8> = Rgba([217, 72, 59, 255]);
const PAGE_TAB_SPECIMEN_MIDDLE: (u32, u32) = (900, 598);

fn specimen_picture(window: &mut TestWindow) -> RgbaImage {
    let picture = window.picture();
    image::imageops::crop_imm(
        &picture,
        SPECIMEN_LEFT,
        SPECIMEN_TOP,
        SPECIMEN_WIDTH,
        SPECIMEN_HEIGHT,
    )
    .to_image()
}

fn closed_letters_tab_parts(window: &mut TestWindow) -> (RgbaImage, RgbaImage) {
    let picture = window.picture();
    let tab = image::imageops::crop_imm(
        &picture,
        LETTERS_TAB_LEFT,
        LETTERS_TAB_TOP,
        LETTERS_TAB_WIDTH,
        LETTERS_TAB_HEIGHT,
    )
    .to_image();
    let box_fill = tab.get_pixel(0, 0);
    let (aa_left, _, _) = tab
        .enumerate_pixels()
        .filter(|(_, _, colour)| *colour != box_fill)
        .min_by_key(|(left, _, _)| *left)
        .unwrap();
    let part = |left: u32, width: u32| {
        image::imageops::crop_imm(&tab, left, 0, width, LETTERS_TAB_HEIGHT).to_image()
    };
    let name_left = aa_left + AA_WIDTH;
    (
        part(aa_left, AA_WIDTH),
        part(name_left, LETTERS_TAB_WIDTH - name_left),
    )
}

fn open_page_tab(window: &mut TestWindow) {
    window.type_keys("s2");
    window.press("tab");
}

fn page_above_box(window: &mut TestWindow) -> RgbaImage {
    let picture = window.picture();
    image::imageops::crop_imm(&picture, 0, 0, picture.width(), PAGE_ABOVE_BOX_HEIGHT).to_image()
}

#[test]
fn specimen_and_dimmed_page_change_at_each_key() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("sj");
    assert_eq!(
        window.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n  Font [the book’s] Inter JetBrains Mono Literata\n> Size 14 16 [18] 20 22\n  Code font [the book’s] JetBrains Mono\n"
    );
    for key in ["l", "l", "h", "h", "h"] {
        let specimen_before = specimen_picture(&mut window);
        let page_before = page_above_box(&mut window);
        window.press(key);
        assert!(specimen_picture(&mut window) != specimen_before);
        assert!(page_above_box(&mut window) != page_before);
    }
}

#[test]
fn settings_box_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    window.press("s");
    assert_matches_reference("settings-box", &window.picture());
}

#[test]
fn settings_box_in_empty_window_shows_built_in_text() {
    let mut window = TestWindow::start(Start::LastBook);
    window.press("s");
    assert!(
        window
            .specimen_words()
            .starts_with("The keeper climbed the stairs")
    );
    assert_matches_reference("settings-box-in-empty-window", &window.picture());
    window.press("j");
    let specimen_before = specimen_picture(&mut window);
    window.press("l");
    assert!(specimen_picture(&mut window) != specimen_before);
}

#[test]
fn settings_box_in_light_theme_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    window.press("s");
    assert_matches_reference("settings-box-in-light-theme", &window.picture());
}

#[test]
fn settings_box_fits_in_small_window() {
    let mut window = TestWindow::open_in_window_of(size(px(420.0), px(240.0)), BOOK);
    window.press("s");
    assert_matches_reference("settings-box-in-small-window", &window.picture());
    window.press("tab");
    assert_matches_reference("settings-box-lines-tab-in-small-window", &window.picture());
}

#[test]
fn settings_box_wider_than_window_loses_both_sides_alike() {
    let mut window = TestWindow::open_in_window_of(size(px(250.0), px(500.0)), BOOK);
    window.press("s");
    window.press("tab");
    assert_matches_reference("settings-box-in-narrow-window", &window.picture());
}

#[test]
fn numbers_in_narrowest_box_stand_apart_in_every_interface_font() {
    for (interface_font, name) in [
        ("Inter", "settings-box-numbers-in-narrowest-box"),
        (
            "JetBrains Mono",
            "settings-box-wide-numbers-in-narrowest-box",
        ),
    ] {
        let mut window = TestWindow::open_in_window_with_config_file(
            size(px(420.0), px(240.0)),
            BOOK,
            &format!("interface_font = \"{interface_font}\"\nline_spacing = 2.45\n"),
        );
        window.press("s");
        window.press("tab");
        assert_matches_reference(name, &window.picture());
    }
}

#[test]
fn new_start_keeps_text_size_that_box_changed() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("sj3l");
    window.press("escape");
    let page = window.page_lines();
    window.wait(WRITE_WAIT);
    assert_eq!(window.start_again().page_lines(), page);
    window.type_keys("sjh");
    window.press("escape");
    let page = window.page_lines();
    window.press("q");
    let mut started_again = window.start_again();
    assert_eq!(started_again.page_lines(), page);
    started_again.type_keys("sj");
    assert_eq!(
        started_again.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n  Font [the book’s] Inter JetBrains Mono Literata\n> Size 18 20 [22] 24 26\n  Code font [the book’s] JetBrains Mono\n"
    );
}

#[test]
fn page_tab_is_drawn_as_its_reference_picture_with_each_row_selected() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    open_page_tab(&mut window);
    assert_eq!(
        window.words(),
        "a page\nsettings box\nLetters Lines [Page] Interface \n> Width 64 65 [66] 67 68\n  Margin 0 1 [2] 3 4\n  Theme [dark] light\n  Pictures [dimmed] full\n"
    );
    assert_matches_reference("settings-box-page-tab", &window.picture());
    window.press("j");
    window.press("l");
    assert_matches_reference("settings-box-margin", &window.picture());
    window.press("j");
    window.press("l");
    assert_matches_reference("settings-box-theme", &window.picture());
}

#[test]
fn small_window_changes_at_each_key() {
    let mut window = TestWindow::open(BOOK);
    open_page_tab(&mut window);
    for key in ["h", "h", "l", "j", "l", "l", "h"] {
        let specimen_before = specimen_picture(&mut window);
        window.press(key);
        assert!(specimen_picture(&mut window) != specimen_before);
    }
}

#[test]
fn small_window_shows_pictures_borders_and_scrolled_table() {
    for (book, name) in [
        ("borders-and-grounds", "settings-box-small-borders"),
        ("painted-pictures", "settings-box-small-painted-pictures"),
        ("wide-tables", "settings-box-small-wide-table"),
    ] {
        let mut window = TestWindow::open(book);
        open_page_tab(&mut window);
        assert_matches_reference(name, &window.picture());
    }
}

#[test]
fn low_window_shortens_specimen_first_and_then_shows_rows_around_selected_one() {
    let mut window = TestWindow::open_in_window_of(size(px(900.0), px(360.0)), BOOK);
    open_page_tab(&mut window);
    assert_matches_reference("settings-box-in-low-window", &window.picture());
    let mut window = TestWindow::open_in_window_of(size(px(900.0), px(180.0)), BOOK);
    open_page_tab(&mut window);
    window.press("G");
    assert_matches_reference("settings-box-in-lowest-window", &window.picture());
}

fn select_pictures(window: &mut TestWindow) {
    open_page_tab(window);
    window.press("G");
}

fn colour_in_specimen_middle(window: &mut TestWindow) -> Rgba<u8> {
    let (left, top) = PAGE_TAB_SPECIMEN_MIDDLE;
    *window.picture().get_pixel(left, top)
}

#[test]
fn full_shows_picture_in_its_own_colours_on_page_and_in_specimen() {
    let mut window = TestWindow::open(BOOK_WITH_PICTURES);
    let dimmed = window.colour_in_picture_middle(FIRST_PICTURE);
    assert_ne!(dimmed, LIGHTHOUSE_MIDDLE);
    select_pictures(&mut window);
    assert_eq!(colour_in_specimen_middle(&mut window), dimmed);
    assert_matches_reference("settings-box-pictures-dimmed", &window.picture());
    window.press("l");
    assert_eq!(colour_in_specimen_middle(&mut window), LIGHTHOUSE_MIDDLE);
    assert_matches_reference("settings-box-pictures-full", &window.picture());
    window.press("escape");
    assert_eq!(
        window.colour_in_picture_middle(FIRST_PICTURE),
        LIGHTHOUSE_MIDDLE
    );
}

#[test]
fn light_theme_dims_no_picture() {
    let mut window = TestWindow::open(BOOK_WITH_PICTURES);
    window.press("ctrl-r");
    assert_eq!(
        window.colour_in_picture_middle(FIRST_PICTURE),
        LIGHTHOUSE_MIDDLE
    );
    select_pictures(&mut window);
    for key in ["l", "h"] {
        assert_eq!(colour_in_specimen_middle(&mut window), LIGHTHOUSE_MIDDLE);
        window.press(key);
    }
}

#[test]
fn large_picture_from_another_page_shrinks_into_specimen() {
    let mut window = TestWindow::open(BOOK_WITH_PICTURES);
    window.type_keys("jj");
    select_pictures(&mut window);
    assert_matches_reference("settings-box-large-picture", &window.picture());
}

#[test]
fn pictures_shows_text_of_book_with_no_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("s");
    let words = window.specimen_words();
    window.type_keys("2");
    window.press("tab");
    window.press("G");
    assert!(!words.is_empty());
    assert_eq!(window.specimen_words(), words);
    assert_matches_reference("settings-box-pictures-with-no-picture", &window.picture());
}

#[test]
fn lines_tab_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_LINE_HEIGHTS);
    window.press("s");
    window.press("tab");
    assert_eq!(
        window.words(),
        "a page\nsettings box\nLetters [Lines] Page Interface \n> Spacing [the book’s] 1.1 1.15 1.2 1.25 1.3\n  Alignment [the book’s] justified uneven\n  Long words whole [split]\n"
    );
    assert_matches_reference("settings-box-lines-tab", &window.picture());
    window.type_keys("6l");
    assert_matches_reference("settings-box-line-spacing-picked", &window.picture());
    window.type_keys("99l");
    assert_matches_reference("settings-box-widest-line-spacing", &window.picture());
}

#[test]
fn cut_off_line_is_marked_when_no_whole_one_is_in_sight() {
    let mut window = TestWindow::open_in_window_of(size(px(900.0), px(302.0)), BOOK);
    window.press("s");
    window.press("tab");
    assert_matches_reference("settings-box-lines-tab-in-low-window", &window.picture());
}

#[test]
fn specimen_follows_alignment_and_long_words() {
    let mut window = TestWindow::open(BOOK_WITH_ALIGNMENTS);
    window.press("s");
    window.press("tab");
    window.press("j");
    let in_book = specimen_picture(&mut window);
    assert_matches_reference("settings-box-alignment-of-book", &window.picture());
    window.press("l");
    assert!(specimen_picture(&mut window) == in_book);
    window.press("l");
    let uneven = specimen_picture(&mut window);
    assert!(uneven != in_book);
    assert_matches_reference("settings-box-uneven-alignment", &window.picture());
    window.press("j");
    window.press("h");
    assert!(specimen_picture(&mut window) != uneven);
    assert_matches_reference("settings-box-whole-long-words", &window.picture());
}

#[test]
fn letters_tab_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_FONTS);
    window.press("s");
    assert_matches_reference("settings-box-font-of-book", &window.picture());
    window.press("l");
    assert_eq!(
        window.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n> Font the book’s Inter JetBrains Mono [Literata]\n  Size 14 16 [18] 20 22\n  Code font [the book’s] JetBrains Mono\n"
    );
    assert_matches_reference("settings-box-picked-font", &window.picture());
    window.type_keys("/inter");
    assert_matches_reference("settings-box-narrowed-fonts", &window.picture());
    window.press("enter");
    window.press("l");
    assert_eq!(
        window.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n> Font /inter the book’s [Inter]\n  Size 14 16 [18] 20 22\n  Code font [the book’s] JetBrains Mono\n"
    );
}

#[test]
fn picked_font_replaces_fonts_of_page_but_not_code_font_or_letter_it_lacks() {
    let mut window = TestWindow::open(BOOK_WITH_FONTS);
    assert_matches_reference("fonts-of-book", &window.picture());
    window.type_keys("s/inter");
    window.press("enter");
    window.press("l");
    window.press("escape");
    assert_matches_reference("fonts-of-book-replaced", &window.picture());
    window.wait(WRITE_WAIT);
    assert_eq!(window.config_file_text(), "reading_font = \"Inter\"\n");
    let page = window.page_lines();
    assert_eq!(window.start_again().page_lines(), page);
}

#[test]
fn code_font_goes_from_that_of_book_to_picked_one_and_back() {
    let mut window = TestWindow::open(BOOK_WITH_FONTS);
    window.press("s");
    window.press("G");
    assert_eq!(
        window.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n  Font [the book’s] Inter JetBrains Mono Literata\n  Size 14 16 [18] 20 22\n> Code font [the book’s] JetBrains Mono\n"
    );
    assert_matches_reference("settings-box-code-font-of-book", &window.picture());
    window.press("l");
    assert_matches_reference("settings-box-code-font", &window.picture());
    window.type_keys("k5lj");
    assert_matches_reference("settings-box-code-font-in-large-text", &window.picture());
    window.type_keys("kddjh");
    window.press("escape");
    assert_matches_reference("fonts-of-book", &window.picture());
}

#[test]
fn picked_code_font_replaces_fonts_of_code_on_page_and_nothing_else() {
    let mut window = TestWindow::start_with_config_file(
        Start::Path(test_book::zipped(BOOK_WITH_FONTS)),
        "code_font = \"Inter\"\n",
    );
    assert_matches_reference("fonts-of-book-with-other-code-font", &window.picture());
    window.press("s");
    window.press("G");
    assert_eq!(
        window.words(),
        "a page\nsettings box\n[Letters] Lines Page Interface \n  Font [the book’s] Inter JetBrains Mono Literata\n  Size 14 16 [18] 20 22\n> Code font the book’s [Inter] JetBrains Mono\n"
    );
    let in_inter = specimen_picture(&mut window);
    window.type_keys("dd");
    assert!(specimen_picture(&mut window) != in_inter);
    window.press("escape");
    assert_matches_reference("fonts-of-book", &window.picture());
    window.wait(WRITE_WAIT);
    assert_eq!(window.config_file_text(), "");
    assert_matches_reference("fonts-of-book", &window.start_again().picture());
}

#[test]
fn letter_that_code_font_lacks_comes_from_font_that_book_names_for_code() {
    let mut window = TestWindow::start_with_config_file(
        Start::Path(test_book::zipped(BOOK_WITH_CODE_IN_TWO_FONTS)),
        "code_font = \"Inter\"\n",
    );
    window.press("G");
    assert_matches_reference("code-with-letter-that-picked-font-lacks", &window.picture());
}

#[test]
fn interface_font_changes_box_and_command_box_and_not_page() {
    let mut window = TestWindow::open(BOOK);
    let page = window.picture();
    window.press("s");
    window.type_keys("3");
    window.press("tab");
    assert_eq!(
        window.words(),
        "a page\nsettings box\nLetters Lines Page [Interface] \n> Font [Inter] JetBrains Mono Literata\n  Scale 80 90 [100] 110 125\n"
    );
    assert_matches_reference("settings-box-interface-tab", &window.picture());
    window.press("l");
    assert_matches_reference("settings-box-other-interface-font", &window.picture());
    window.press("escape");
    assert!(window.picture() == page);
    window.wait(WRITE_WAIT);
    let saved_text = "interface_font = \"JetBrains Mono\"\n";
    assert_eq!(window.config_file_text(), saved_text);
    let mut started_again = window.start_again();
    started_again.type_keys(":set");
    assert_matches_reference("command-box-in-other-font", &started_again.picture());
}

#[test]
fn interface_font_changes_tab_names_and_not_aa() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("s3");
    window.press("tab");
    let (aa, name) = closed_letters_tab_parts(&mut window);
    for key in ["l", "l"] {
        window.press(key);
        let (aa_after, name_after) = closed_letters_tab_parts(&mut window);
        assert!(aa_after == aa);
        assert!(name_after != name);
    }
}

#[test]
fn interface_tab_fits_in_small_windows() {
    for (width, height, name) in [
        (420.0, 240.0, "settings-box-interface-tab-in-small-window"),
        (900.0, 180.0, "settings-box-interface-tab-in-lowest-window"),
    ] {
        let mut window = TestWindow::open_in_window_of(size(px(width), px(height)), BOOK);
        window.type_keys("s3");
        window.press("tab");
        window.press("l");
        assert_matches_reference(name, &window.picture());
    }
}
