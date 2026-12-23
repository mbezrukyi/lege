#[path = "../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../tests/test_folder.rs"]
mod test_folder;

use content::{
    Alignment, AnchorName, Block, BlockStyle, Chapter, ChapterIndex, FontHref, Inline, Inside,
    LinkTarget, Name, Picture, PictureHref, Span, TableCell, TextDirection, Typeface, WebAddress,
    WhiteSpace,
};

use crate::{Book, ContentsTarget, TableOfContents, open_error, scheme_of};

struct Paragraph {
    style: BlockStyle,
    inlines: Vec<Inline>,
}

fn linked_spans_in(chapter: Chapter) -> Vec<(String, LinkTarget)> {
    let targets = chapter.links;
    paragraphs_in(chapter.blocks)
        .into_iter()
        .flat_map(|paragraph| spans_in(paragraph.inlines))
        .filter_map(|span| Some((span.text, targets.get(span.link?.0)?.clone())))
        .collect()
}

fn spans_in(inlines: Vec<Inline>) -> impl Iterator<Item = Span> {
    inlines.into_iter().filter_map(|inline| match inline {
        Inline::Text(span) => Some(span),
        _ => None,
    })
}

fn every_block_in(blocks: Vec<Block>) -> Vec<Block> {
    let mut every_block = Vec::new();
    for block in blocks {
        let inner = match &block.inside {
            Inside::Blocks(blocks) => blocks.clone(),
            Inside::ListItem(item) => item.blocks.clone(),
            Inside::Table(table) => table
                .rows()
                .flat_map(|row| &row.cells)
                .flat_map(|cell| cell.blocks.clone())
                .collect(),
            Inside::Lines(_) | Inside::Picture(_) => Vec::new(),
        };
        every_block.push(block);
        every_block.extend(every_block_in(inner));
    }
    every_block
}

fn paragraphs_in(blocks: Vec<Block>) -> Vec<Paragraph> {
    every_block_in(blocks)
        .into_iter()
        .filter_map(|block| match block.inside {
            Inside::Lines(inlines) => Some(Paragraph {
                style: block.style,
                inlines,
            }),
            _ => None,
        })
        .collect()
}

