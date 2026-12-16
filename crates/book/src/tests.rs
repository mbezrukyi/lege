#[path = "../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../tests/test_folder.rs"]
mod test_folder;

use content::{
    AnchorName, Block, ChapterIndex, Column, LinkTarget, PictureHref, Pixels, WebAddress,
};

use crate::{Book, OpenFailure, percent_decoded, resolve_href, scheme_of};

const COLUMN: Column = Column {
    width: Pixels(600.0),
    text_size: Pixels(18.0),
};

#[test]
fn a_test_book_opens_with_its_title_and_chapters() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    assert_eq!(book.title().as_deref(), Some("Three Chapters"));
    assert_eq!(book.chapter_count(), 3);
}

#[test]
fn the_table_of_contents_keeps_every_level_with_the_chapter_of_each_entry() {
    let book = Book::open(&test_book::zipped("nested-contents")).unwrap();
    let entries: Vec<String> = book
        .table_of_contents()
        .iter()
        .map(|entry| {
            format!(
                "{}{} in chapter {}",
                "  ".repeat(entry.level.0),
                entry.name,
                entry.chapter.0
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            "Part One: Winter in chapter 1",
            "  The Harbour in chapter 2",
            "  The Crossing in chapter 3",
            "    The Tide in chapter 3",
            "Part Two: Summer in chapter 4",
            "  The Island in chapter 5",
            "Afterword in chapter 6",
        ]
    );
}

#[test]
fn a_book_with_no_table_of_contents_gives_no_entries() {
    let book = Book::open(&test_book::zipped("no-contents")).unwrap();
    assert_eq!(book.table_of_contents(), []);
}

#[test]
fn a_chapter_leaves_the_book_as_content() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let chapter = book.chapter(ChapterIndex(2), COLUMN).unwrap();
    insta::assert_debug_snapshot!(chapter);
}

#[test]
fn a_copy_of_a_book_has_its_fingerprint_and_another_book_has_another() {
    let path = test_book::zipped("three-chapters");
    let path_of_copy = path.with_extension("copy.epub");
    std::fs::copy(&path, &path_of_copy).unwrap();
    let book = Book::open(&path).unwrap();
    let copy = Book::open(&path_of_copy).unwrap();
    let other_book = Book::open(&test_book::zipped("page-structure")).unwrap();
    assert_eq!(book.fingerprint(), copy.fingerprint());
    assert_ne!(book.fingerprint(), other_book.fingerprint());
}

fn failure_of(path: &std::path::Path) -> OpenFailure {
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
fn a_file_that_is_no_zip_file_is_not_an_epub() {
    assert_eq!(
        failure_of(std::path::Path::new("Cargo.toml")),
        OpenFailure::NotAnEpub
    );
    assert_eq!(failure_of(&file_with(b"")), OpenFailure::NotAnEpub);
}

#[test]
fn a_zip_file_with_no_sign_of_an_epub_is_not_an_epub() {
    let path = test_folder::empty().join("photos.zip");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    archive
        .start_file("harbour.jpg", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.finish().unwrap();
    assert_eq!(failure_of(&path), OpenFailure::NotAnEpub);
}

#[test]
fn an_epub_cut_short_is_damaged() {
    let whole = std::fs::read(test_book::zipped("three-chapters")).unwrap();
    assert_eq!(
        failure_of(&file_with(&whole[..whole.len() / 2])),
        OpenFailure::Damaged
    );
}

#[test]
fn an_epub_with_no_container_file_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("no-container")),
        OpenFailure::Damaged
    );
}

#[test]
fn an_epub_where_no_chapter_can_be_read_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("no-chapter-can-be-read")),
        OpenFailure::Damaged
    );
}

#[test]
fn an_epub_where_every_entry_of_the_reading_order_names_no_file_is_damaged() {
    assert_eq!(
        failure_of(&test_book::zipped("every-entry-names-no-file")),
        OpenFailure::Damaged
    );
}

const BOOK_OF_ENTRIES_THAT_NAME_NO_FILE: &str = "entries-that-name-no-file";

fn first_text_of(book: &Book, chapter: ChapterIndex) -> String {
    let blocks = book.chapter(chapter, COLUMN).unwrap().blocks;
    let Some(Block::Heading(heading)) = blocks.first() else {
        panic!("chapter {} starts with no heading: {blocks:?}", chapter.0);
    };
    heading
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect()
}

