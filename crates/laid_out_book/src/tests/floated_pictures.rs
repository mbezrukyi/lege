use std::ops::Range;
use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Drawing, Line, Page, Picture};
use layout::{Pixels, Tone};

use super::{
    BookOnOneThread, LARGER_TEXT_SIZE, TEXT_SIZE, assert_near, column, column_left, column_right,
    setup_with,
};

const BOOK: &str = "floated-pictures";
const DRAWN_FIRST_LETTER: ChapterIndex = ChapterIndex(0);
const CAPTION: ChapterIndex = ChapterIndex(1);
const SEVERAL: ChapterIndex = ChapterIndex(2);
const TITLE_AND_LIST: ChapterIndex = ChapterIndex(3);
const LITTLE_ROOM: ChapterIndex = ChapterIndex(4);
const TABLES: ChapterIndex = ChapterIndex(5);
const PAGE_END: ChapterIndex = ChapterIndex(6);
const MISSING: ChapterIndex = ChapterIndex(7);
const TALL_WINDOW: Pixels = Pixels(3000.0);
const LETTER_WIDTH: Pixels = Pixels(60.0);
const LETTER_HEIGHT: Pixels = Pixels(54.0);
const BUOY_WIDTH: Pixels = Pixels(40.0);
const PHOTO_WIDTH: f32 = 0.4;
const PHOTO_MARGIN: Pixels = Pixels(18.0);
const MARGIN_BESIDE_LIST: Pixels = Pixels(27.0);

fn pages_in(window_height: Pixels, text_size: Pixels, chapter: ChapterIndex) -> Arc<[Page]> {
    let mut setup = setup_with(text_size);
    setup.dimensions.window_height = window_height;
    let book = BookOnOneThread::open(BOOK);
    book.lay_out_whole_for(setup);
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn only_page(chapter: ChapterIndex) -> Page {
    let pages = pages_in(TALL_WINDOW, TEXT_SIZE, chapter);
    assert_eq!(pages.len(), 1);
    pages[0].clone()
}

fn text_in(line: &Line) -> String {
    let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

fn line_with<'a>(page: &'a Page, text: &str) -> &'a Line {
    page.lines
        .iter()
        .find(|line| text_in(line).contains(text))
        .unwrap_or_else(|| panic!("no line holds {text}"))
}

fn lines_beside<'a>(page: &'a Page, heights: &Range<Pixels>) -> Vec<&'a Line> {
    page.lines
        .iter()
        .filter(|line| !line.words.is_empty())
        .filter(|line| line.top < heights.end && heights.start < line.top + line.height)
        .collect()
}

fn text_left(line: &Line) -> Pixels {
    line.words[0].left
}

fn text_right(line: &Line) -> Pixels {
    line.words
        .last()
        .map(|word| word.left + word.width)
        .unwrap_or_default()
}

fn pictures_on(page: &Page) -> Vec<&Picture> {
    page.pictures().collect()
}

fn right_of(picture: &Picture) -> Pixels {
    picture.left + picture.width
}

fn bottom_of(picture: &Picture) -> Pixels {
    picture.top + picture.height
}

#[test]
fn drawn_first_letter_stands_beside_first_lines_and_touches_its_word() {
    let page = only_page(DRAWN_FIRST_LETTER);
    let letter = pictures_on(&page)[0];
    assert_eq!((letter.width, letter.height), (LETTER_WIDTH, LETTER_HEIGHT));
    let first = line_with(&page, "hen I showed up");
    assert_eq!((letter.left, letter.top), (column_left(), first.top));
    let beside = lines_beside(&page, &(letter.top..bottom_of(letter)));
    assert_eq!(beside.len(), 2);
    for line in beside {
        assert_eq!(text_left(line), right_of(letter));
    }
    let below = line_with(&page, "for an hour.");
    assert_eq!(below.top, bottom_of(letter));
    assert_eq!(text_left(below), column_left());
}

