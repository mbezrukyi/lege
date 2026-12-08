use content::{Block, Chapter, LanguageTag, PictureFile, PictureHref, PictureSize};

use super::{FilesOfBook, read_chapter};

struct TestFiles;

impl FilesOfBook for TestFiles {
    fn stylesheet(&self, href: &str) -> Option<String> {
        (href == "style.css").then(|| STYLESHEET.to_string())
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

const STYLESHEET: &str = ".ship { font-style: italic } .verse { text-align: center }";

fn chapter_of(html_attributes: &str, body: &str) -> Chapter {
    let markup = format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"{html_attributes}><head><title>Hidden</title>\
         <link rel=\"stylesheet\" href=\"style.css\"/></head><body>{body}</body></html>"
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