fn pictures_in(blocks: Vec<Block>) -> Vec<Picture> {
    every_block_in(blocks)
        .into_iter()
        .flat_map(|block| match block.inside {
            Inside::Picture(picture) => vec![picture],
            Inside::Lines(inlines) => inlines
                .into_iter()
                .filter_map(|inline| match inline {
                    Inline::Picture(picture) => Some(*picture),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn test_book_opens_with_title_and_chapters() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    assert_eq!(book.title().unwrap().text, "Three Chapters");
    assert_eq!(book.chapter_count(), 3);
}

fn contents_lines(book_name: &str) -> Vec<String> {
    let book = Book::open(&test_book::zipped(book_name)).unwrap();
    book.table_of_contents()
        .entries()
        .iter()
        .map(|entry| {
            let indent = "  ".repeat(entry.level.0);
            let name = &entry.name.text;
            match &entry.target {
                Some(ContentsTarget {
                    chapter,
                    anchor: None,
                }) => format!("{indent}{name} in chapter {}", chapter.0),
                Some(ContentsTarget {
                    chapter,
                    anchor: Some(anchor),
                }) => format!("{indent}{name} in chapter {} at {}", chapter.0, anchor.0),
                None => format!("{indent}{name} in no chapter"),
            }
        })
        .collect()
}

#[test]
fn table_of_contents_keeps_every_level_with_chapter_for_each_entry() {
    assert_eq!(
        contents_lines("nested-contents"),
        [
            "Part One: Winter in chapter 1",
            "  The Harbour in chapter 2",
            "  The Crossing in chapter 3",
            "    The Tide in chapter 3 at tide",
            "Part Two: Summer in chapter 4",
            "  The Island in chapter 5",
            "Afterword in chapter 6",
        ]
    );
}

#[test]
fn contents_entry_keeps_anchor_it_points_at() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_LINKS)).unwrap();
    let entry_anchors: Vec<Option<AnchorName>> = book
        .table_of_contents()
        .entries()
        .iter()
        .map(|entry| entry.target.as_ref()?.anchor.clone())
        .collect();
    assert_eq!(
        entry_anchors,
        [
            None,
            None,
            Some(AnchorName("lighthouse".to_string())),
            Some(AnchorName("torn-note".to_string())),
            None,
        ]
    );
}

#[test]
fn entry_that_leads_to_no_chapter_has_no_target_and_heading_takes_first_target_below_it() {
    assert_eq!(
        contents_lines("excerpt-contents"),
        [
            "Title Page in chapter 0",
            "Part One: Winter in chapter 1",
            "  Foreword in no chapter",
            "  The Harbour in chapter 1",
            "  The Tide in chapter 2 at tide",
            "  The Island in no chapter",
            "Part Two: Summer in no chapter",
            "  The Lighthouse in no chapter",
            "  The Gazetteer in no chapter",
            "Order the Whole Book in no chapter",
        ]
    );
}

#[test]
fn book_that_names_no_file_for_table_of_contents_has_absent_one() {
    let book = Book::open(&test_book::zipped("no-contents")).unwrap();
    assert_eq!(book.table_of_contents(), TableOfContents::Absent);
}

fn damage_reason_of(book_name: &str) -> String {
    let book = Book::open(&test_book::zipped(book_name)).unwrap();
    match book.table_of_contents() {
        TableOfContents::Damaged { reason } => reason,
        table_of_contents => panic!("{book_name} has {table_of_contents:?}"),
    }
}

#[test]
fn book_whose_table_of_contents_has_entry_never_closed_opens_with_damaged_one() {
    let book = Book::open(&test_book::zipped("contents-entry-never-closed")).unwrap();
    assert_eq!(book.chapter_count(), 2);
    assert_eq!(
        damage_reason_of("contents-entry-never-closed"),
        "/EPUB/toc.ncx, line 15: ill-formed document: \
         expected `</navPoint>`, but `</navMap>` was found"
    );
}

#[test]
fn book_whose_table_of_contents_file_is_empty_has_damaged_one() {
    assert_eq!(
        damage_reason_of("empty-contents-file"),
        "/EPUB/nav.xhtml gives no entry"
    );
}

#[test]
fn contents_entry_name_with_unknown_entity_shows_it_as_written() {
    let book = Book::open(&test_book::zipped("unknown-entity-in-contents")).unwrap();
    let names: Vec<String> = book
        .table_of_contents()
        .entries()
        .iter()
        .map(|entry| entry.name.text.clone())
        .collect();
    assert_eq!(names, ["The Harbour &nosuch; Gate"]);
}

const BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT: &str = "names-from-right-to-left";
const EPUB_2_WITH_NAMES_FROM_RIGHT_TO_LEFT: &str = "names-from-right-to-left-in-epub-2";

fn with_arrow(name: &Name) -> String {
    let arrow = match name.text_direction {
        TextDirection::LeftToRight => "→",
        TextDirection::RightToLeft => "←",
    };
    format!("{arrow} {}", name.text)
}

fn title_with_arrow(book_name: &str) -> String {
    let book = Book::open(&test_book::zipped(book_name)).unwrap();
    with_arrow(&book.title().unwrap())
}

fn entries_with_arrows(book_name: &str) -> Vec<String> {
    let book = Book::open(&test_book::zipped(book_name)).unwrap();
    book.table_of_contents()
        .entries()
        .iter()
        .map(|entry| with_arrow(&entry.name))
        .collect()
}

#[test]
fn title_runs_as_package_file_sets() {
    assert_eq!(
        title_with_arrow(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT),
        "← Harbour, נמל."
    );
    assert_eq!(title_with_arrow("three-chapters"), "→ Three Chapters");
}

#[test]
fn epub_2_title_runs_by_its_first_letter_whatever_package_file_sets() {
    assert_eq!(
        title_with_arrow(EPUB_2_WITH_NAMES_FROM_RIGHT_TO_LEFT),
        "← נמל: The Harbour"
    );
}

#[test]
fn contents_entries_run_as_navigation_document_sets() {
    assert_eq!(
        entries_with_arrows(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT),
        [
            "← נמל ים.",
            "← ספינה, 3 עוגנים?",
            "← Seal Rock.",
            "→ The Crossing, נמל.",
            "→ מגדלור.",
            "← 1633",
            "← רוח חבל מפרש נמל ים ספינה עוגן מגדלור רוח חבל מפרש נמל ים ספינה עוגן מגדלור \
             רוח חבל מפרש.",
            "← חבל מפרש.",
            "← נמל.",
        ]
    );
}

#[test]
fn contents_entries_run_as_ncx_sets() {
    assert_eq!(
        entries_with_arrows(EPUB_2_WITH_NAMES_FROM_RIGHT_TO_LEFT),
        ["← נמל ים.", "→ The Quay, נמל.", "← The Crossing."]
    );
}

#[test]
fn ncx_keeps_every_level_with_chapter_for_each_entry() {
    assert_eq!(
        contents_lines(EPUB_2_WITH_NAMES_FROM_RIGHT_TO_LEFT),
        [
            "נמל ים. in chapter 0",
            "  The Quay, נמל. in chapter 0 at quay",
            "The Crossing. in chapter 1",
        ]
    );
}

#[test]
fn contents_entry_that_names_no_file_leads_to_navigation_document_itself() {
    assert_eq!(
        contents_lines(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT).last(),
        Some(&"נמל. in chapter 2 at contents".to_string())
    );
}

#[test]
fn chapter_leaves_book_as_content() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let chapter = book.chapter(ChapterIndex(2)).unwrap();
    insta::assert_debug_snapshot!(chapter);
}