#[test]
fn drawn_first_letter_in_pixels_keeps_its_size_at_larger_text_size() {
    let pages = pages_in(TALL_WINDOW, LARGER_TEXT_SIZE, DRAWN_FIRST_LETTER);
    let letter = pictures_on(&pages[0])[0];
    assert_eq!((letter.width, letter.height), (LETTER_WIDTH, LETTER_HEIGHT));
}

#[test]
fn caption_stands_under_its_picture_and_text_runs_down_beside_both() {
    let page = only_page(CAPTION);
    let photo = pictures_on(&page)[0];
    let photo_width = column().width * PHOTO_WIDTH;
    assert_near(photo.width, photo_width);
    assert_near(right_of(photo), column_right());
    let caption = line_with(&page, "The keeper in his");
    assert_near(caption.top, bottom_of(photo));
    assert_near(text_left(caption), photo.left);
    let last_caption_line = line_with(&page, "boat");
    assert!(caption.top < last_caption_line.top);
    let caption_bottom = last_caption_line.top + last_caption_line.height;
    let beside: Vec<&Line> = lines_beside(&page, &(photo.top..caption_bottom))
        .into_iter()
        .filter(|line| text_left(line) < photo.left)
        .collect();
    assert!(beside.len() > 9);
    for line in beside {
        assert_eq!(text_left(line), column_left());
        assert!(text_right(line) <= photo.left - PHOTO_MARGIN);
    }
}

#[test]
fn two_pictures_on_one_side_stand_next_to_each_other() {
    let page = only_page(SEVERAL);
    let pictures = pictures_on(&page);
    let (gull, buoy) = (pictures[0], pictures[1]);
    assert_eq!((gull.left, buoy.left), (column_left(), right_of(gull)));
    assert_eq!((gull.top, buoy.width), (buoy.top, BUOY_WIDTH));
    assert_eq!(text_left(line_with(&page, "The gull sat")), right_of(buoy));
}

#[test]
fn picture_with_no_room_beside_earlier_one_stands_below_it_and_holds_later_one_down() {
    let page = only_page(SEVERAL);
    let pictures = pictures_on(&page);
    let (first, second, small) = (pictures[2], pictures[3], pictures[4]);
    let line = line_with(&page, "Then both of them");
    assert_eq!((first.left, first.top), (column_left(), line.top));
    assert_eq!(text_left(line), right_of(first));
    assert_eq!((second.left, second.top), (column_left(), bottom_of(first)));
    assert_eq!((right_of(small), small.top), (column_right(), second.top));
}

#[test]
fn title_and_list_stand_beside_picture_until_block_that_clears_it() {
    let page = only_page(TITLE_AND_LIST);
    let keeper = pictures_on(&page)[0];
    let text_edge = right_of(keeper) + MARGIN_BESIDE_LIST;
    assert_eq!(text_left(line_with(&page, "The Lamps")), text_edge);
    assert_eq!(text_left(line_with(&page, "Beside the keeper.")), text_edge);
    for item in ["The red lamp", "The green lamp"] {
        let words = &line_with(&page, item).words;
        assert!(words[0].left < text_edge);
        assert_eq!(words[1].left, text_edge);
    }
    let below = line_with(&page, "Below the keeper.");
    assert_near(below.top, bottom_of(keeper));
    assert_eq!(text_left(below), column_left());
}

#[test]
fn line_goes_below_picture_when_no_word_fits_beside_it() {
    let page = only_page(LITTLE_ROOM);
    let pictures = pictures_on(&page);
    let with_no_room = line_with(&page, "Lighthouses stand on rocks.");
    assert_eq!(with_no_room.top, bottom_of(pictures[0]));
    assert_eq!(text_left(with_no_room), column_left());
    let with_little_room = line_with(&page, "The sea");
    assert_eq!(with_little_room.top, pictures[1].top);
    assert_eq!(text_left(with_little_room), right_of(pictures[1]));
}