#[test]
fn a_first_entry_of_the_reading_order_that_names_no_file_is_no_chapter() {
    let book = Book::open(&test_book::zipped(BOOK_OF_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    assert_eq!(first_text_of(&book, ChapterIndex(0)), "The Harbour");
}

#[test]
fn a_middle_entry_of_the_reading_order_that_names_no_file_is_no_chapter() {
    let book = Book::open(&test_book::zipped(BOOK_OF_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    assert_eq!(book.chapter_count(), 2);
    assert_eq!(first_text_of(&book, ChapterIndex(1)), "The Crossing");
    assert!(book.chapter(ChapterIndex(2), COLUMN).is_err());
}

#[test]
fn the_table_of_contents_and_a_link_count_only_the_entries_that_name_a_file() {
    let book = Book::open(&test_book::zipped(BOOK_OF_ENTRIES_THAT_NAME_NO_FILE)).unwrap();
    let chapters_of_entries: Vec<ChapterIndex> = book
        .table_of_contents()
        .iter()
        .map(|entry| entry.chapter)
        .collect();
    assert_eq!(chapters_of_entries, [ChapterIndex(0), ChapterIndex(1)]);
    let targets_of_links: Vec<LinkTarget> = book
        .chapter(ChapterIndex(0), COLUMN)
        .unwrap()
        .blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.spans),
            _ => None,
        })
        .flatten()
        .filter_map(|span| span.link)
        .collect();
    assert_eq!(
        targets_of_links,
        [LinkTarget::InBook {
            chapter: ChapterIndex(1),
            anchor: None
        }]
    );
}

#[test]
fn an_epub_with_a_locked_chapter_is_locked_by_drm() {
    assert_eq!(
        failure_of(&test_book::zipped("locked-by-drm")),
        OpenFailure::LockedByDrm
    );
}

#[test]
fn an_epub_with_obfuscated_fonts_and_a_locked_picture_opens() {
    let book = Book::open(&test_book::zipped("obfuscated-font-and-locked-picture")).unwrap();
    assert!(book.chapter(ChapterIndex(0), COLUMN).is_ok());
}

#[test]
fn a_file_with_no_permission_to_read_it_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let path = test_book::zipped("three-chapters");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(failure_of(&path), OpenFailure::FileCannotBeRead);
}

#[test]
fn an_href_resolves_against_the_folder_of_the_chapter() {
    assert_eq!(
        resolve_href("/EPUB/text/one.xhtml", "../css/style.css"),
        "/EPUB/css/style.css"
    );
    assert_eq!(
        resolve_href("/EPUB/one.xhtml", "style.css"),
        "/EPUB/style.css"
    );
}

const BOOK_OF_EVERY_KIND_OF_BLOCK: &str = "code-tables-pictures";
const CHAPTER_OF_PICTURES: ChapterIndex = ChapterIndex(0);
const CHAPTER_OF_CODE_AND_A_TABLE: ChapterIndex = ChapterIndex(1);
const CHAPTER_MISSING_FROM_THE_ARCHIVE: ChapterIndex = ChapterIndex(2);
const CHAPTER_THAT_IS_NOT_TEXT: ChapterIndex = ChapterIndex(4);
const CHAPTER_THAT_IS_A_PICTURE: ChapterIndex = ChapterIndex(5);

fn blocks_that_are_not_text(chapter: ChapterIndex) -> Vec<Block> {
    Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK))
        .unwrap()
        .chapter(chapter, COLUMN)
        .unwrap()
        .blocks
        .into_iter()
        .filter(|block| !matches!(block, Block::Paragraph(_) | Block::Heading(_)))
        .collect()
}

#[test]
fn a_picture_leaves_the_book_with_its_size_or_with_only_its_description() {
    insta::assert_debug_snapshot!(blocks_that_are_not_text(CHAPTER_OF_PICTURES));
}

#[test]
fn a_code_block_and_a_table_leave_the_book_as_content() {
    insta::assert_debug_snapshot!(blocks_that_are_not_text(CHAPTER_OF_CODE_AND_A_TABLE));
}

#[test]
fn the_bytes_of_a_picture_are_read_by_its_href() {
    let book = Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK)).unwrap();
    let Block::Picture(picture) = &blocks_that_are_not_text(CHAPTER_OF_PICTURES)[0] else {
        panic!("the first block that is not text is no picture");
    };
    let bytes = book.picture(&picture.file.as_ref().unwrap().href).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(
        book.picture(&PictureHref("/EPUB/none.png".to_string()))
            .is_none()
    );
}

#[test]
fn a_chapter_that_is_missing_or_is_not_text_cannot_be_read() {
    let book = Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK)).unwrap();
    assert!(
        book.chapter(CHAPTER_MISSING_FROM_THE_ARCHIVE, COLUMN)
            .is_err()
    );
    assert!(book.chapter(CHAPTER_THAT_IS_NOT_TEXT, COLUMN).is_err());
    assert!(book.chapter(CHAPTER_OF_PICTURES, COLUMN).is_ok());
}

#[test]
fn the_stylesheets_of_a_book_are_read_with_their_imports_and_their_media() {
    let book = Book::open(&test_book::zipped("css-short-list")).unwrap();
    insta::assert_debug_snapshot!(book.chapter(ChapterIndex(0), COLUMN).unwrap().blocks);
}

#[test]
fn a_picture_in_the_reading_order_is_a_chapter_of_that_picture() {
    let blocks = blocks_that_are_not_text(CHAPTER_THAT_IS_A_PICTURE);
    let [Block::Picture(picture)] = blocks.as_slice() else {
        panic!("the chapter is not one picture: {blocks:?}");
    };
    assert!(
        picture
            .file
            .as_ref()
            .is_some_and(|file| file.href.0.ends_with("pictures/harbour.jpg"))
    );
}