#[test]
fn book_copy_has_same_fingerprint_and_another_book_has_another() {
    let path = test_book::zipped("three-chapters");
    let copy_path = path.with_extension("copy.epub");
    std::fs::copy(&path, &copy_path).unwrap();
    let book = Book::open(&path).unwrap();
    let copy = Book::open(&copy_path).unwrap();
    let other_book = Book::open(&test_book::zipped("page-structure")).unwrap();
    assert_eq!(book.fingerprint(), copy.fingerprint());
    assert_ne!(book.fingerprint(), other_book.fingerprint());
}

fn failure_of(path: &std::path::Path) -> open_error::Failure {
    match Book::open(path) {
        Ok(_) => panic!("{} opened", path.display()),
        Err(error) => error.failure,
    }
}

fn file_with(bytes: &[u8]) -> std::path::PathBuf {
    let path = test_folder::empty().join("file.epub");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn file_that_is_no_zip_file_is_not_epub() {
    assert_eq!(
        failure_of(std::path::Path::new("Cargo.toml")),
        open_error::Failure::NotEpub
    );
    assert_eq!(failure_of(&file_with(b"")), open_error::Failure::NotEpub);
}

#[test]
fn zip_file_with_no_epub_sign_is_not_epub() {
    let path = test_folder::empty().join("photos.zip");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    archive
        .start_file("harbour.jpg", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.finish().unwrap();
    assert_eq!(failure_of(&path), open_error::Failure::NotEpub);
}

#[test]
fn epub_cut_short_is_damaged() {
    let whole = std::fs::read(test_book::zipped("three-chapters")).unwrap();
    assert_eq!(
        failure_of(&file_with(&whole[..whole.len() / 2])),
        open_error::Failure::Damaged
    );
}

#[test]
fn epub_with_no_container_file_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("no-container")),
        open_error::Failure::Damaged
    );
}

#[test]
fn epub_where_no_chapter_can_be_read_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("no-chapter-can-be-read")),
        open_error::Failure::Damaged
    );
}

#[test]
fn epub_where_every_reading_order_entry_names_no_file_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("every-entry-names-no-file")),
        open_error::Failure::Damaged
    );
}

const BOOK_WITH_ENTRIES_THAT_NAME_NO_FILE: &str = "entries-that-name-no-file";

fn first_text_of(book: &Book, chapter: ChapterIndex) -> String {
    let paragraphs = paragraphs_in(book.chapter(chapter).unwrap().blocks);
    let Some(first) = paragraphs.into_iter().next() else {
        panic!("chapter {} holds no text", chapter.0);
    };
    spans_in(first.inlines).map(|span| span.text).collect()
}

