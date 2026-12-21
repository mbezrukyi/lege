use content::ChapterIndex;

use super::{EXPECTED, Expectation, Finding, Judgement, Part, judge};

const BOOK: &str = "folder/book.epub";
const OTHER_BOOK: &str = "folder/other-book.epub";

fn finding(book: &str, part: Part) -> Finding {
    Finding {
        book: book.to_string(),
        part,
        reason: None,
    }
}

fn expectation(book: &'static str, part: Part) -> Expectation {
    Expectation {
        book,
        part,
        reason: "found by hand",
    }
}

#[test]
fn finding_on_list_is_as_expected() {
    let empty_chapter = finding(BOOK, Part::EmptyChapter(ChapterIndex(4)));
    let expectations = [expectation(BOOK, Part::EmptyChapter(ChapterIndex(4)))];
    assert_eq!(
        judge(vec![empty_chapter.clone()], &expectations),
        Judgement {
            as_expected: vec![empty_chapter],
            ..Judgement::default()
        }
    );
}

#[test]
fn finding_off_list_is_unexpected() {
    let table_of_contents = finding(BOOK, Part::TableOfContentsWithNoEntry);
    assert_eq!(
        judge(vec![table_of_contents.clone()], &[]),
        Judgement {
            unexpected: vec![table_of_contents],
            ..Judgement::default()
        }
    );
}

#[test]
fn expectation_that_no_finding_meets_is_unmet() {
    let expectations = [expectation(BOOK, Part::UnreadableChapter(ChapterIndex(1)))];
    assert_eq!(
        judge(Vec::new(), &expectations),
        Judgement {
            unmet: vec![&expectations[0]],
            ..Judgement::default()
        }
    );
}

#[test]
fn chapter_that_does_something_else_than_expected_is_unexpected_and_leaves_expectation_unmet() {
    let unreadable_chapter = finding(BOOK, Part::UnreadableChapter(ChapterIndex(4)));
    let expectations = [expectation(BOOK, Part::EmptyChapter(ChapterIndex(4)))];
    assert_eq!(
        judge(vec![unreadable_chapter.clone()], &expectations),
        Judgement {
            unexpected: vec![unreadable_chapter],
            unmet: vec![&expectations[0]],
            ..Judgement::default()
        }
    );
}

#[test]
fn expectation_is_met_only_in_its_own_book() {
    let other_book_chapter = finding(OTHER_BOOK, Part::EmptyChapter(ChapterIndex(2)));
    let expectations = [expectation(BOOK, Part::EmptyChapter(ChapterIndex(2)))];
    assert_eq!(
        judge(vec![other_book_chapter.clone()], &expectations),
        Judgement {
            unexpected: vec![other_book_chapter],
            unmet: vec![&expectations[0]],
            ..Judgement::default()
        }
    );
}

#[test]
fn findings_come_in_order_of_book_then_chapter_then_table_of_contents() {
    let findings = vec![
        finding(OTHER_BOOK, Part::EmptyChapter(ChapterIndex(1))),
        finding(BOOK, Part::TableOfContentsWithNoEntry),
        finding(BOOK, Part::UnreadableChapter(ChapterIndex(10))),
        finding(BOOK, Part::UnreadableChapter(ChapterIndex(2))),
    ];
    let parts: Vec<(String, Part)> = judge(findings, &[])
        .unexpected
        .into_iter()
        .map(|finding| (finding.book, finding.part))
        .collect();
    assert_eq!(
        parts,
        [
            (BOOK.to_string(), Part::UnreadableChapter(ChapterIndex(2))),
            (BOOK.to_string(), Part::UnreadableChapter(ChapterIndex(10))),
            (BOOK.to_string(), Part::TableOfContentsWithNoEntry),
            (OTHER_BOOK.to_string(), Part::EmptyChapter(ChapterIndex(1))),
        ]
    );
}

#[test]
fn finding_says_what_check_saw_and_after_colon_reason_from_book() {
    let table_of_contents = Finding {
        reason: Some("/OEBPS/toc.ncx gives no entry".to_string()),
        ..finding(BOOK, Part::TableOfContentsWithNoEntry)
    };
    let empty_chapter = finding(BOOK, Part::EmptyChapter(ChapterIndex(4)));
    assert_eq!(
        table_of_contents.to_string(),
        "folder/book.epub: the table of contents shows no entry: /OEBPS/toc.ncx gives no entry"
    );
    assert_eq!(
        empty_chapter.to_string(),
        "folder/book.epub: chapter 4 is empty"
    );
    assert_eq!(
        empty_chapter.as_expected(),
        "folder/book.epub: chapter 4 is empty, as expected"
    );
}

#[test]
fn list_expects_each_part_of_book_once() {
    for (index, expectation) in EXPECTED.iter().enumerate() {
        assert!(
            EXPECTED[index + 1..]
                .iter()
                .all(|later| { (later.book, later.part) != (expectation.book, expectation.part) }),
            "{expectation}"
        );
    }
}
