use content::{
    AnchorName, Block, Chapter, ChapterIndex, LanguageTag, LinkTarget, PictureFile, PictureHref,
    PictureSize, WebAddress,
};
use css::{Column, Stylesheet};

use super::{FilesOfBook, read_chapter};

struct TestFiles;

impl FilesOfBook for TestFiles {
    fn href_of_chapter(&self) -> &str {
        HREF_OF_CHAPTER
    }

    fn stylesheet(&self, href_of_referrer: &str, url: &str) -> Option<Stylesheet> {
        let css_text = match (href_of_referrer, url) {
            (HREF_OF_CHAPTER, "style.css") => STYLESHEET,
            (HREF_OF_CHAPTER, "print.css") => STYLESHEET_FOR_PRINT,
            ("style.css", "verse.css") => IMPORTED_STYLESHEET,
            _ => return None,
        };
        Some(Stylesheet {
            href: url.to_string(),
            css_text: css_text.to_string(),
            media: String::new(),
        })
    }

    fn link_target(&self, href: &str) -> LinkTarget {
        match href {
            "https://example.org/tides" => LinkTarget::Web(WebAddress(href.to_string())),
            "#lamp" => LinkTarget::InBook {
                chapter: ChapterIndex(0),
                anchor: Some(AnchorName("lamp".to_string())),
            },
            "crossing.xhtml" => LinkTarget::InBook {
                chapter: ChapterIndex(1),
                anchor: None,
            },
            _ => LinkTarget::Missing,
        }
    }

    fn picture(&self, href: &str) -> Option<PictureFile> {
        (href == "lighthouse.png").then(|| PictureFile {
            href: PictureHref(href.to_string()),
            size: PictureSize {
                width: 240,
                height: 160,
            },
        })
    }
}

const HREF_OF_CHAPTER: &str = "chapter.xhtml";
const STYLESHEET: &str = "@import 'verse.css'; .ship { font-style: italic }
    .note, .aside > p { display: none } .veiled { visibility: hidden }
    .part { page-break-before: always } .colophon { page-break-after: always }
    .empty-line { height: 1em; margin: 0 } .anchor { height: 0 }
    @media (max-width: 400px) { .only-wide { display: none } }";
const IMPORTED_STYLESHEET: &str = ".verse { text-align: center }";
const STYLESHEET_FOR_PRINT: &str = "p { font-weight: bold }";
const WIDE_COLUMN: Column = Column {
    width_in_pixels: 600.0,
    text_size_in_pixels: 18.0,
};
const NARROW_COLUMN: Column = Column {
    width_in_pixels: 300.0,
    text_size_in_pixels: 18.0,
};

fn chapter_in(column: Column, html_attributes: &str, body: &str) -> Chapter {
    let markup = format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"{html_attributes}><head><title>Hidden</title>\
         <link rel=\"stylesheet\" href=\"style.css\"/>\
         <link rel=\"stylesheet\" href=\"print.css\" media=\"print\"/>\
         <link rel=\"alternate stylesheet\" href=\"print.css\"/></head>\
         <body>{body}</body></html>"
    );
    read_chapter(
        &markup,
        Some(LanguageTag("en".to_string())),
        column,
        &TestFiles,
    )
}

fn chapter_of(html_attributes: &str, body: &str) -> Chapter {
    chapter_in(WIDE_COLUMN, html_attributes, body)
}

fn outline_in(column: Column, body: &str) -> String {
    let mut outline = String::new();
    write_outline(&chapter_in(column, "", body).blocks, 0, &mut outline);
    outline
}

fn content_of(body: &str) -> String {
    format!("{:#?}", chapter_of("", body).blocks)
}

fn outline_of(body: &str) -> String {
    let mut outline = String::new();
    write_outline(&chapter_of("", body).blocks, 0, &mut outline);
    outline
}