fn reason_why_chapter_cannot_be_read(book: &Book, chapter: ChapterIndex) -> String {
    match book.chapter(chapter) {
        Ok(_) => panic!("chapter {} can be read", chapter.0),
        Err(error) => error.to_string(),
    }
}

#[test]
fn first_reading_order_entry_that_names_no_file_is_chapter_that_cannot_be_read() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    assert_eq!(
        reason_why_chapter_cannot_be_read(&book, ChapterIndex(0)),
        "the reading order names cover, which is no file of the book"
    );
    assert_eq!(first_text_of(&book, ChapterIndex(1)), "The Harbour");
}

#[test]
fn middle_reading_order_entry_that_names_no_file_is_chapter_that_cannot_be_read() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    assert_eq!(book.chapter_count(), 4);
    assert_eq!(
        reason_why_chapter_cannot_be_read(&book, ChapterIndex(2)),
        "the reading order names watermark, which is no file of the book"
    );
    assert_eq!(first_text_of(&book, ChapterIndex(3)), "The Crossing");
    assert_eq!(
        reason_why_chapter_cannot_be_read(&book, ChapterIndex(4)),
        "the book has no chapter 4"
    );
}

#[test]
fn table_of_contents_and_link_count_entries_that_name_no_file() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    let entry_chapters: Vec<Option<ChapterIndex>> = book
        .table_of_contents()
        .entries()
        .iter()
        .map(|entry| Some(entry.target.as_ref()?.chapter))
        .collect();
    assert_eq!(
        entry_chapters,
        [Some(ChapterIndex(1)), Some(ChapterIndex(3))]
    );
    let link_targets: Vec<LinkTarget> = linked_spans_in(book.chapter(ChapterIndex(1)).unwrap())
        .into_iter()
        .map(|(_, target)| target)
        .collect();
    assert_eq!(
        link_targets,
        [LinkTarget::InBook {
            chapter: ChapterIndex(3),
            anchor: None
        }]
    );
}

#[test]
fn chapter_with_mistake_in_xml_cannot_be_read_and_reason_names_file_and_line() {
    let book = Book::open(&test_book::zipped("mistake-in-xml")).unwrap();
    assert_eq!(first_text_of(&book, ChapterIndex(0)), "The Harbour");
    assert_eq!(
        reason_why_chapter_cannot_be_read(&book, ChapterIndex(1)),
        "/EPUB/text/crossing.xhtml, line 10: ill-formed document: \
         expected `</div>`, but `</body>` was found"
    );
}

#[test]
fn epub_where_every_chapter_has_mistake_in_xml_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("every-chapter-has-mistake-in-xml")),
        open_error::Failure::Damaged
    );
}

#[test]
fn epub_with_locked_chapter_is_locked_by_drm() {
    assert_eq!(
        failure_of(&test_book::zipped("locked-by-drm")),
        open_error::Failure::LockedByDrm
    );
}

#[test]
fn locked_chapter_is_found_by_encoded_name_and_named_decoded() {
    let Err(error) = Book::open(&test_book::zipped("locked-by-drm-with-encoded-name")) else {
        panic!("a book with a locked chapter opened");
    };
    assert_eq!(error.failure, open_error::Failure::LockedByDrm);
    assert_eq!(
        error.to_string(),
        "the chapter /EPUB/text/chapter 1 é.xhtml is locked by DRM"
    );
}

#[test]
fn epub_with_obfuscated_fonts_and_locked_picture_opens() {
    let book = Book::open(&test_book::zipped("obfuscated-font-and-locked-picture")).unwrap();
    assert!(book.chapter(ChapterIndex(0)).is_ok());
}

#[test]
fn file_with_no_read_permission_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let path = test_book::zipped("three-chapters");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(failure_of(&path), open_error::Failure::FileCannotBeRead);
}

const BOOK_WITH_EVERY_BLOCK_KIND: &str = "code-tables-pictures";
const CHAPTER_WITH_PICTURES: ChapterIndex = ChapterIndex(0);
const CHAPTER_WITH_CODE_AND_TABLE: ChapterIndex = ChapterIndex(1);
const CHAPTER_MISSING_FROM_ARCHIVE: ChapterIndex = ChapterIndex(2);
const CHAPTER_THAT_IS_NOT_TEXT: ChapterIndex = ChapterIndex(4);
const CHAPTER_THAT_IS_PICTURE: ChapterIndex = ChapterIndex(5);