#[test]
fn table_goes_below_picture_only_when_it_does_not_fit_beside_it() {
    let page = only_page(TABLES);
    let pictures = pictures_on(&page);
    let narrow_table = line_with(&page, "Red");
    assert!(narrow_table.top < bottom_of(pictures[0]));
    assert!(text_left(narrow_table) > right_of(pictures[0]));
    let wide_table = line_with(&page, "The first lamp");
    assert!(wide_table.top >= bottom_of(pictures[1]));
    assert!(text_left(wide_table) < right_of(pictures[1]));
    let after = line_with(&page, "After the lamps.");
    assert_eq!(text_left(after), column_left());
}

#[test]
fn picture_that_does_not_fit_at_page_end_stands_beside_text_at_next_page_top() {
    let window_height = setup_with(TEXT_SIZE).dimensions.window_height;
    let pages = pages_in(window_height, TEXT_SIZE, PAGE_END);
    let page_with_text_before = &pages[0];
    let page_with_keeper = &pages[1];
    assert_eq!(pictures_on(page_with_text_before).len(), 0);
    let goes_on = line_with(page_with_text_before, "The keeper does not fit");
    assert_eq!(text_left(goes_on), column_left());
    let first_top = page_with_text_before.lines[0].top;
    let last = page_with_text_before.lines.last().unwrap();
    assert!(last.top + last.height * 2.0 > window_height - first_top);
    let keeper = pictures_on(page_with_keeper)[0];
    assert_eq!((keeper.left, keeper.top), (column_left(), first_top));
    let beside = line_with(page_with_keeper, "the text that is there");
    assert_eq!(
        (beside.top, text_left(beside)),
        (first_top, right_of(keeper))
    );
    assert_eq!(page_with_keeper.start(), beside.start);
    assert!(keeper.character_in_chapter.unwrap() < beside.start);
}

#[test]
fn missing_floated_picture_shows_its_grey_words_at_its_top() {
    let page = only_page(MISSING);
    let description = line_with(&page, "A lost chart");
    assert!(
        description
            .words
            .iter()
            .all(|word| word.style.tone == Tone::Grey)
    );
    let first = line_with(&page, "Words stand at the top");
    assert_eq!(
        (description.top, text_left(description)),
        (first.top, column_left())
    );
    let width = Pixels(180.0);
    assert_eq!(text_left(first), column_left() + width);
    let beside = lines_beside(&page, &(first.top..first.top + Pixels(81.0)));
    assert_eq!(
        beside
            .iter()
            .filter(|line| text_left(line) == column_left() + width)
            .count(),
        3
    );
    assert_eq!(text_left(line_with(&page, "place.")), column_left());
}

#[test]
fn missing_floated_picture_grows_when_its_words_need_more_room() {
    let page = only_page(MISSING);
    let description_top = line_with(&page, "A chart of").top;
    let description_end = line_with(&page, "its lamps");
    assert!(description_end.top > description_top + Pixels(27.0));
    let below = line_with(&page, "Framed is the place");
    assert_near(below.top, description_end.top + description_end.height);
}

#[test]
fn missing_floated_picture_with_no_words_is_frame_nothing_or_rectangle() {
    let page = only_page(MISSING);
    let frames = pictures_on(&page);
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|frame| frame.drawing == Drawing::Frame));
    let framed = line_with(&page, "Framed is the place");
    assert_eq!(
        (frames[0].width, frames[0].height),
        (Pixels(90.0), Pixels(54.0))
    );
    assert_eq!((frames[0].left, frames[0].top), (column_left(), framed.top));
    assert_eq!(text_left(framed), right_of(frames[0]));
    assert_eq!(
        text_left(line_with(&page, "Nothing stands here.")),
        column_left()
    );
    let marked = line_with(&page, "Marked is the picture");
    assert_eq!((frames[1].left, frames[1].top), (column_left(), marked.top));
    assert_eq!(text_left(marked), right_of(frames[1]));
}
