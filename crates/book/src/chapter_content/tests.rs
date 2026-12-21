use content::{
    AnchorName, Block, Chapter, ChapterIndex, LanguageTag, LinkTarget, PictureFile, PictureHref,
    PictureSize, WebAddress,
};
use css::Stylesheet;

use super::{BookFiles, read_chapter};

struct TestFiles;

impl BookFiles for TestFiles {
    fn chapter_href(&self) -> &str {
        CHAPTER_HREF
    }

    fn stylesheet(&self, referrer_href: &str, url: &str) -> Option<Stylesheet> {
        let css_text = match (referrer_href, url) {
            (CHAPTER_HREF, "style.css") => STYLESHEET,
            (CHAPTER_HREF, "print.css") => STYLESHEET_FOR_PRINT,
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

const CHAPTER_HREF: &str = "chapter.xhtml";
const STYLESHEET: &str = "@import 'verse.css'; .ship { font-style: italic }
    .note, .aside > p { display: none } .veiled { visibility: hidden }
    .part { page-break-before: always } .colophon { page-break-after: always }
    .empty-line { height: 1em; margin: 0 } .anchor { height: 0 }
    @media (max-width: 600px) { .hidden-under-600 { display: none } }
    @media (max-width: 500px) { .hidden-under-500 { display: none } }";
const IMPORTED_STYLESHEET: &str = ".verse { text-align: center }";
const STYLESHEET_FOR_PRINT: &str = "p { font-weight: bold }";
fn chapter_of(html_attributes: &str, body: &str) -> Chapter {
    let markup = format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"{html_attributes}><head><title>Hidden</title>\
         <link rel=\"stylesheet\" href=\"style.css\"/>\
         <link rel=\"stylesheet\" href=\"print.css\" media=\"print\"/>\
         <link rel=\"alternate stylesheet\" href=\"print.css\"/></head>\
         <body>{body}</body></html>"
    );
    read_chapter(&markup, Some(LanguageTag("en".to_string())), &TestFiles)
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
    let line_of = |inlines: &[content::Inline]| -> String {
        inlines
            .iter()
            .map(|inline| match inline {
                content::Inline::Text(span) => span.text.clone(),
                content::Inline::Picture(picture) => format!(
                    "[picture {:?}]",
                    picture
                        .file
                        .as_ref()
                        .map_or(picture.description.as_deref(), |file| Some(
                            file.href.0.as_str()
                        ))
                ),
            })
            .collect()
    };
    for block in blocks {
        match block {
            Block::Heading(heading) => outline.push_str(&format!(
                "{indent}heading {:?} {:?}: {}\n",
                heading.level,
                heading.alignment,
                line_of(&heading.inlines)
            )),
            Block::Paragraph(paragraph) => outline.push_str(&format!(
                "{indent}paragraph {:?}: {}\n",
                paragraph.alignment,
                line_of(&paragraph.inlines)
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
fn italic_and_bold_come_from_tags_and_class() {
    insta::assert_snapshot!(content_of(
        "<p>The <span class=\"ship\">Arrow</span> was <em>very</em> <b>fast</b>.</p>"
    ));
}

#[test]
fn text_outside_any_paragraph_is_kept() {
    insta::assert_snapshot!(content_of("loose text<p>a paragraph</p>more loose text"));
}

#[test]
fn block_quote_keeps_blocks_inside() {
    insta::assert_snapshot!(outline_of(
        "<p>Before.</p><blockquote><p>First quoted.</p><p>Second quoted.</p></blockquote><p>After.</p>"
    ));
}

#[test]
fn lists_keep_kind_items_and_nesting() {
    insta::assert_snapshot!(outline_of(
        "<ul><li>Rope</li><li><p>Sail</p><ol><li>Main</li><li>Jib</li></ol></li></ul>\
         <ol><li>One</li>loose<li>Two</li></ol><li>No list</li>"
    ));
}

#[test]
fn centred_line_comes_from_stylesheet_and_tag() {
    insta::assert_snapshot!(outline_of(
        "<p class=\"verse\">O Captain!</p><div class=\"verse\"><h2>Part <em>Two</em></h2></div>\
         <center>* * *</center><p>Plain.</p>"
    ));
}

#[test]
fn chapter_language_goes_before_book_language() {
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
fn code_block_keeps_line_breaks_and_indent() {
    insta::assert_snapshot!(outline_of(
        "<p>Before.</p><pre>\n<code>fn main() {\n\t<b>run</b>();<br/>}\n</code></pre><p>After.</p><pre>  \n </pre>"
    ));
}

#[test]
fn table_keeps_rows_and_cell_text() {
    insta::assert_snapshot!(outline_of(
        "<table><caption>Ships</caption><thead><tr><th>Ship</th><th>Day</th></tr></thead>\
         <tbody><tr><td><p>The <em>Arrow</em></p><p>of the north</p></td><td class=\"verse\">Thursday</td></tr>\
         <tr><td><ul><li>Gull</li><li>Tern</li></ul></td><td></td></tr></tbody></table><p>After.</p>"
    ));
}

#[test]
fn picture_alone_on_its_line_is_block_with_file_and_description() {
    insta::assert_snapshot!(outline_of(
        "<p><img src=\"lighthouse.png\" alt=\"A  lighthouse\n at dusk\"/></p>\
         <div><svg><image xlink:href=\"lighthouse.png\"/></svg> <p>Caption.</p></div>\
         <p>&#160;<img src=\"missing.png\" alt=\"A harbour\"/><br/>Below the line.</p>\
         <img src=\"missing.png\" alt=\"\"/><img src=\"missing.png\"/>"
    ));
}

#[test]
fn picture_beside_words_or_another_picture_is_inline_picture() {
    insta::assert_snapshot!(outline_of(
        "<p>Before <img src=\"lighthouse.png\" alt=\"A lighthouse\"/>, after.</p>\
         <p>a<img src=\"lighthouse.png\"/>b</p>\
         <p><img src=\"lighthouse.png\"/> <img src=\"missing.png\" alt=\"A harbour\"/></p>\
         <h2><img src=\"lighthouse.png\"/> The Coast</h2>\
         <p><img src=\"lighthouse.png\"/><br/><img src=\"lighthouse.png\"/> and words</p>"
    ));
}

#[test]
fn anchor_beside_picture_alone_on_its_line_points_at_picture() {
    assert_eq!(
        anchors_of("<p>One.</p><p>&#160;<img id=\"lamp\" src=\"lighthouse.png\"/></p>"),
        [("lamp".to_string(), "One.".len())]
    );
    assert_eq!(
        anchors_of("<p>One <img id=\"lamp\" src=\"lighthouse.png\"/> two.</p>"),
        [("lamp".to_string(), "One ".len())]
    );
}

#[test]
fn text_hidden_by_stylesheet_is_left_out() {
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
fn element_that_starts_or_ends_page_leaves_page_break() {
    insta::assert_snapshot!(outline_of(
        "<p>End of part one.</p><h2 class=\"part\">Part Two</h2><p>It began.</p>\
         <div class=\"colophon\"><p>Printed on the island.</p></div><p>After.</p>\
         <p>A <span class=\"part\">span</span> breaks no page.</p>\
         <div style=\"break-before: page\"></div><p>Last.</p>"
    ));
}

#[test]
fn block_with_only_non_breaking_spaces_or_line_breaks_is_blank_line() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><p>&#160;</p><p>Socrates is a man.</p><p><br/></p>\
         <p>Socrates is mortal.</p><p> \u{a0} <span>\u{a0}</span></p><p>So it follows.</p>\
         <blockquote><p>Quoted.</p><p>&#160;</p><p>Quoted again.</p></blockquote>"
    ));
}

#[test]
fn line_break_with_no_text_before_it_on_its_line_is_blank_line() {
    insta::assert_snapshot!(outline_of(
        "<p>Between two blocks.</p><br/><p>A line,<br/>the next line.<br/> <br/>A line apart.<br/></p>\
         <p><br/>After its own blank line.</p>\
         <img src=\"lighthouse.png\" alt=\"A lighthouse\"/><br/><p>Under the picture.</p>"
    ));
}

#[test]
fn empty_block_is_blank_line_only_with_height_above_zero() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><div class=\"empty-line\"></div><p>Socrates is a man.</p>\
         <div></div><p></p><div class=\"anchor\"></div><div style=\"height: 50%\"> </div>\
         <p>Socrates is mortal.</p><div class=\"empty-line\"><p>Not empty.</p></div>"
    ));
}

#[test]
fn horizontal_rule_is_its_own_block() {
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
fn horizontal_rule_not_displayed_shows_nothing_and_hidden_one_is_blank_line() {
    assert_eq!(
        outline_of("<p>One.</p><hr class=\"note\"/><p>Two.</p><hr class=\"veiled\"/><p>Three.</p>"),
        "paragraph Start: One.\n\
         paragraph Start: Two.\n\
         blank line\n\
         paragraph Start: Three.\n"
    );
}

#[test]
fn horizontal_rule_holds_no_characters_and_none_stays_in_table_cell() {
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
fn blank_line_holds_no_characters() {
    let chapter = chapter_of(
        "",
        "<p>One.</p><p>&#160;</p><br/><div class=\"empty-line\"></div><p id=\"two\">Two.</p>",
    );
    assert_eq!(
        chapter.anchors[0].distance_from_chapter_start,
        content::CharacterCount("One.".len())
    );
}

#[test]
fn width_rule_under_600_pixels_holds_and_one_under_500_pixels_does_not() {
    let body = "<p class=\"hidden-under-600\">The long table.</p>\
                <p class=\"hidden-under-500\">The short table.</p>";
    assert_eq!(outline_of(body), "paragraph Start: The short table.\n");
}

fn links_of(body: &str) -> Vec<(String, LinkTarget)> {
    let mut links = Vec::new();
    for block in chapter_of("", body).blocks {
        let (Block::Paragraph(content::Paragraph { inlines, .. })
        | Block::Heading(content::Heading { inlines, .. })) = block
        else {
            continue;
        };
        links.extend(inlines.into_iter().filter_map(|inline| match inline {
            content::Inline::Text(span) => Some((span.text, span.link?)),
            content::Inline::Picture(_) => None,
        }));
    }
    links
}

fn anchors_of(body: &str) -> Vec<(String, usize)> {
    chapter_of("", body)
        .anchors
        .into_iter()
        .map(|anchor| (anchor.name.0, anchor.distance_from_chapter_start.0))
        .collect()
}

#[test]
fn link_is_span_with_its_target() {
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
fn link_element_with_no_href_is_no_link() {
    assert_eq!(
        links_of("<p>The <a id=\"quay\">quay</a> was empty.</p>"),
        []
    );
}

#[test]
fn anchor_counts_characters_before_text_that_follows_it() {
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
fn anchor_counts_code_pictures_and_table_cells() {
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