fn chapter_blocks(chapter: ChapterIndex) -> Vec<Block> {
    Book::open(&test_book::zipped(BOOK_WITH_EVERY_BLOCK_KIND))
        .unwrap()
        .chapter(chapter)
        .unwrap()
        .blocks
}

fn code_in(blocks: Vec<Block>) -> Vec<Block> {
    every_block_in(blocks)
        .into_iter()
        .filter(|block| {
            matches!(block.inside, Inside::Lines(_)) && block.style.white_space == WhiteSpace::Kept
        })
        .collect()
}

fn table_texts_in(blocks: Vec<Block>) -> Vec<Vec<String>> {
    let text_of = |cell: TableCell| -> String {
        paragraphs_in(cell.blocks)
            .into_iter()
            .flat_map(|paragraph| spans_in(paragraph.inlines))
            .map(|span| span.text)
            .collect()
    };
    every_block_in(blocks)
        .into_iter()
        .filter_map(|block| match block.inside {
            Inside::Table(table) => {
                Some(table.head.into_iter().chain(table.bodies).chain(table.foot))
            }
            _ => None,
        })
        .flatten()
        .flat_map(|group| group.rows)
        .map(|row| row.cells.into_iter().map(text_of).collect())
        .collect()
}

#[test]
fn picture_leaves_book_with_its_size_when_it_can_be_read_and_with_its_description() {
    insta::assert_debug_snapshot!(pictures_in(chapter_blocks(CHAPTER_WITH_PICTURES)));
}

#[test]
fn code_block_leaves_book_as_content() {
    insta::assert_debug_snapshot!(code_in(chapter_blocks(CHAPTER_WITH_CODE_AND_TABLE)));
}

#[test]
fn table_leaves_book_with_text_from_each_cell() {
    assert_eq!(
        table_texts_in(chapter_blocks(CHAPTER_WITH_CODE_AND_TABLE)),
        [
            ["Ship", "Day", "What the keeper wrote about it"],
            [
                "Arrow",
                "Thursday",
                "Its captain always signalled the same three words, and never waited for an answer.",
            ],
            ["Gull", "Monday", "Late."],
        ]
    );
}

#[test]
fn picture_bytes_are_read_by_href() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_EVERY_BLOCK_KIND)).unwrap();
    let pictures = pictures_in(chapter_blocks(CHAPTER_WITH_PICTURES));
    let bytes = book
        .picture(&pictures[0].file.as_ref().unwrap().href)
        .unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(
        book.picture(&PictureHref("/EPUB/none.png".to_string()))
            .is_none()
    );
}

#[test]
fn chapter_that_is_missing_or_not_text_cannot_be_read() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_EVERY_BLOCK_KIND)).unwrap();
    assert!(book.chapter(CHAPTER_MISSING_FROM_ARCHIVE).is_err());
    assert!(book.chapter(CHAPTER_THAT_IS_NOT_TEXT).is_err());
    assert!(book.chapter(CHAPTER_WITH_PICTURES).is_ok());
}

#[test]
fn book_stylesheets_are_read_with_imports_and_media() {
    let book = Book::open(&test_book::zipped("css-short-list")).unwrap();
    insta::assert_debug_snapshot!(book.chapter(ChapterIndex(0)).unwrap().blocks);
}

#[test]
fn picture_in_reading_order_is_chapter_with_that_picture() {
    let blocks = chapter_blocks(CHAPTER_THAT_IS_PICTURE);
    let [
        Block {
            inside: Inside::Picture(picture),
            ..
        },
    ] = blocks.as_slice()
    else {
        panic!("the chapter is not one picture: {blocks:?}");
    };
    assert!(
        picture
            .file
            .as_ref()
            .is_some_and(|file| file.href.0.ends_with("pictures/harbour.jpg"))
    );
}

const BOOK_WITH_LINKS: &str = "links";
const INDEX_CHAPTER: ChapterIndex = ChapterIndex(0);
const COAST_CHAPTER: ChapterIndex = ChapterIndex(1);
const GAZETTEER_CHAPTER: ChapterIndex = ChapterIndex(2);