const BOOK_OF_LINKS: &str = "links";
const CHAPTER_OF_THE_INDEX: ChapterIndex = ChapterIndex(0);
const CHAPTER_OF_THE_COAST: ChapterIndex = ChapterIndex(1);
const CHAPTER_OF_THE_GAZETTEER: ChapterIndex = ChapterIndex(2);

#[test]
fn a_link_leaves_the_book_with_the_chapter_or_the_web_address_it_leads_to() {
    let book = Book::open(&test_book::zipped(BOOK_OF_LINKS)).unwrap();
    let chapter = book.chapter(CHAPTER_OF_THE_INDEX, COLUMN).unwrap();
    let mut links = Vec::new();
    for block in chapter.blocks {
        if let Block::Paragraph(paragraph) = block {
            links.extend(
                paragraph
                    .spans
                    .into_iter()
                    .filter_map(|span| Some((span.text, span.link?))),
            );
        }
    }
    let in_book = |chapter: ChapterIndex, anchor: Option<&str>| LinkTarget::InBook {
        chapter,
        anchor: anchor.map(|name| AnchorName(name.to_string())),
    };
    assert_eq!(
        links,
        [
            (
                "the lighthouse".to_string(),
                in_book(CHAPTER_OF_THE_COAST, Some("lighthouse"))
            ),
            (
                "tide tables".to_string(),
                LinkTarget::Web(WebAddress("https://example.org/tides".to_string()))
            ),
            ("the lost chart".to_string(), LinkTarget::Missing),
            (
                "torn note".to_string(),
                in_book(CHAPTER_OF_THE_COAST, Some("torn-note"))
            ),
            (
                "the gazetteer".to_string(),
                in_book(CHAPTER_OF_THE_GAZETTEER, None)
            ),
            (
                "the last entry".to_string(),
                in_book(CHAPTER_OF_THE_INDEX, Some("last-entry"))
            ),
        ]
    );
}

#[test]
fn the_anchors_of_a_chapter_leave_the_book_with_their_character_counts() {
    let book = Book::open(&test_book::zipped(BOOK_OF_LINKS)).unwrap();
    let chapter = book.chapter(CHAPTER_OF_THE_INDEX, COLUMN).unwrap();
    let names: Vec<&str> = chapter
        .anchors
        .iter()
        .map(|anchor| anchor.name.0.as_str())
        .collect();
    assert_eq!(names, ["last-entry"]);
    assert!(chapter.anchors[0].characters_from_chapter_start.0 > 0);
}

#[test]
fn a_link_with_encoded_characters_or_another_scheme_is_read_as_what_it_names() {
    assert_eq!(percent_decoded("chapter%202.xhtml"), "chapter 2.xhtml");
    assert_eq!(percent_decoded("100%"), "100%");
    assert_eq!(scheme_of("https://example.org"), Some("https"));
    assert_eq!(scheme_of("mailto:pilot@example.org"), Some("mailto"));
    assert_eq!(scheme_of("chapter-2.xhtml#note:1"), None);
    assert_eq!(scheme_of("text/chapter-2.xhtml"), None);
}

const BOOK_OF_SVG_PICTURES: &str = "svg-pictures";
const CHAPTER_WITH_SVG_FILES_IN_THE_TEXT: ChapterIndex = ChapterIndex(0);
const CHAPTER_OF_ONE_SVG_FILE_IN_THE_TEXT: ChapterIndex = ChapterIndex(1);
const CHAPTER_THAT_IS_AN_SVG_FILE: ChapterIndex = ChapterIndex(2);

fn names_and_sizes_of_the_pictures(chapter: ChapterIndex) -> Vec<(String, u32, u32)> {
    Book::open(&test_book::zipped(BOOK_OF_SVG_PICTURES))
        .unwrap()
        .chapter(chapter, COLUMN)
        .unwrap()
        .blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::Picture(picture) => picture.file,
            _ => None,
        })
        .map(|file| {
            let name = file.href.0.rsplit('/').next().unwrap().to_string();
            (name, file.size.width, file.size.height)
        })
        .collect()
}

#[test]
fn an_svg_file_in_the_text_is_a_picture_with_the_size_of_its_root_element() {
    assert_eq!(
        names_and_sizes_of_the_pictures(CHAPTER_WITH_SVG_FILES_IN_THE_TEXT),
        [
            ("buoy.svg".to_string(), 240, 120),
            ("tide-table.svg".to_string(), 240, 60)
        ]
    );
    assert_eq!(
        names_and_sizes_of_the_pictures(CHAPTER_OF_ONE_SVG_FILE_IN_THE_TEXT),
        [("buoy.svg".to_string(), 240, 120)]
    );
}

#[test]
fn an_svg_file_in_the_reading_order_is_a_chapter_of_that_picture() {
    assert_eq!(
        names_and_sizes_of_the_pictures(CHAPTER_THAT_IS_AN_SVG_FILE),
        [("signal-flag.svg".to_string(), 400, 300)]
    );
}