fn write_outline(blocks: &[Block], depth: usize, outline: &mut String) {
    let indent = "  ".repeat(depth);
    let text_of = |spans: &[content::Span]| -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    };
    for block in blocks {
        match block {
            Block::Heading(heading) => outline.push_str(&format!(
                "{indent}heading {:?} {:?}: {}\n",
                heading.level,
                heading.alignment,
                text_of(&heading.spans)
            )),
            Block::Paragraph(paragraph) => outline.push_str(&format!(
                "{indent}paragraph {:?}: {}\n",
                paragraph.alignment,
                text_of(&paragraph.spans)
            )),
            Block::BlockQuote(quote) => {
                outline.push_str(&format!("{indent}block quote\n"));
                write_outline(&quote.blocks, depth + 1, outline);
            }
            Block::List(list) => {
                outline.push_str(&format!("{indent}list {:?}\n", list.kind));
                for item in &list.items {
                    outline.push_str(&format!("{indent}  item\n"));
                    write_outline(&item.blocks, depth + 2, outline);
                }
            }
            Block::CodeBlock(code) => {
                outline.push_str(&format!("{indent}code block\n"));
                for line in code.text.split('\n') {
                    outline.push_str(&format!("{indent}  |{line}\n"));
                }
            }
            Block::Table(table) => {
                outline.push_str(&format!("{indent}table\n"));
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .cells
                        .iter()
                        .map(|cell| format!("{:?}: {}", cell.alignment, text_of(&cell.spans)))
                        .collect();
                    outline.push_str(&format!("{indent}  row [{}]\n", cells.join("] [")));
                }
            }
            Block::Picture(picture) => outline.push_str(&format!(
                "{indent}picture {:?}, described as {:?}\n",
                picture.file.as_ref().map(|file| (
                    file.href.0.as_str(),
                    file.size.width,
                    file.size.height
                )),
                picture.description
            )),
            Block::BlankLine => outline.push_str(&format!("{indent}blank line\n")),
            Block::HorizontalRule => outline.push_str(&format!("{indent}horizontal rule\n")),
            Block::PageBreak => outline.push_str(&format!("{indent}page break\n")),
        }
    }
}

#[test]
fn paragraphs_and_headings_become_blocks() {
    insta::assert_snapshot!(content_of(
        "<h1>The Storm</h1>\n<p>It began\n   at dawn.</p>\n<div><p>Nobody slept.</p></div>"
    ));
}

#[test]
fn italic_and_bold_come_from_tags_and_from_a_class() {
    insta::assert_snapshot!(content_of(
        "<p>The <span class=\"ship\">Arrow</span> was <em>very</em> <b>fast</b>.</p>"
    ));
}

#[test]
fn text_outside_any_paragraph_is_kept() {
    insta::assert_snapshot!(content_of("loose text<p>a paragraph</p>more loose text"));
}

#[test]
fn a_block_quote_keeps_its_blocks_inside() {
    insta::assert_snapshot!(outline_of(
        "<p>Before.</p><blockquote><p>First quoted.</p><p>Second quoted.</p></blockquote><p>After.</p>"
    ));
}

#[test]
fn lists_keep_their_kind_their_items_and_their_nesting() {
    insta::assert_snapshot!(outline_of(
        "<ul><li>Rope</li><li><p>Sail</p><ol><li>Main</li><li>Jib</li></ol></li></ul>\
         <ol><li>One</li>loose<li>Two</li></ol><li>No list</li>"
    ));
}

#[test]
fn a_centred_line_comes_from_the_stylesheet_and_from_the_tag() {
    insta::assert_snapshot!(outline_of(
        "<p class=\"verse\">O Captain!</p><div class=\"verse\"><h2>Part <em>Two</em></h2></div>\
         <center>* * *</center><p>Plain.</p>"
    ));
}

#[test]
fn the_language_of_the_chapter_goes_before_the_language_of_the_book() {
    let language_of = |html_attributes| chapter_of(html_attributes, "").language;
    assert_eq!(language_of(""), Some(LanguageTag("en".to_string())));
    assert_eq!(
        language_of(" xml:lang=\"de-CH\""),
        Some(LanguageTag("de-CH".to_string()))
    );
    assert_eq!(
        language_of(" lang=\"fr\""),
        Some(LanguageTag("fr".to_string()))
    );
}

#[test]
fn a_code_block_keeps_its_line_breaks_and_its_indent() {
    insta::assert_snapshot!(outline_of(
        "<p>Before.</p><pre>\n<code>fn main() {\n\t<b>run</b>();<br/>}\n</code></pre><p>After.</p><pre>  \n </pre>"
    ));
}

#[test]
fn a_table_keeps_its_rows_and_the_text_of_its_cells() {
    insta::assert_snapshot!(outline_of(
        "<table><caption>Ships</caption><thead><tr><th>Ship</th><th>Day</th></tr></thead>\
         <tbody><tr><td><p>The <em>Arrow</em></p><p>of the north</p></td><td class=\"verse\">Thursday</td></tr>\
         <tr><td><ul><li>Gull</li><li>Tern</li></ul></td><td></td></tr></tbody></table><p>After.</p>"
    ));
}