#[test]
fn link_leaves_book_with_chapter_or_web_address_it_leads_to() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_LINKS)).unwrap();
    let chapter = book.chapter(INDEX_CHAPTER).unwrap();
    let links = linked_spans_in(chapter);
    let in_book = |chapter: ChapterIndex, anchor: Option<&str>| LinkTarget::InBook {
        chapter,
        anchor: anchor.map(|name| AnchorName(name.to_string())),
    };
    assert_eq!(
        links,
        [
            (
                "the lighthouse".to_string(),
                in_book(COAST_CHAPTER, Some("lighthouse"))
            ),
            (
                "tide tables".to_string(),
                LinkTarget::Web(WebAddress("https://example.org/tides".to_string()))
            ),
            ("the lost chart".to_string(), LinkTarget::Missing),
            (
                "torn note".to_string(),
                in_book(COAST_CHAPTER, Some("torn-note"))
            ),
            (
                "the gazetteer".to_string(),
                in_book(GAZETTEER_CHAPTER, None)
            ),
            (
                "the last entry".to_string(),
                in_book(INDEX_CHAPTER, Some("last-entry"))
            ),
            ("[1]".to_string(), in_book(COAST_CHAPTER, None)),
        ]
    );
}

#[test]
fn chapter_anchors_leave_book_with_character_counts() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_LINKS)).unwrap();
    let chapter = book.chapter(INDEX_CHAPTER).unwrap();
    let names: Vec<&str> = chapter
        .anchors
        .iter()
        .map(|anchor| anchor.name.0.as_str())
        .collect();
    assert_eq!(names, ["last-entry"]);
    assert!(chapter.anchors[0].distance_from_chapter_start.0 > 0);
}

#[test]
fn link_has_scheme_only_when_it_starts_with_one() {
    assert_eq!(scheme_of("https://example.org"), Some("https"));
    assert_eq!(scheme_of("mailto:pilot@example.org"), Some("mailto"));
    assert_eq!(scheme_of("chapter-2.xhtml#note:1"), None);
    assert_eq!(scheme_of("text/chapter-2.xhtml"), None);
}

const BOOK_WITH_SVG_PICTURES: &str = "svg-pictures";
const CHAPTER_WITH_SVG_FILES_IN_TEXT: ChapterIndex = ChapterIndex(0);
const CHAPTER_WITH_ONE_SVG_FILE_IN_TEXT: ChapterIndex = ChapterIndex(1);
const CHAPTER_THAT_IS_SVG_FILE: ChapterIndex = ChapterIndex(2);

fn picture_names_and_sizes(chapter: ChapterIndex) -> Vec<(String, u32, u32)> {
    let blocks = Book::open(&test_book::zipped(BOOK_WITH_SVG_PICTURES))
        .unwrap()
        .chapter(chapter)
        .unwrap()
        .blocks;
    pictures_in(blocks)
        .into_iter()
        .filter_map(|picture| picture.file)
        .map(|file| {
            let name = file.href.0.rsplit('/').next().unwrap().to_string();
            (name, file.size.width, file.size.height)
        })
        .collect()
}

#[test]
fn svg_file_in_text_is_picture_with_root_element_size() {
    assert_eq!(
        picture_names_and_sizes(CHAPTER_WITH_SVG_FILES_IN_TEXT),
        [
            ("buoy.svg".to_string(), 240, 120),
            ("tide-table.svg".to_string(), 240, 60)
        ]
    );
    assert_eq!(
        picture_names_and_sizes(CHAPTER_WITH_ONE_SVG_FILE_IN_TEXT),
        [("buoy.svg".to_string(), 240, 120)]
    );
}

#[test]
fn svg_file_in_reading_order_is_chapter_with_that_picture() {
    assert_eq!(
        picture_names_and_sizes(CHAPTER_THAT_IS_SVG_FILE),
        [("signal-flag.svg".to_string(), 400, 300)]
    );
}

const BOOK_WITH_ENCODED_AND_RAW_NAMES: &str = "encoded-and-raw-names";
const HARBOUR_CHAPTER: ChapterIndex = ChapterIndex(0);
const CRAB_COVE_CHAPTER: ChapterIndex = ChapterIndex(1);
const GULL_ROCK_CHAPTER: ChapterIndex = ChapterIndex(2);

