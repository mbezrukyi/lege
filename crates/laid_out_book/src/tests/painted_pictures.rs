use content::{ChapterIndex, CharacterCount, Place};
use layout::Pixels;
use layout::pages::{Ground, Page};
use layout::painting::PictureCopies;

use super::{
    BookOnOneThread, TEXT_SIZE, assert_near, column, column_left, column_right, line_with,
    text_left, text_right,
};
use crate::search::SearchedText;

const BOOK: &str = "painted-pictures";
const BLOCKS: ChapterIndex = ChapterIndex(0);
const LINES: ChapterIndex = ChapterIndex(1);

fn page_of(chapter: ChapterIndex) -> Page {
    BookOnOneThread::open(BOOK).only_page_in_tall_window(TEXT_SIZE, chapter)
}

fn painted_on<'a>(page: &'a Page, name: &str) -> Vec<(&'a Ground, PictureCopies)> {
    page.drawn_grounds()
        .flat_map(|(ground, _)| ground.picture_copies().map(move |copies| (ground, copies)))
        .filter(|(_, copies)| copies.href.0.ends_with(name))
        .collect()
}

fn only_painted_on<'a>(page: &'a Page, name: &str) -> (&'a Ground, PictureCopies) {
    let mut painted = painted_on(page, name);
    assert_eq!(painted.len(), 1, "{name}");
    painted.remove(0)
}

fn copy_counts(copies: &PictureCopies) -> (usize, usize) {
    (
        copies.across.starts_within(&copies.shown.sides).count(),
        copies.down.starts_within(&copies.shown.heights).count(),
    )
}

#[test]
fn items_with_no_marker_show_painted_bullets_beside_their_first_lines() {
    let page = page_of(BLOCKS);
    let bullets = painted_on(&page, "bullet.png");
    assert_eq!(bullets.len(), 2);
    for ((_, bullet), first_words) in bullets.iter().zip(["to share", "to mend"]) {
        let line = line_with(&page, first_words);
        assert_eq!(copy_counts(bullet), (1, 1));
        assert_near(bullet.across.start, column_left());
        assert_near(bullet.down.start, line.top + Pixels(6.0));
        assert_eq!(bullet.across.length, Pixels(9.0));
        assert_near(text_left(line), column_left() + Pixels(20.0));
    }
}

#[test]
fn repeated_picture_fills_block_inside_its_border_and_under_inner_ground() {
    let page = page_of(BLOCKS);
    let (ground, waves) = only_painted_on(&page, "wave.png");
    assert_near(waves.across.start, column_left() + Pixels(2.0));
    assert_near(waves.down.start, ground.top + Pixels(2.0));
    let (across, down) = copy_counts(&waves);
    assert!(waves.across.length * across as f32 >= column().width);
    assert!(waves.down.length * down as f32 >= ground.height);
    let line = line_with(&page, "The ferry");
    let order: Vec<bool> = page
        .drawn_grounds()
        .filter(|(ground, _)| {
            ground.top <= line.top && line.top + line.height <= ground.top + ground.height
        })
        .map(|(ground, _)| ground.is_grey_at(text_left(line), line.baseline))
        .collect();
    assert_eq!(order, [false, true]);
}

#[test]
fn picture_takes_size_and_place_book_gives() {
    let page = page_of(BLOCKS);
    let warning = line_with(&page, "Keep clear");
    let signs = painted_on(&page, "sign.png");
    let (ground, sign) = &signs[0];
    assert!(ground.top < warning.top && warning.top < ground.top + ground.height);
    assert_near(sign.across.length, TEXT_SIZE * 2.0);
    assert_near(sign.down.length, TEXT_SIZE * 2.0);
    assert_near(
        sign.across.start + sign.across.length,
        column_right() - Pixels(1.0) - TEXT_SIZE,
    );
    assert_near(
        sign.down.start + sign.down.length / 2.0,
        ground.top + ground.height / 2.0,
    );
}

#[test]
fn empty_floated_block_shows_its_picture_beside_words() {
    let page = page_of(BLOCKS);
    let signs = painted_on(&page, "sign.png");
    assert_eq!(signs.len(), 2);
    let (ground, sign) = &signs[1];
    let line = line_with(&page, "Exercise");
    assert_eq!(copy_counts(sign), (1, 1));
    assert_near(sign.across.start, column_left());
    assert_near(ground.width, TEXT_SIZE * 3.0);
    assert_near(text_left(line), column_left() + TEXT_SIZE * 4.0);
}

#[test]
fn block_with_missing_file_paints_nothing_and_keeps_its_height() {
    let page = page_of(BLOCKS);
    assert!(painted_on(&page, "lost.png").is_empty());
    assert!(page.lines.iter().all(|line| line.pictures.is_empty()));
    let (stars_ground, _) = only_painted_on(&page, "stars.png");
    let exercise = line_with(&page, "still leave it");
    let lost_height = TEXT_SIZE * 2.0;
    assert!(stars_ground.top >= exercise.top + exercise.height + lost_height);
}

#[test]
fn painted_rule_centres_its_picture() {
    let page = page_of(BLOCKS);
    let (ground, stars) = only_painted_on(&page, "stars.png");
    assert_near(
        stars.across.start + stars.across.length / 2.0,
        column_left() + column().width / 2.0,
    );
    assert_near(
        stars.down.start + stars.down.length / 2.0,
        ground.top + ground.height / 2.0,
    );
}

#[test]
fn sign_with_no_words_stands_in_line_at_width_book_gives() {
    let page = page_of(LINES);
    let line = line_with(&page, "Ann Gull");
    let envelopes = painted_on(&page, "envelope.png");
    assert_eq!(envelopes.len(), 2);
    let (ground, envelope) = &envelopes[0];
    assert_near(ground.width, TEXT_SIZE * 1.2);
    assert_near(envelope.across.length, TEXT_SIZE * 1.2);
    assert_near(envelope.down.length, TEXT_SIZE * 0.8);
    let gull = &line.words[1];
    assert_eq!(gull.text, "Gull");
    assert_near(ground.left, gull.left + gull.width);
    assert!(ground.top >= line.top && ground.top + ground.height <= line.top + line.height);
}

#[test]
fn run_over_lines_paints_one_strip_that_goes_on_from_line_to_line() {
    let page = page_of(LINES);
    let strips = painted_on(&page, "wave.png");
    assert!(strips.len() > 1);
    let whole_width = strips
        .iter()
        .fold(Pixels::ZERO, |sum, (ground, _)| sum + ground.width);
    let mut width_before = Pixels::ZERO;
    for (ground, strip) in &strips {
        let run_middle = ground.left - width_before + whole_width / 2.0;
        assert_near(strip.across.start + strip.across.length / 2.0, run_middle);
        assert_eq!(strip.down.step, None);
        width_before += ground.width;
    }
}

#[test]
fn painted_pictures_are_no_part_in_text() {
    let book = BookOnOneThread::laid_out_whole(BOOK);
    let start = |chapter: usize| Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(0),
    };
    let text = book.laid_out_book.text_between(&(start(0)..start(1)));
    assert!(text.contains("You are free:\nto share the chart with every ship in the harbour,\n"));
    assert!(!text.contains('\u{fffc}') && !text.contains(".png"));
    for page in [page_of(BLOCKS), page_of(LINES)] {
        assert_eq!(page.pictures().count(), 0);
    }
    let picture_name = SearchedText::of("bullet").unwrap();
    assert_eq!(book.laid_out_book.matches_of(&picture_name).count(), 0);
    let page = page_of(LINES);
    let line = line_with(&page, "Ann Gull");
    assert!(text_right(line) <= column_right());
}