#[test]
fn a_picture_is_a_block_with_its_file_and_its_description() {
    insta::assert_snapshot!(outline_of(
        "<p>Before <img src=\"lighthouse.png\" alt=\"A  lighthouse\n at dusk\"/> after.</p>\
         <svg><image xlink:href=\"lighthouse.png\"/></svg>\
         <img src=\"missing.png\" alt=\"A harbour\"/>\
         <img src=\"missing.png\" alt=\"\"/><img src=\"missing.png\"/>"
    ));
}

#[test]
fn text_that_the_stylesheet_hides_is_left_out() {
    insta::assert_snapshot!(outline_of(
        "<p>Shown.</p><p class=\"note\">A hidden paragraph.</p>\
         <p>Kept<span class=\"note\"> and hidden</span>.</p>\
         <div class=\"aside\"><p>Hidden by its parent.</p><h2>Kept heading</h2></div>\
         <p hidden=\"hidden\">Hidden by the attribute.</p>\
         <p style=\"display: none\">Hidden by its own style.</p>\
         <p>Seen<span class=\"veiled\"> unseen <b style=\"visibility: visible\">seen again</b></span>.</p>\
         <img class=\"note\" src=\"lighthouse.png\" alt=\"A hidden lighthouse\"/>\
         <img class=\"veiled\" src=\"lighthouse.png\" alt=\"A veiled lighthouse\"/>\
         <ul><li>Rope</li><li class=\"note\">Hidden item</li></ul>\
         <table><tr class=\"note\"><td>Hidden row</td></tr>\
         <tr><td>Gull</td><td class=\"note\">Hidden cell</td></tr></table>\
         <pre>shown<span class=\"note\"> hidden</span></pre>"
    ));
}

#[test]
fn an_element_that_starts_or_ends_a_page_leaves_a_page_break() {
    insta::assert_snapshot!(outline_of(
        "<p>End of part one.</p><h2 class=\"part\">Part Two</h2><p>It began.</p>\
         <div class=\"colophon\"><p>Printed on the island.</p></div><p>After.</p>\
         <p>A <span class=\"part\">span</span> breaks no page.</p>\
         <div style=\"break-before: page\"></div><p>Last.</p>"
    ));
}

#[test]
fn a_block_of_only_non_breaking_spaces_or_line_breaks_is_a_blank_line() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><p>&#160;</p><p>Socrates is a man.</p><p><br/></p>\
         <p>Socrates is mortal.</p><p> \u{a0} <span>\u{a0}</span></p><p>So it follows.</p>\
         <blockquote><p>Quoted.</p><p>&#160;</p><p>Quoted again.</p></blockquote>"
    ));
}

#[test]
fn a_line_break_with_no_text_before_it_on_its_line_is_a_blank_line() {
    insta::assert_snapshot!(outline_of(
        "<p>Between two blocks.</p><br/><p>A line,<br/>the next line.<br/> <br/>A line apart.<br/></p>\
         <p><br/>After its own blank line.</p>\
         <img src=\"lighthouse.png\" alt=\"A lighthouse\"/><br/><p>Under the picture.</p>"
    ));
}

#[test]
fn an_empty_block_is_a_blank_line_only_with_a_height_above_zero() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><div class=\"empty-line\"></div><p>Socrates is a man.</p>\
         <div></div><p></p><div class=\"anchor\"></div><div style=\"height: 50%\"> </div>\
         <p>Socrates is mortal.</p><div class=\"empty-line\"><p>Not empty.</p></div>"
    ));
}

#[test]
fn a_horizontal_rule_is_a_block_of_its_own() {
    assert_eq!(
        outline_of(
            "<p>The first scene.</p><hr/><p>The second scene.</p>\
             <blockquote><p>Quoted.</p><hr style=\"height: 2px\"/><p>Quoted again.</p></blockquote>"
        ),
        "paragraph Start: The first scene.\n\
         horizontal rule\n\
         paragraph Start: The second scene.\n\
         block quote\n  paragraph Start: Quoted.\n  horizontal rule\n  paragraph Start: Quoted again.\n"
    );
}

#[test]
fn a_horizontal_rule_that_is_not_displayed_shows_nothing_and_a_hidden_one_is_a_blank_line() {
    assert_eq!(
        outline_of("<p>One.</p><hr class=\"note\"/><p>Two.</p><hr class=\"veiled\"/><p>Three.</p>"),
        "paragraph Start: One.\n\
         paragraph Start: Two.\n\
         blank line\n\
         paragraph Start: Three.\n"
    );
}