fn harbour_chapter() -> Chapter {
    Book::open(&test_book::zipped(BOOK_WITH_ENCODED_AND_RAW_NAMES))
        .unwrap()
        .chapter(HARBOUR_CHAPTER)
        .unwrap()
}

fn harbour_link_targets() -> Vec<LinkTarget> {
    linked_spans_in(harbour_chapter())
        .into_iter()
        .map(|(_, target)| target)
        .collect()
}

#[test]
fn link_finds_chapter_by_raw_or_encoded_name() {
    let chapters: Vec<ChapterIndex> = harbour_link_targets()
        .into_iter()
        .filter_map(|target| match target {
            LinkTarget::InBook {
                chapter,
                anchor: None,
            } => Some(chapter),
            _ => None,
        })
        .collect();
    assert_eq!(
        chapters,
        [
            CRAB_COVE_CHAPTER,
            CRAB_COVE_CHAPTER,
            GULL_ROCK_CHAPTER,
            GULL_ROCK_CHAPTER
        ]
    );
}

#[test]
fn anchor_keeps_percent_sign_that_encodes_nothing() {
    let has_anchor = harbour_link_targets().contains(&LinkTarget::InBook {
        chapter: HARBOUR_CHAPTER,
        anchor: Some(AnchorName("100%+a note".to_string())),
    });
    assert!(has_anchor);
}

#[test]
fn picture_is_found_by_raw_or_encoded_name() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_ENCODED_AND_RAW_NAMES)).unwrap();
    let widths: Vec<Option<u32>> = pictures_in(book.chapter(HARBOUR_CHAPTER).unwrap().blocks)
        .into_iter()
        .map(|picture| {
            let file = picture.file?;
            book.picture(&file.href).map(|_| file.size.width)
        })
        .collect();
    assert_eq!(widths, [Some(30), Some(30), Some(40), Some(40), Some(60)]);
}

#[test]
fn stylesheet_and_its_import_are_found_by_raw_or_encoded_name() {
    let paragraphs = paragraphs_in(harbour_chapter().blocks);
    let [_, ship, verse, ..] = paragraphs.as_slice() else {
        panic!("the harbour chapter holds fewer than three paragraphs");
    };
    assert!(matches!(&ship.inlines[0], Inline::Text(span) if span.font.is_italic));
    assert_eq!(verse.style.alignment, Alignment::Centred);
}

#[test]
fn table_of_contents_finds_chapter_by_raw_or_encoded_name() {
    let book = Book::open(&test_book::zipped(BOOK_WITH_ENCODED_AND_RAW_NAMES)).unwrap();
    let entry_chapters: Vec<Option<ChapterIndex>> = book
        .table_of_contents()
        .entries()
        .iter()
        .map(|entry| Some(entry.target.as_ref()?.chapter))
        .collect();
    assert_eq!(
        entry_chapters,
        [
            Some(HARBOUR_CHAPTER),
            Some(CRAB_COVE_CHAPTER),
            Some(GULL_ROCK_CHAPTER)
        ]
    );
}

fn brought_font(name: &str) -> Option<Vec<u8>> {
    let book = Book::open(&test_book::zipped("brought-fonts")).unwrap();
    book.font(&FontHref(format!("/EPUB/fonts/{name}")))
}

#[test]
fn obfuscated_font_is_read_back_to_its_original_bytes() {
    let original = brought_font("harbour-mono.ttf");
    assert!(original.is_some());
    assert_eq!(brought_font("harbour-mono-obfuscated.ttf"), original);
}

#[test]
fn chapters_with_same_font_list_share_its_index() {
    let book = Book::open(&test_book::zipped("brought-fonts")).unwrap();
    let typefaces = || -> Vec<Typeface> {
        paragraphs_in(book.chapter(ChapterIndex(0)).unwrap().blocks)
            .iter()
            .filter_map(|paragraph| match &paragraph.inlines[0] {
                Inline::Text(span) => Some(span.font.typeface),
                _ => None,
            })
            .collect()
    };
    let first = typefaces();
    assert_eq!(first[0], Typeface::READING);
    assert_eq!(typefaces(), first);
}