#[test]
fn a_horizontal_rule_holds_no_characters_and_none_stays_in_a_table_cell() {
    assert_eq!(
        anchors_of("<p>One.</p><hr/><p id=\"after\">Two.</p>"),
        [("after".to_string(), 4)]
    );
    assert_eq!(
        outline_of("<table><tr><td><p>ab</p><hr/><p>cd</p></td></tr></table>"),
        "table\n  row [Start: ab cd]\n"
    );
}

#[test]
fn a_blank_line_holds_no_characters() {
    let chapter = chapter_of(
        "",
        "<p>One.</p><p>&#160;</p><br/><div class=\"empty-line\"></div><p id=\"two\">Two.</p>",
    );
    assert_eq!(
        chapter.anchors[0].characters_from_chapter_start,
        content::CharacterCount("One.".len())
    );
}

#[test]
fn a_rule_for_a_narrow_column_holds_only_in_a_narrow_column() {
    let body = "<p class=\"only-wide\">The long table.</p><p>The short table.</p>";
    assert_eq!(
        outline_in(WIDE_COLUMN, body),
        "paragraph Start: The long table.\nparagraph Start: The short table.\n"
    );
    assert_eq!(
        outline_in(NARROW_COLUMN, body),
        "paragraph Start: The short table.\n"
    );
}

fn links_of(body: &str) -> Vec<(String, LinkTarget)> {
    let mut links = Vec::new();
    for block in chapter_of("", body).blocks {
        let (Block::Paragraph(content::Paragraph { spans, .. })
        | Block::Heading(content::Heading { spans, .. })) = block
        else {
            continue;
        };
        links.extend(
            spans
                .into_iter()
                .filter_map(|span| Some((span.text, span.link?))),
        );
    }
    links
}

fn anchors_of(body: &str) -> Vec<(String, usize)> {
    chapter_of("", body)
        .anchors
        .into_iter()
        .map(|anchor| (anchor.name.0, anchor.characters_from_chapter_start.0))
        .collect()
}

#[test]
fn a_link_is_a_span_with_its_target() {
    assert_eq!(
        links_of(
            "<p>See <a href=\"https://example.org/tides\">the tides</a>, \
             <a href=\"#lamp\">the <i>lamp</i></a>, <a href=\"crossing.xhtml\">the crossing</a> \
             and <a href=\"lost.xhtml\">the lost chart</a>.</p>"
        ),
        [
            (
                "the tides".to_string(),
                LinkTarget::Web(WebAddress("https://example.org/tides".to_string()))
            ),
            (
                "the ".to_string(),
                LinkTarget::InBook {
                    chapter: ChapterIndex(0),
                    anchor: Some(AnchorName("lamp".to_string())),
                }
            ),
            (
                "lamp".to_string(),
                LinkTarget::InBook {
                    chapter: ChapterIndex(0),
                    anchor: Some(AnchorName("lamp".to_string())),
                }
            ),
            (
                "the crossing".to_string(),
                LinkTarget::InBook {
                    chapter: ChapterIndex(1),
                    anchor: None,
                }
            ),
            ("the lost chart".to_string(), LinkTarget::Missing),
        ]
    );
}

#[test]
fn an_a_element_with_no_href_is_no_link() {
    assert_eq!(
        links_of("<p>The <a id=\"quay\">quay</a> was empty.</p>"),
        []
    );
}

#[test]
fn an_anchor_is_the_count_of_characters_before_the_text_that_follows_it() {
    assert_eq!(
        anchors_of(
            "<h1 id=\"title\">Quay</h1><p>The <span id=\"lamp\">lamp</span> \
             <a name=\"old\"></a> burned.</p><p id=\"empty\"></p><p id=\"next\">Rain.</p>\
             <div id=\"end\"></div>"
        ),
        [
            ("title".to_string(), 0),
            ("lamp".to_string(), 8),
            ("old".to_string(), 13),
            ("empty".to_string(), 20),
            ("next".to_string(), 20),
            ("end".to_string(), 25),
        ]
    );
}

#[test]
fn an_anchor_counts_code_pictures_and_the_cells_of_a_table() {
    let body = "<pre>one\ntwo</pre><p id=\"after-code\">A</p>\
                <img src=\"lighthouse.png\" alt=\"\"/><p id=\"after-picture\">B</p>\
                <table><tr><td><p>ab</p><p>cd</p></td><td><b id=\"in-cell\">ef</b>gh</td></tr></table>\
                <p id=\"after-table\">C</p>";
    assert_eq!(
        anchors_of(body),
        [
            ("after-code".to_string(), 7),
            ("after-picture".to_string(), 9),
            ("in-cell".to_string(), 15),
            ("after-table".to_string(), 19),
        ]
    );
}
