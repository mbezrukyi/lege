use std::cell::RefCell;
use std::num::NonZeroUsize;

use content::{
    AnchorName, Block, BlockStyle, Border, BorderModel, Break, BreakInside, CellVerticalAlign,
    Chapter, ChapterIndex, CharacterCount, Clear, Decoration, DirectedRun, Font, FontHref,
    FontList, FontListIndex, FontWeight, Inline, Inside, LanguageTag, Length, LineHeight,
    LinkIndex, LinkTarget, Marker, PictureDisplay, PictureFile, PictureHref, PictureSize,
    PictureStyle, Pixels, RowGroup, RowSpan, Sides, Size, Table, TableCell, TextDirection,
    TextSide, TextSizes, Typeface, VerticalAlign, WebAddress,
};
use css::Stylesheet;
use css::cascade::DefaultStyle;
use css::stylesheet::Imports;

use super::{BookFiles, read_chapter};
use crate::tree::Tree;

mod decorated_runs;
mod floated_pictures;
mod floated_text;
mod fonts;
mod painted_pictures;
mod text_direction;

#[derive(Default)]
struct TestFiles {
    font_lists: RefCell<Vec<FontList>>,
}

impl Imports for TestFiles {
    fn stylesheet(&self, importer_href: &str, url: &str) -> Option<Stylesheet> {
        let css_text = match (importer_href, url) {
            (CHAPTER_HREF, "style.css") => STYLESHEET,
            (CHAPTER_HREF, "print.css") => STYLESHEET_FOR_PRINT,
            (CHAPTER_HREF, "lists.css") => STYLESHEET_WITH_LIST_PICTURE,
            ("style.css", "verse.css") => IMPORTED_STYLESHEET,
            _ => return None,
        };
        Some(Stylesheet {
            href: url.to_string(),
            css_text: css_text.to_string(),
            media: String::new(),
        })
    }
}

impl BookFiles for TestFiles {
    fn chapter_href(&self) -> &str {
        CHAPTER_HREF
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

    fn font(&self, referrer_href: &str, href: &str) -> Option<FontHref> {
        (referrer_href == CHAPTER_HREF && href == "gull.otf").then(|| FontHref(href.to_string()))
    }

    fn index_of_font_list(&self, font_list: FontList) -> Option<FontListIndex> {
        let mut font_lists = self.font_lists.borrow_mut();
        let index = u16::try_from(font_lists.len()).ok()?;
        font_lists.push(font_list);
        Some(FontListIndex(index))
    }

    fn picture(&self, referrer_href: &str, href: &str) -> Option<PictureFile> {
        let is_known = matches!(
            (referrer_href, href),
            (CHAPTER_HREF, "lighthouse.png") | ("lists.css", "lighthouse.png")
        );
        is_known.then(|| PictureFile {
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
const STYLESHEET_WITH_LIST_PICTURE: &str = ".beacon { list-style-image: url(lighthouse.png) }";
const STYLESHEET_FOR_PRINT: &str = "p { font-weight: bold }";
fn chapter_of(html_attributes: &str, body: &str) -> Chapter {
    chapter_with_files(&TestFiles::default(), html_attributes, body)
}

fn chapter_with_files(files: &TestFiles, html_attributes: &str, body: &str) -> Chapter {
    let markup = format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"{html_attributes}><head><title>Hidden</title>\
         <link rel=\"stylesheet\" href=\"style.css\"/>\
         <link rel=\"stylesheet\" href=\"print.css\" media=\"print\"/>\
         <link rel=\"stylesheet\" href=\"lists.css\"/>\
         <link rel=\"alternate stylesheet\" href=\"print.css\"/></head>\
         <body>{body}</body></html>"
    );
    read_chapter(
        &Tree::parse(&markup).unwrap(),
        Some(LanguageTag("en".to_string())),
        files,
        DefaultStyle::Html,
    )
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
    for block in blocks {
        let style = described(&block.style);
        match &block.inside {
            Inside::Blocks(blocks) => {
                outline.push_str(&format!("{indent}block{style}\n"));
                write_outline(blocks, depth + 1, outline);
            }
            Inside::Lines(inlines) => {
                outline.push_str(&format!("{indent}lines{style}: {}\n", line_of(inlines)));
            }
            Inside::ListItem(item) => {
                let marker = item
                    .outside_marker
                    .as_ref()
                    .map_or("none".to_string(), marker_of);
                outline.push_str(&format!("{indent}item «{marker}»{style}\n"));
                write_outline(&item.blocks, depth + 1, outline);
            }
            Inside::Table(table) => {
                outline.push_str(&format!("{indent}table{style}\n"));
                for row in table.rows() {
                    outline.push_str(&format!("{indent}  row\n"));
                    for cell in &row.cells {
                        outline.push_str(&format!("{indent}    cell\n"));
                        write_outline(&cell.blocks, depth + 3, outline);
                    }
                }
            }
            Inside::Picture(picture) => outline.push_str(&format!(
                "{indent}picture{style} {:?}, described as {:?}\n",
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

fn line_of(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(span) if span.font.typeface == Typeface::CODE => {
                format!("‹{}›", span.text)
            }
            Inline::Text(span) => span.text.clone(),
            Inline::Picture(picture) => match &picture.file {
                Some(file) => format!("[picture {:?}]", Some(file.href.0.as_str())),
                None => format!("[picture {:?}]", picture.description),
            },
            Inline::EmptyBlock(block) => format!(
                "[empty {:?}]",
                block.spaces.as_ref().map(|spaces| spaces.text.as_str())
            ),
            Inline::Floated(block) => {
                let mut outline = String::new();
                write_outline(std::slice::from_ref(block), 0, &mut outline);
                format!("[{}]", outline.trim_end().replace("\n", " / "))
            }
            Inline::LineBreak => "⏎".to_string(),
            Inline::Marker(marker) => format!("«{}»", marker_of(marker)),
            Inline::AddedText(span) => format!("⟨{}⟩", span.text),
            Inline::RunStart(run) => format!("⟦{}: ", run_of(*run)),
            Inline::RunEnd(_) => "⟧".to_string(),
        })
        .collect()
}

fn run_of(run: DirectedRun) -> String {
    match run {
        DirectedRun::Embedded(text_direction) => format!("embedded {}", arrow_of(text_direction)),
        DirectedRun::Isolated(text_direction) => format!("isolated {}", arrow_of(text_direction)),
        DirectedRun::IsolatedByFirstLetter => "isolated by first letter".to_string(),
        DirectedRun::Overridden(text_direction) => {
            format!("overridden {}", arrow_of(text_direction))
        }
    }
}

fn arrow_of(text_direction: TextDirection) -> &'static str {
    match text_direction {
        TextDirection::LeftToRight => "→",
        TextDirection::RightToLeft => "←",
    }
}

fn marker_of(marker: &Marker) -> String {
    match marker {
        Marker::Text(span) => {
            let bold = if span.font.weight == FontWeight::BOLD {
                ", bold"
            } else {
                ""
            };
            format!("{}{bold}", span.text)
        }
        Marker::Picture(file) => format!("picture {}", file.href.0),
    }
}

fn described(style: &BlockStyle) -> String {
    let default = BlockStyle::default();
    let mut parts = Vec::new();
    if style.margin != default.margin {
        parts.push(format!("margin {}", sides_of(style.margin, length_of)));
    }
    if style.padding != default.padding {
        parts.push(format!("padding {}", sides_of(style.padding, length_of)));
    }
    parts.extend(described_decoration(&style.decoration));
    if style.text_direction != default.text_direction {
        parts.push(arrow_of(style.text_direction).to_string());
    }
    if style.text_direction_source != default.text_direction_source {
        parts.push("direction by first letter".to_string());
    }
    if style.text_indent != default.text_indent {
        parts.push(format!("indent {}", length_of(style.text_indent)));
    }
    if style.alignment != default.alignment {
        parts.push(format!("{:?}", style.alignment));
    }
    if style.font.size != default.font.size {
        parts.push(format!("size {}", size_of(style.font.size)));
    }
    match style.line_height {
        LineHeight::Normal => {}
        LineHeight::Factor(factor) => parts.push(format!("line height {factor}")),
        LineHeight::Size(size) => parts.push(format!("line height {}", size_of(size))),
    }
    if style.width != default.width {
        parts.push(format!("width {}", length_of(style.width)));
    }
    if style.min_width != default.min_width {
        parts.push(format!("least width {}", length_of(style.min_width)));
    }
    if let Some(max_width) = style.max_width {
        parts.push(format!("largest width {}", length_of(max_width)));
    }
    if style.height != default.height {
        parts.push(format!("height {}", length_of(style.height)));
    }
    match style.floated_at {
        None => {}
        Some(TextSide::Left) => parts.push("floated at left".to_string()),
        Some(TextSide::Right) => parts.push("floated at right".to_string()),
    }
    if style.clear != Clear::None {
        parts.push(format!("clear {:?}", style.clear));
    }
    if style.white_space != default.white_space {
        parts.push(format!("white space {:?}", style.white_space));
    }
    match style.break_before {
        Break::Auto => {}
        Break::Avoid => parts.push("no page end before".to_string()),
        Break::Page => parts.push("page break before".to_string()),
    }
    match style.break_after {
        Break::Auto => {}
        Break::Avoid => parts.push("no page end after".to_string()),
        Break::Page => parts.push("page break after".to_string()),
    }
    if style.break_inside == BreakInside::Avoid {
        parts.push("no page end inside".to_string());
    }
    if style.least_lines != default.least_lines {
        parts.push(format!(
            "least lines {} and {}",
            style.least_lines.before_page_end, style.least_lines.after_page_end
        ));
    }
    in_parentheses(&parts)
}

fn described_decoration(decoration: &Decoration) -> Vec<String> {
    let mut parts = Vec::new();
    if decoration.border != Decoration::default().border {
        parts.push(format!("border {}", sides_of(decoration.border, border_of)));
    }
    if decoration.has_ground {
        parts.push("ground".to_string());
    }
    parts
}

fn in_parentheses(parts: &[String]) -> String {
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

fn sides_of<T: Copy + PartialEq>(sides: Sides<T>, text_of: fn(T) -> String) -> String {
    if sides == Sides::all(sides.top) {
        text_of(sides.top)
    } else {
        [sides.top, sides.right, sides.bottom, sides.left]
            .map(text_of)
            .join(" ")
    }
}

fn length_of(length: Length) -> String {
    match length {
        Length::Pixels(Pixels(0.0)) => "0".to_string(),
        Length::Pixels(pixels) => format!("{}px", pixels.0),
        Length::TextSizes(text_sizes) => format!("{}em", text_sizes.0),
        Length::Percent(share) => format!("{}%", share * 100.0),
        Length::Auto => "auto".to_string(),
    }
}

fn size_of(size: Size) -> String {
    length_of(Length::from(size))
}

fn border_of(border: Border) -> String {
    if border == Border::NONE {
        return "0".to_string();
    }
    let style = format!("{:?}", border.style).to_lowercase();
    format!("{} {style}", size_of(border.width))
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
fn items_count_from_start_value_and_reversed_in_list_type() {
    insta::assert_snapshot!(outline_of(
        "<ol type=\"a\"><li>Anchor</li><li>Buoy</li></ol>\
         <ol start=\"501\"><li>Bay</li><li value=\"9\">Cape</li><li>Dune</li></ol>\
         <ol reversed=\"reversed\"><li>Three</li><li>Two</li><li><ul><li>Inner</li></ul></li></ol>\
         <ol reversed=\"reversed\" start=\" +10x\"><li>Ten</li><li>Nine</li></ol>\
         <ol style=\"list-style-type: upper-roman\" start=\"3998\"><li>Late</li><li>Last</li><li>Past</li></ol>\
         <ol style=\"list-style-type: lower-alpha\" start=\"-1\"><li>Below</li><li>Zero</li><li>First</li></ol>\
         <ul style=\"list-style: none\"><li>Plain</li></ul>"
    ));
}

#[test]
fn every_element_shown_as_list_item_is_item_and_no_other() {
    insta::assert_snapshot!(outline_of(
        "<ul><li style=\"display: block\">Block</li><li>Kept</li>\
         <div style=\"display: list-item\">Division</div><li></li></ul>\
         <ol><li style=\"display: block\">Block</li><li>Counted</li></ol>\
         <ol><li style=\"font-weight: bold; font-style: italic\">Bold</li></ol>\
         <li>Alone</li>"
    ));
}

#[test]
fn item_starts_with_inside_marker() {
    insta::assert_snapshot!(outline_of(
        "<ol style=\"list-style-position: inside\"><li> Rope</li><li><p>Sail</p></li><li></li></ol>"
    ));
}

#[test]
fn picture_marker_shows_its_file_or_falls_back_to_its_type() {
    insta::assert_snapshot!(outline_of(
        "<ul class=\"beacon\"><li>From stylesheet</li></ul>\
         <ul style=\"list-style-image: url(lighthouse.png)\"><li>From style attribute</li></ul>\
         <ol style=\"list-style-image: url(missing.png)\"><li>Missing</li></ol>\
         <ol style=\"list-style: none url(missing.png)\"><li>Missing with no type</li></ol>"
    ));
}

#[test]
fn navigation_document_items_have_no_marker_unless_book_gives_one() {
    let markup = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><head>\
         <style>.numbered li { list-style-type: decimal }</style></head><body>\
         <nav><ol><li>Part</li></ol></nav><nav class=\"numbered\"><ol><li>Page</li></ol></nav>\
         <ol><li>Outside</li></ol></body></html>";
    let chapter = read_chapter(
        &Tree::parse(markup).unwrap(),
        None,
        &TestFiles::default(),
        DefaultStyle::NavigationDocument,
    );
    let mut outline = String::new();
    write_outline(&chapter.blocks, 0, &mut outline);
    insta::assert_snapshot!(outline);
}

#[test]
fn text_holds_no_markers() {
    let chapter = chapter_of(
        "",
        "<ol><li>Rope</li></ol><ol style=\"list-style-position: inside\"><li>Sail</li></ol>",
    );
    let texts: Vec<String> = chapter
        .block_texts()
        .iter()
        .map(|text| text.searched())
        .collect();
    assert_eq!(texts, ["Rope", "Sail"]);
    assert_eq!(chapter.length(), CharacterCount(8));
}

#[test]
fn centred_line_comes_from_stylesheet_and_not_from_center_tag() {
    insta::assert_snapshot!(outline_of(
        "<p class=\"verse\">O Captain!</p><div class=\"verse\"><h2>Part <em>Two</em></h2></div>\
         <center>* * *</center><p>Plain.</p>"
    ));
}

#[test]
fn block_takes_space_size_and_alignment_from_stylesheet() {
    insta::assert_snapshot!(outline_of(
        "<p style=\"margin: 2px 4px; padding: 1em 5%; text-indent: -1.5em\">Hanging.</p>\
         <p style=\"font-size: 12px; line-height: 2\">Small.</p>\
         <p style=\"font-size: 1.5em; line-height: 1.5em; text-align: justify\">Large.</p>\
         <div style=\"text-align: right; border-bottom: 2px solid\"><p>Right.</p>Loose.</div>"
    ));
}

#[test]
fn titles_take_html_sizes_and_space_with_no_style() {
    insta::assert_snapshot!(outline_of(
        "<h1>One</h1><h2>Two</h2><h3>Three</h3><h4>Four</h4><h5>Five</h5><h6>Six</h6>"
    ));
}

#[test]
fn html_and_body_space_does_not_count_but_their_indent_does() {
    let markup = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><head>\
         <style>html, body { margin: 3em; padding: 2em; text-indent: 1em }</style></head>\
         <body><p>Indented.</p></body></html>";
    let chapter = read_chapter(
        &Tree::parse(markup).unwrap(),
        None,
        &TestFiles::default(),
        DefaultStyle::Html,
    );
    let mut outline = String::new();
    write_outline(&chapter.blocks, 0, &mut outline);
    assert_eq!(
        outline,
        "lines (margin 1em 0 1em 0, indent 1em): Indented.\n"
    );
}

#[test]
fn lists_take_their_space_from_html_default_style() {
    insta::assert_snapshot!(outline_of(
        "<ul><li>Rope</li><li>Sail<ul><li>Main</li></ul></li></ul><ol style=\"padding: 0\"><li>One</li></ol>"
    ));
}

#[test]
fn chapter_keeps_no_spare_room_for_blocks_and_lines() {
    let chapter = chapter_of("", "<div><p>Gulls <i>cry</i> loudly</p></div>");
    let mut blocks = &chapter.blocks;
    loop {
        assert_eq!(blocks.capacity(), blocks.len());
        match &blocks[0].inside {
            Inside::Blocks(inner) => blocks = inner,
            Inside::Lines(inlines) => {
                return assert_eq!(inlines.capacity(), inlines.len());
            }
            _ => panic!("the chapter holds more than blocks and lines"),
        }
    }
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
fn pre_keeps_line_breaks_and_indent_in_code_font() {
    insta::assert_snapshot!(outline_of(
        "<p>Before.</p><pre>\n<code>fn main() {\n\t<b>run</b>();<br/>}\n</code></pre><p>After.</p><pre>  \n </pre>"
    ));
}

#[test]
fn table_keeps_rows_and_blocks_in_each_cell() {
    insta::assert_snapshot!(outline_of(
        "<table><caption>Ships</caption><thead><tr><th>Ship</th><th>Day</th></tr></thead>\
         <tbody><tr><td><p>The <em>Arrow</em></p><p>of the north</p></td><td class=\"verse\">Thursday</td></tr>\
         <tr><td><ul><li>Gull</li><li>Tern</li></ul></td><td></td></tr></tbody></table><p>After.</p>"
    ));
}

fn table_in(body: &str) -> (BlockStyle, Table) {
    chapter_of("", body)
        .blocks
        .into_iter()
        .find_map(|block| match block.inside {
            Inside::Table(table) => Some((block.style, table)),
            Inside::Blocks(_) | Inside::Lines(_) | Inside::ListItem(_) | Inside::Picture(_) => None,
        })
        .unwrap()
}

fn named_row_groups_of(table: &Table) -> impl Iterator<Item = (&'static str, &RowGroup)> {
    (table.head.iter().map(|group| ("head", group)))
        .chain(table.bodies.iter().map(|group| ("rows", group)))
        .chain(table.foot.iter().map(|group| ("foot", group)))
}

fn rows_shown_by(body: &str) -> Vec<String> {
    let text_of = |cell: &TableCell| {
        let mut outline = String::new();
        write_outline(&cell.blocks, 0, &mut outline);
        let texts: Vec<&str> = outline
            .lines()
            .filter_map(|line| Some(line.split_once(": ")?.1))
            .collect();
        texts.join(" ")
    };
    let (_, table) = table_in(body);
    named_row_groups_of(&table)
        .map(|(name, group)| {
            let cells = group.rows.iter().flat_map(|row| &row.cells);
            let texts: Vec<String> = cells.map(text_of).collect();
            format!("{name}: {}", texts.join(", "))
        })
        .collect()
}

fn table_parts_of(body: &str) -> String {
    let (style, table) = table_in(body);
    let border_model = match table.border_model {
        BorderModel::Collapsing => "collapsing".to_string(),
        BorderModel::Separated {
            space_between_columns,
            space_between_rows,
        } => format!(
            "separated by {} {}",
            size_of(space_between_columns),
            size_of(space_between_rows)
        ),
    };
    let decorated = |decoration: &Decoration| in_parentheses(&described_decoration(decoration));
    let mut parts = format!("table {border_model}{}\n", described(&style));
    for group in &table.column_groups {
        parts += &format!("  columns{}\n", decorated(&group.decoration));
        for column in &group.columns {
            parts += &format!("    column{}\n", decorated(column));
        }
    }
    for (name, group) in named_row_groups_of(&table) {
        parts += &format!("  {name}{}\n", decorated(&group.decoration));
        for row in &group.rows {
            parts += &format!("    row{}\n", decorated(&row.decoration));
            for cell in &row.cells {
                let mut cell_parts = vec![format!("padding {}", sides_of(cell.padding, length_of))];
                cell_parts.extend(described_decoration(&cell.decoration));
                parts += &format!("      cell{}\n", in_parentheses(&cell_parts));
            }
        }
    }
    parts
}

#[test]
fn unstyled_table_has_html_space_and_no_borders_or_grounds() {
    assert_eq!(
        table_parts_of("<table><tr><td>Gull</td></tr></table>"),
        "table separated by 2px 2px\n  \
           rows\n    \
             row\n      \
               cell (padding 1px)\n"
    );
}

#[test]
fn table_and_its_parts_keep_borders_space_and_ground_that_book_gives() {
    assert_eq!(
        table_parts_of(
            "<style>table { border: 2px solid; border-spacing: 0.5em 0; padding: 3px }\
             thead { background-color: #bbb } th { border-bottom: 1px dotted black }\
             .stripe { background: gainsboro } .stripe td { padding: 0 1em }</style>\
             <table><thead><tr><th>Ship</th></tr></thead>\
             <tbody><tr class=\"stripe\"><td>Gull</td></tr></tbody></table>"
        ),
        "table separated by 0.5em 0 (padding 3px, border 2px solid)\n  \
           head (ground)\n    \
             row\n      \
               cell (padding 1px, border 0 0 1px dotted 0)\n  \
           rows\n    \
             row (ground)\n      \
               cell (padding 0 1em 0 1em)\n"
    );
}

#[test]
fn table_attributes_give_borders_and_space_to_table_parts() {
    assert_eq!(
        table_parts_of(
            "<table rules=\"groups\" frame=\"hsides\" border=\"1\" cellpadding=\"0\">\
             <colgroup><col/><col/></colgroup><colgroup span=\"2\"/>\
             <thead><tr><th>Ship</th></tr></thead></table>"
        ),
        "table collapsing (border 1px outset 0 hidden 1px outset 0 hidden)\n  \
           columns (border 0 1px solid 0 1px solid)\n    \
             column\n    \
             column\n  \
           columns (border 0 1px solid 0 1px solid)\n    \
             column\n    \
             column\n  \
           head (border 1px solid 0 1px solid 0)\n    \
             row\n      \
               cell (padding 0)\n"
    );
}

#[test]
fn rows_and_columns_outside_any_group_stand_in_group_with_no_look() {
    assert_eq!(
        table_parts_of(
            "<table><col style=\"background: red\"/><col span=\"2\"/>\
             <colgroup style=\"background: red\"/>\
             <tr><td>Gull</td></tr><tr><td>Tern</td></tr>\
             <tbody style=\"background: red\"><tr><td>Auk</td></tr></tbody>\
             <tfoot></tfoot><tr><td>Skua</td></tr></table>"
        ),
        "table separated by 2px 2px\n  \
           columns\n    \
             column (ground)\n    \
             column\n    \
             column\n  \
           columns (ground)\n    \
             column\n  \
           rows\n    \
             row\n      \
               cell (padding 1px)\n    \
             row\n      \
               cell (padding 1px)\n  \
           rows (ground)\n    \
             row\n      \
               cell (padding 1px)\n  \
           rows\n    \
             row\n      \
               cell (padding 1px)\n"
    );
}

#[test]
fn table_head_and_foot_show_around_its_bodies_wherever_book_writes_them() {
    assert_eq!(
        rows_shown_by(
            "<table><tfoot><tr><td>Sum</td></tr></tfoot><tbody><tr><td>Gull</td></tr></tbody>\
             <thead><tr><td>Ship</td></tr><tr><td>Name</td></tr></thead><tr><td>Tern</td></tr>\
             </table>"
        ),
        ["head: Ship, Name", "rows: Gull", "rows: Tern", "foot: Sum"]
    );
}

#[test]
fn first_element_shown_as_header_group_is_head_and_first_as_footer_group_is_foot() {
    let cases: [(&str, &str, &[&str]); 9] = [
        (
            "",
            "<tr><th>Ship</th></tr><tr><td>Gull</td></tr>",
            &["rows: Ship, Gull"],
        ),
        (
            "thead { display: table-row-group }",
            "<thead><tr><td>Ship</td></tr></thead><tbody><tr><td>Gull</td></tr></tbody>",
            &["rows: Ship", "rows: Gull"],
        ),
        (
            ".top { display: table-header-group } .sum { display: table-footer-group }",
            "<tbody class=\"sum\"><tr><td>Sum</td></tr></tbody>\
             <tbody class=\"top\"><tr><td>Ship</td></tr></tbody><tbody><tr><td>Gull</td></tr></tbody>",
            &["head: Ship", "rows: Gull", "foot: Sum"],
        ),
        (
            "",
            "<thead><tr><td>Ship</td></tr></thead><tbody><tr><td>Gull</td></tr></tbody>\
             <thead><tr><td>Boat</td></tr></thead><tbody><tr><td>Tern</td></tr></tbody>",
            &["head: Ship", "rows: Gull", "rows: Boat", "rows: Tern"],
        ),
        (
            "",
            "<thead></thead><tbody><tr><td>Gull</td></tr></tbody><thead><tr><td>Ship</td></tr></thead>",
            &["rows: Gull", "rows: Ship"],
        ),
        (
            ".gone { display: none }",
            "<thead class=\"gone\"><tr><td>Boat</td></tr></thead>\
             <thead><tr><td>Ship</td></tr></thead>",
            &["head: Ship"],
        ),
        (
            ".top { display: table-header-group }",
            "<tr><td>Gull</td></tr><tr class=\"top\"><td>Ship</td></tr><tr><td>Tern</td></tr>",
            &["head: Ship", "rows: Gull", "rows: Tern"],
        ),
        (
            ".top { display: table-header-group }",
            "<tbody><tr><td>Gull</td></tr><tr class=\"top\"><td>Ship</td></tr></tbody>",
            &["rows: Gull, Ship"],
        ),
        (
            "",
            "<tbody><tr><td>Gull</td></tr></tbody><tfoot><tr><td>Sum</td></tr></tfoot>\
             <tfoot><tr><td>Mean</td></tr></tfoot>",
            &["rows: Gull", "rows: Mean", "foot: Sum"],
        ),
    ];
    for (css_text, rows, shown) in cases {
        assert_eq!(
            rows_shown_by(&format!("<style>{css_text}</style><table>{rows}</table>")),
            shown,
            "{css_text} {rows}"
        );
    }
}

#[test]
fn row_shown_as_header_group_keeps_its_own_ground() {
    assert_eq!(
        table_parts_of(
            "<table><tr style=\"display: table-header-group; background: red\"><td>Ship</td></tr>\
             <tr><td>Gull</td></tr></table>"
        ),
        "table separated by 2px 2px\n  \
           head\n    \
             row (ground)\n      \
               cell (padding 1px)\n  \
           rows\n    \
             row\n      \
               cell (padding 1px)\n"
    );
}

#[test]
fn hidden_table_part_shows_no_border_and_no_ground() {
    assert_eq!(
        table_parts_of(
            "<style>tr, td { border: 1px solid; background: red }</style>\
             <table><tr class=\"veiled\"><td>Gull</td><td style=\"visibility: visible\">Tern</td></tr>\
             </table>"
        ),
        "table separated by 2px 2px\n  \
           rows\n    \
             row\n      \
               cell (padding 1px)\n      \
               cell (padding 1px, border 1px solid, ground)\n"
    );
}

#[test]
fn cell_spans_rows_and_columns_that_its_attributes_ask_for() {
    let spans_with = |attribute: &str, value: &str| {
        let (_, table) = table_in(&format!(
            "<table><tr><td {attribute}=\"{value}\">Gull</td></tr></table>"
        ));
        let cell = table.cells().next().unwrap();
        (cell.column_span.0.get(), cell.row_span)
    };
    let rows = |count: usize| RowSpan::Rows(NonZeroUsize::new(count).unwrap());
    for (value, column_count, row_span) in [
        ("1", 1, rows(1)),
        ("3", 3, rows(3)),
        (" +2 rows", 2, rows(2)),
        ("0", 1, RowSpan::ToGroupEnd),
        ("-2", 1, rows(1)),
        ("two", 1, rows(1)),
        ("", 1, rows(1)),
        ("1001", 1000, rows(1001)),
        ("70000", 1000, rows(65534)),
    ] {
        assert_eq!(
            spans_with("colspan", value),
            (column_count, rows(1)),
            "colspan {value}"
        );
        assert_eq!(
            spans_with("rowspan", value),
            (1, row_span),
            "rowspan {value}"
        );
    }
}

#[test]
fn row_with_no_cells_stays_since_cells_from_above_span_it() {
    let row_lengths_of = |body: &str| -> Vec<usize> {
        let (_, table) = table_in(body);
        table.rows().map(|row| row.cells.len()).collect()
    };
    assert_eq!(
        row_lengths_of(
            "<table><tr><td rowspan=\"2\">Gull</td><td>Tern</td></tr><tr></tr>\
             <tr style=\"display: none\"><td>Auk</td></tr>\
             <tr><td>Skua</td></tr></table>"
        ),
        [2, 0, 1]
    );
    assert!(
        chapter_of("", "<table><tr></tr><tr></tr></table>")
            .blocks
            .is_empty()
    );
}

fn cell_vertical_aligns_of(body: &str) -> Vec<CellVerticalAlign> {
    let (_, table) = table_in(body);
    table.cells().map(|cell| cell.vertical_align).collect()
}

#[test]
fn cell_takes_its_place_in_row_from_book_and_every_value_not_for_cells_means_baseline() {
    let values = [
        ("top", CellVerticalAlign::Top),
        ("middle", CellVerticalAlign::Middle),
        ("bottom", CellVerticalAlign::Bottom),
        ("baseline", CellVerticalAlign::Baseline),
        ("sub", CellVerticalAlign::Baseline),
        ("super", CellVerticalAlign::Baseline),
        ("text-top", CellVerticalAlign::Baseline),
        ("text-bottom", CellVerticalAlign::Baseline),
        ("0.5em", CellVerticalAlign::Baseline),
        ("50%", CellVerticalAlign::Baseline),
    ];
    for (value, expected) in values {
        assert_eq!(
            cell_vertical_aligns_of(&format!(
                "<table><tr style=\"vertical-align: {value}\"><td>Gull</td></tr>\
                 <tr><th style=\"vertical-align: {value}\">Tern</th><td>Auk</td></tr></table>"
            )),
            [expected, expected, CellVerticalAlign::Middle],
            "{value}"
        );
    }
}

#[test]
fn valign_on_cell_or_its_row_counts_until_stylesheet_says_otherwise() {
    assert_eq!(
        cell_vertical_aligns_of(
            "<table><tr valign=\"top\"><td>Gull</td><td valign=\"BOTTOM\">Tern</td>\
             <td valign=\"baseline\">Auk</td>\
             <td valign=\"bottom\" style=\"vertical-align: middle\">Skua</td>\
             <td valign=\"sideways\">Fulmar</td></tr></table>"
        ),
        [
            CellVerticalAlign::Top,
            CellVerticalAlign::Bottom,
            CellVerticalAlign::Baseline,
            CellVerticalAlign::Middle,
            CellVerticalAlign::Top,
        ]
    );
}

#[test]
fn picture_in_table_cell_stays_as_anywhere_else() {
    insta::assert_snapshot!(outline_of(
        "<table><tr><td><img src=\"lighthouse.png\"/></td>\
         <td>Fog <img src=\"lighthouse.png\"/><br/>Gale<hr/></td></tr>\
         <tr><td><figure><img style=\"display: block\" src=\"lighthouse.png\"/>\
         <figcaption>The lamp.</figcaption></figure></td>\
         <td><table><tr><td>Rope</td></tr></table></td></tr></table>"
    ));
}

#[test]
fn picture_alone_in_paragraph_stands_in_its_line_and_one_with_display_block_is_block() {
    insta::assert_snapshot!(outline_of(
        "<p><img src=\"lighthouse.png\" alt=\"A  lighthouse\n at dusk\"/></p>\
         <div><svg><image xlink:href=\"lighthouse.png\"/></svg> <p>Caption.</p></div>\
         <p>&#160;<img src=\"missing.png\" alt=\"A harbour\"/><br/>Below the line.</p>\
         <img src=\"missing.png\" alt=\"\"/><img src=\"missing.png\"/>\
         <img style=\"display: block\" src=\"lighthouse.png\" alt=\"A lighthouse\"/>\
         <p><img style=\"display: block; margin: auto\" src=\"lighthouse.png\"/></p>"
    ));
}

#[test]
fn missing_picture_keeps_empty_description_apart_from_none_at_all() {
    insta::assert_snapshot!(outline_of(
        "<p>a<img src=\"missing.png\" alt=\" \"/>b<img src=\"missing.png\"/>c\
         <img src=\"missing.png\" alt=\"A  harbour\"/></p>"
    ));
}

#[test]
fn picture_takes_display_inline_block_from_its_book() {
    let displays: Vec<PictureDisplay> = picture_styles_of(
        "<p><img src=\"lighthouse.png\" style=\"display: inline-block\"/>\
         <img src=\"missing.png\" style=\"display: inline flow-root\"/>\
         <img src=\"lighthouse.png\"/></p><img src=\"lighthouse.png\" style=\"display: block\"/>",
    )
    .iter()
    .map(|style| style.display)
    .collect();
    assert_eq!(
        displays,
        [
            PictureDisplay::InlineBlock,
            PictureDisplay::InlineBlock,
            PictureDisplay::Inline,
            PictureDisplay::Block,
        ]
    );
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
fn anchor_on_picture_counts_characters_before_it() {
    assert_eq!(
        anchors_of("<p>One.</p><p>&#160;<img id=\"lamp\" src=\"lighthouse.png\"/></p>"),
        [("lamp".to_string(), "One. ".chars().count())]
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
fn element_that_starts_or_ends_page_breaks_page_before_or_after_it() {
    insta::assert_snapshot!(outline_of(
        "<p>End of part one.</p><h2 class=\"part\">Part Two</h2><p>It began.</p>\
         <div class=\"colophon\"><p>Printed on the island.</p></div><p>After.</p>\
         <p>A <span class=\"part\">span</span> breaks no page.</p>\
         <div style=\"break-before: page\"></div><p>Last.</p>"
    ));
}

#[test]
fn block_and_table_parts_take_page_ends_that_book_avoids_and_least_lines() {
    let outline = outline_of(
        "<div style=\"orphans: 3; widows: 4; break-inside: avoid\">\
         <h2 style=\"break-after: avoid; break-before: avoid\">Title</h2><p>Text.</p></div>",
    );
    assert_eq!(outline.matches("no page end inside").count(), 1);
    assert_eq!(outline.matches("no page end before").count(), 1);
    assert_eq!(outline.matches("no page end after").count(), 1);
    assert_eq!(outline.matches("least lines 3 and 4").count(), 3);
    let (style, table) = table_in(
        "<table style=\"page-break-inside: avoid\"><tr style=\"break-inside: avoid\">\
         <td style=\"break-inside: avoid\">a</td><td>b</td></tr><tr><td>c</td></tr></table>",
    );
    assert_eq!(style.break_inside, BreakInside::Avoid);
    let rows = &table.bodies[0].rows;
    let (auto, avoid) = (BreakInside::Auto, BreakInside::Avoid);
    assert_eq!([rows[0].break_inside, rows[1].break_inside], [avoid, auto]);
    let cells = [&rows[0].cells[0], &rows[0].cells[1]];
    assert_eq!(cells.map(|cell| cell.break_inside), [avoid, auto]);
}

#[test]
fn block_with_only_non_breaking_spaces_or_line_break_keeps_them() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><p>&#160;</p><p>Socrates is a man.</p><p><br/></p>\
         <p>Socrates is mortal.</p><p> \u{a0} <span>\u{a0}</span></p><p>So it follows.</p>\
         <blockquote><p>Quoted.</p><p>&#160;</p><p>Quoted again.</p></blockquote>"
    ));
}

#[test]
fn line_break_stays_where_it_stands() {
    insta::assert_snapshot!(outline_of(
        "<p>Between two blocks.</p><br/><p>A line,<br/>the next line.<br/> <br/>A line apart.<br/></p>\
         <p><br/>After its own blank line.</p>\
         <img src=\"lighthouse.png\" alt=\"A lighthouse\"/><br/><p>Under the picture.</p>"
    ));
}

#[test]
fn empty_block_keeps_its_height_and_space() {
    insta::assert_snapshot!(outline_of(
        "<p>All men are mortal.</p><div class=\"empty-line\"></div><p>Socrates is a man.</p>\
         <div></div><p></p><div class=\"anchor\"></div><div style=\"height: 50%\"> </div>\
         <p>Socrates is mortal.</p><div class=\"empty-line\"><p>Not empty.</p></div>"
    ));
}

#[test]
fn horizontal_rule_is_empty_block_with_border() {
    assert_eq!(
        outline_of(
            "<p>The first scene.</p><hr/><p>The second scene.</p>\
             <blockquote><p>Quoted.</p><hr style=\"height: 2px\"/><p>Quoted again.</p></blockquote>"
        ),
        "lines (margin 1em 0 1em 0): The first scene.\n\
         block (margin 0.5em auto 0.5em auto, border 1px inset)\n\
         lines (margin 1em 0 1em 0): The second scene.\n\
         block (margin 1em 40px 1em 40px)\n  \
           lines (margin 1em 0 1em 0): Quoted.\n  \
           block (margin 0.5em auto 0.5em auto, border 1px inset, height 2px)\n  \
           lines (margin 1em 0 1em 0): Quoted again.\n"
    );
}

#[test]
fn horizontal_rule_not_displayed_shows_nothing_and_hidden_one_keeps_its_space() {
    assert_eq!(
        outline_of("<p>One.</p><hr class=\"note\"/><p>Two.</p><hr class=\"veiled\"/><p>Three.</p>"),
        "lines (margin 1em 0 1em 0): One.\n\
         lines (margin 1em 0 1em 0): Two.\n\
         block (margin 0.5em auto 0.5em auto)\n\
         lines (margin 1em 0 1em 0): Three.\n"
    );
}

#[test]
fn horizontal_rule_holds_no_characters() {
    assert_eq!(
        anchors_of("<p>One.</p><hr/><p id=\"after\">Two.</p>"),
        [("after".to_string(), 4)]
    );
}

#[test]
fn line_break_and_empty_block_hold_no_characters() {
    let chapter = chapter_of(
        "",
        "<p>One.</p><p><br/></p><br/><div class=\"empty-line\"></div><p id=\"two\">Two.</p>",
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
    assert_eq!(
        outline_of(body),
        "lines (margin 1em 0 1em 0): The short table.\n"
    );
}

fn links_of(body: &str) -> Vec<(String, LinkTarget)> {
    let chapter = chapter_of("", body);
    let mut links = Vec::new();
    for block in chapter.blocks {
        let Inside::Lines(inlines) = block.inside else {
            continue;
        };
        links.extend(inlines.into_iter().filter_map(|inline| match inline {
            Inline::Text(span) => Some((span.text, chapter.links.get(span.link?.0)?.clone())),
            _ => None,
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
fn names_in_capitals_mean_nothing_and_words_inside_them_show() {
    let body = "<P>One</P><H2>Two</H2><p><A href=\"crossing.xhtml\">three</A> \
         <IMG src=\"lighthouse.png\" alt=\"lamp\"/><img SRC=\"lighthouse.png\" alt=\"lamp\"/>four</p>";
    assert_eq!(
        outline_of(body),
        "lines: OneTwo\nlines (margin 1em 0 1em 0): three [picture Words(\"lamp\")]four\n"
    );
    assert_eq!(links_of(body), []);
}

#[test]
fn touching_text_and_picture_links_with_one_target_each_name_their_own_link() {
    let chapter = chapter_of(
        "",
        "<p><a href=\"crossing.xhtml\">the crossing</a><a href=\"crossing.xhtml\">\
         <img src=\"lighthouse.png\" alt=\"lamp\"/></a></p>",
    );
    let crossing = LinkTarget::InBook {
        chapter: ChapterIndex(1),
        anchor: None,
    };
    assert_eq!(chapter.links, [crossing.clone(), crossing]);
    let Inside::Lines(inlines) = &chapter.blocks[0].inside else {
        panic!("the paragraph holds no lines");
    };
    let links: Vec<Option<LinkIndex>> = inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(span) => span.link,
            Inline::Picture(picture) => picture.link,
            _ => None,
        })
        .collect();
    assert_eq!(links, [Some(LinkIndex(0)), Some(LinkIndex(1))]);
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
            ("in-cell".to_string(), 14),
            ("after-table".to_string(), 18),
        ]
    );
}

#[test]
fn table_and_its_rows_and_cells_can_be_anchors() {
    let named = |anchors: &[(&str, usize)]| -> Vec<(String, usize)> {
        anchors
            .iter()
            .map(|(name, characters)| (name.to_string(), *characters))
            .collect()
    };
    assert_eq!(
        anchors_of(
            "<p>Ships</p><table id=\"ships\"><thead id=\"names\"><tr><th>Ship</th></tr></thead>\
             <tbody id=\"north\"><tr id=\"arrow\"><td id=\"name\">Arrow</td>\
             <td id=\"day\"><p id=\"friday\">Friday</p></td></tr></tbody></table>"
        ),
        named(&[
            ("ships", 5),
            ("names", 5),
            ("north", 9),
            ("arrow", 9),
            ("name", 9),
            ("day", 14),
            ("friday", 14),
        ])
    );
}

#[test]
fn anchor_counts_characters_in_order_in_which_table_shows_its_rows() {
    let anchors = anchors_of(
        "<p>Ships</p><table id=\"ships\">\
         <tfoot id=\"sums\"><tr><td id=\"sum\">Sum</td><td id=\"empty\"></td></tr></tfoot>\
         <tbody id=\"north\"><tr><td>Gull</td></tr><tr><td>Auk \
         <table><tfoot><tr><td id=\"egg\">Egg</td></tr></tfoot><tr><td id=\"nest\">Nest</td></tr>\
         </table></td></tr></tbody>\
         <thead><tr><td>Ship</td><td id=\"day\">Day</td></tr></thead>\
         <caption id=\"fleet\">Fleet</caption></table><p id=\"after\">After</p>",
    );
    let text = "ShipsFleetShipDayGullAukNestEggSumAfter";
    let starts_of = |name: &str| {
        let (_, distance) = anchors.iter().find(|(anchor, _)| anchor == name).unwrap();
        &text[*distance..]
    };
    for (name, start) in [
        ("ships", "Fleet"),
        ("fleet", "Fleet"),
        ("day", "Day"),
        ("north", "Gull"),
        ("nest", "Nest"),
        ("egg", "Egg"),
        ("sums", "Sum"),
        ("sum", "Sum"),
        ("empty", "After"),
        ("after", "After"),
    ] {
        assert!(
            starts_of(name).starts_with(start),
            "{name}: {}",
            starts_of(name)
        );
    }
}

#[test]
fn space_after_caption_in_line_counts_for_no_anchor() {
    assert_eq!(
        anchors_of(
            "<table><caption style=\"display: inline\">Fleet </caption>\
             <tr><td id=\"gull\">Gull</td></tr></table>"
        ),
        [("gull".to_string(), 5)]
    );
}

fn picture_styles_of(body: &str) -> Vec<PictureStyle> {
    fn add_styles(blocks: &[Block], styles: &mut Vec<PictureStyle>) {
        for block in blocks {
            match &block.inside {
                Inside::Blocks(blocks) => add_styles(blocks, styles),
                Inside::ListItem(item) => add_styles(&item.blocks, styles),
                Inside::Lines(inlines) => {
                    styles.extend(inlines.iter().filter_map(|inline| match inline {
                        Inline::Picture(picture) => Some(picture.style),
                        _ => None,
                    }));
                }
                Inside::Picture(picture) => styles.push(picture.style),
                Inside::Table(table) => {
                    for cell in table.rows().flat_map(|row| &row.cells) {
                        add_styles(&cell.blocks, styles);
                    }
                }
            }
        }
    }
    let mut styles = Vec::new();
    add_styles(&chapter_of("", body).blocks, &mut styles);
    styles
}

#[test]
fn picture_takes_its_size_limits_and_place_in_line_from_its_book() {
    let styles = picture_styles_of(
        "<h1>Lamp <img src=\"lighthouse.png\" alt=\"\" style=\"width: 2em; max-width: 50%; \
         min-height: 10%; max-height: 50%; vertical-align: -0.25em\"/></h1>\
         <p><img src=\"lighthouse.png\" alt=\"\" width=\"120\" height=\"50%\"/></p>",
    );
    let in_title = PictureStyle {
        width: Length::TextSizes(TextSizes(4.0)),
        max_width: Some(Length::Percent(0.5)),
        vertical_align: VerticalAlign::Raised(Length::TextSizes(TextSizes(-0.5))),
        font: Font {
            size: Size::TextSizes(TextSizes(2.0)),
            weight: FontWeight::BOLD,
            ..Font::default()
        },
        ..PictureStyle::default()
    };
    let with_html_size = PictureStyle {
        width: Length::Pixels(Pixels(120.0)),
        ..PictureStyle::default()
    };
    assert_eq!(styles, [in_title, with_html_size]);
}

#[test]
fn block_picture_keeps_its_size_in_picture_and_block_around_keeps_its_width() {
    let chapter = chapter_of(
        "",
        "<div style=\"width: 60%\"><img src=\"lighthouse.png\" alt=\"\" \
         style=\"display: block; width: 50%; height: 80px\"/></div>",
    );
    let [around] = chapter.blocks.as_slice() else {
        panic!("the chapter holds no one block");
    };
    assert_eq!(around.style.width, Length::Percent(0.6));
    let Inside::Blocks(inner) = &around.inside else {
        panic!("the block holds no blocks");
    };
    let [
        Block {
            style,
            inside: Inside::Picture(picture),
        },
    ] = inner.as_slice()
    else {
        panic!("the block holds no one block picture");
    };
    assert_eq!((style.width, style.height), (Length::Auto, Length::Auto));
    assert_eq!(
        (picture.style.width, picture.style.height),
        (Length::Percent(0.5), Length::Pixels(Pixels(80.0)))
    );
}

fn inline_block(width: &str, inside: &str) -> String {
    format!("<div style=\"display: inline-block; width: {width}\">{inside}</div>")
}

#[test]
fn picture_percent_counts_from_inline_block_around_it() {
    let picture = "<i><img src=\"lighthouse.png\" style=\"width: 50%\"/></i>";
    let width_in = |body: String| picture_styles_of(&body)[0].width;
    assert_eq!(
        width_in(inline_block("28px", picture)),
        Length::Pixels(Pixels(14.0))
    );
    assert_eq!(
        width_in(inline_block("4em", picture)),
        Length::TextSizes(TextSizes(2.0))
    );
    assert_eq!(
        width_in(inline_block("50%", picture)),
        Length::Percent(0.25)
    );
    assert_eq!(
        width_in(inline_block("80px", &inline_block("50%", picture))),
        Length::Pixels(Pixels(20.0))
    );
    assert_eq!(
        width_in(inline_block("80px", &inline_block("auto", picture))),
        Length::Pixels(Pixels(40.0))
    );
    assert_eq!(
        width_in(inline_block("auto", picture)),
        Length::Percent(0.5)
    );
    assert_eq!(
        width_in(inline_block("28px", "Fog") + picture),
        Length::Percent(0.5)
    );
}

#[test]
fn picture_limits_in_percent_count_from_inline_block_and_other_lengths_stay() {
    let styles = picture_styles_of(&inline_block(
        "200px",
        "<img src=\"lighthouse.png\" style=\"width: auto; min-width: 10%; max-width: 50%\"/>\
         <img src=\"lighthouse.png\" style=\"width: 30px\"/>",
    ));
    let widths: Vec<(Length, Length, Option<Length>)> = styles
        .iter()
        .map(|style| (style.min_width, style.width, style.max_width))
        .collect();
    assert_eq!(
        widths,
        [
            (
                Length::Pixels(Pixels(20.0)),
                Length::Auto,
                Some(Length::Pixels(Pixels(100.0)))
            ),
            (Length::ZERO, Length::Pixels(Pixels(30.0)), None),
        ]
    );
}

#[test]
fn block_in_inline_block_takes_its_width_from_it_and_picture_counts_from_block() {
    let picture = "<img src=\"lighthouse.png\" style=\"width: 50%\"/>";
    let body = inline_block(
        "80px",
        &format!(
            "<p>{picture}</p><div style=\"width: 25%\">{picture}</div>\
             <div style=\"width: 30px\">{picture}</div>\
             <ul><li>{picture}</li></ul>"
        ),
    ) + &format!("<p>{picture}</p>");
    let block_widths: Vec<Length> = chapter_of("", &body)
        .blocks
        .iter()
        .map(|block| block.style.width)
        .collect();
    assert_eq!(
        block_widths,
        [
            Length::Pixels(Pixels(80.0)),
            Length::Pixels(Pixels(20.0)),
            Length::Pixels(Pixels(30.0)),
            Length::Pixels(Pixels(80.0)),
            Length::Auto,
        ]
    );
    let picture_widths: Vec<Length> = picture_styles_of(&body)
        .iter()
        .map(|style| style.width)
        .collect();
    assert_eq!(picture_widths, [Length::Percent(0.5); 5]);
}

#[test]
fn picture_in_cell_counts_from_cell_and_not_from_inline_block_around_table() {
    let body = inline_block(
        "80px",
        "<table><tr><td><img src=\"lighthouse.png\" style=\"width: 50%\"/></td></tr></table>",
    );
    assert_eq!(picture_styles_of(&body)[0].width, Length::Percent(0.5));
}

#[test]
fn html_and_body_width_does_not_count() {
    let chapter = chapter_of(
        " style=\"width: 50%\"",
        "<style>body { width: 80% }</style><p>Tide</p>",
    );
    assert_eq!(chapter.blocks.len(), 1);
    assert!(
        chapter
            .blocks
            .iter()
            .all(|block| block.style.width == Length::Auto)
    );
}

#[test]
fn before_and_after_add_text_around_their_element() {
    assert_eq!(
        outline_of(
            "<style>.direction::before { content: '(' } .direction:after { content: ')' }</style>\
             <p>He waits. <i class=\"direction\">Sits down.</i> Then he speaks.</p>"
        ),
        "lines (margin 1em 0 1em 0): He waits. ⟨(⟩Sits down.⟨)⟩ Then he speaks.\n"
    );
}

#[test]
fn text_added_to_table_cell_or_inside_it_shows_in_that_cell() {
    assert_eq!(
        outline_of(
            "<style>table { counter-reset: ship } tr { counter-increment: ship }\
             .number::before { content: counter(ship) '.' } i::after { content: '!' }</style>\
             <table><tr><td class=\"number\"></td><td><i>Arrow</i></td></tr>\
             <tr><td class=\"number\"></td><td>Gull</td></tr></table>"
        ),
        "table\n  \
           row\n    \
             cell\n      \
               lines: ⟨1.⟩\n    \
             cell\n      \
               lines: Arrow⟨!⟩\n  \
           row\n    \
             cell\n      \
               lines: ⟨2.⟩\n    \
             cell\n      \
               lines: Gull\n"
    );
}

#[test]
fn text_holds_no_added_text() {
    let chapter = chapter_of(
        "",
        "<style>i::before { content: '(' } i::after { content: ')' }</style>\
         <p>He waits. <i>Sits down.</i> Then he speaks.</p>",
    );
    let text = "He waits. Sits down. Then he speaks.";
    let texts: Vec<String> = chapter
        .block_texts()
        .iter()
        .map(|text| text.searched())
        .collect();
    assert_eq!(texts, [text]);
    assert_eq!(chapter.length(), CharacterCount(text.len()));
}

#[test]
fn counter_counts_from_its_reset_by_its_increment() {
    assert_eq!(
        outline_of(
            "<style>ol { counter-reset: chapter 4; list-style: none; padding: 0; margin: 0 }\
             li::before { counter-increment: chapter 2; content: counter(chapter) '. ' }\
             .letters li::before { content: counter(chapter, upper-alpha) ') ' }\
             .none li::before { content: counter(chapter, none) '| ' }</style>\
             <ol><li>Harbour</li><li>Crossing</li></ol>\
             <ol class=\"letters\"><li>Island</li></ol><ol class=\"none\"><li>Shore</li></ol>"
        ),
        "block\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨6. ⟩Harbour\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨8. ⟩Crossing\n\
         block\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨F) ⟩Island\n\
         block\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨| ⟩Shore\n"
    );
}

#[test]
fn counters_nest_in_their_scopes_and_counters_join_every_level() {
    assert_eq!(
        outline_of(
            "<style>ol { counter-reset: item; list-style: none; padding: 0; margin: 0 }\
             li::before { counter-increment: item; content: counters(item, '.') ' ' }</style>\
             <ol><li>Harbour<ol><li>Quay</li><li>Lighthouse</li></ol></li><li>Island</li></ol>"
        ),
        "block\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨1 ⟩Harbour\n    \
             block (Left)\n      \
               item «none» (Left)\n        \
                 lines (Left): ⟨1.1 ⟩Quay\n      \
               item «none» (Left)\n        \
                 lines (Left): ⟨1.2 ⟩Lighthouse\n  \
           item «none» (Left)\n    \
             lines (Left): ⟨2 ⟩Island\n"
    );
}

#[test]
fn counter_with_no_reset_starts_at_zero_where_it_is_first_used() {
    assert_eq!(
        outline_of(
            "<style>p { margin: 0 } .page { counter-increment: page }\
             .page::before { content: counter(page) ' ' } .alone::before { counter-increment: alone; \
             content: counter(alone) ' ' } .unknown::before { content: counter(unknown) ' ' }</style>\
             <p class=\"page\">Harbour</p><p class=\"page\">Crossing</p>\
             <p class=\"alone\">Quay</p><p class=\"alone\">Lighthouse</p><p class=\"unknown\">Island</p>"
        ),
        "lines: ⟨1 ⟩Harbour\n\
         lines: ⟨2 ⟩Crossing\n\
         lines: ⟨1 ⟩Quay\n\
         lines: ⟨1 ⟩Lighthouse\n\
         lines: ⟨0 ⟩Island\n"
    );
}

#[test]
fn table_rows_count_in_order_in_which_book_writes_them() {
    assert_eq!(
        rows_shown_by(
            "<style>table { counter-reset: row } tr { counter-increment: row }\
             td::before { content: counter(row) ' ' }</style>\
             <table><tfoot><tr><td>Sum</td></tr></tfoot><tbody><tr><td>Gull</td></tr></tbody>\
             <thead><tr><td>Ship</td></tr></thead></table>"
        ),
        ["head: ⟨3 ⟩Ship", "rows: ⟨2 ⟩Gull", "foot: ⟨1 ⟩Sum"]
    );
}

#[test]
fn element_not_displayed_changes_no_counter() {
    assert_eq!(
        outline_of(
            "<style>p { margin: 0; counter-increment: page } p::before { content: counter(page) ' ' }\
             .note { display: none }</style>\
             <p>Harbour</p><p class=\"note\">Hidden</p><p>Crossing</p>"
        ),
        "lines: ⟨1 ⟩Harbour\nlines: ⟨2 ⟩Crossing\n"
    );
}

#[test]
fn quotes_open_and_close_by_their_depth() {
    assert_eq!(
        outline_of("<p><q>Outer <q>inner <q>deepest</q></q></q></p>"),
        "lines (margin 1em 0 1em 0): ⟨“⟩Outer ⟨‘⟩inner ⟨‘⟩deepest⟨’⟩⟨’⟩⟨”⟩\n"
    );
    assert_eq!(
        outline_of(
            "<style>p { margin: 0 } .french { quotes: '«' '»' } .none { quotes: none }\
             .closing::before { content: close-quote '-' }</style>\
             <p class=\"french\"><q>Bonjour</q></p><p class=\"none\"><q>Hello</q></p>\
             <p class=\"closing\">Bye</p>"
        ),
        "lines: ⟨«⟩Bonjour⟨»⟩\nlines: Hello\nlines: ⟨-⟩Bye\n"
    );
}

#[test]
fn element_attribute_can_be_added_text() {
    assert_eq!(
        outline_of(
            "<style>abbr::after { content: ' (' attr(title) ')' }</style>\
             <p><abbr title=\"HyperText Markup Language\">HTML</abbr> rules</p>"
        ),
        "lines (margin 1em 0 1em 0): HTML⟨ (HyperText Markup Language)⟩ rules\n"
    );
}

#[test]
fn added_text_shown_as_block_is_its_own_block() {
    assert_eq!(
        outline_of(
            "<style>p { margin: 0 } p + p::before { border-top: 1px solid; content: ''; \
             display: block; margin: 0 auto 1em auto; width: 25% }\
             hr::after { display: block; text-align: center; content: '*' }\
             .cleared::after { content: '.'; display: block; height: 0; visibility: hidden }</style>\
             <p>Harbour</p><p>Crossing</p><hr/><div class=\"cleared\">Island</div>"
        ),
        "lines: Harbour\n\
         block\n  \
           block (margin 0 auto 1em auto, border 1px solid 0 0 0, width 25%)\n  \
           lines: Crossing\n\
         block (margin 0.5em auto 0.5em auto, border 1px inset)\n  \
           lines (Centred): ⟨*⟩\n\
         block\n  \
           lines: Island\n  \
           block (height 0)\n"
    );
}

#[test]
fn added_text_spaces_collapse_with_text_spaces() {
    assert_eq!(
        outline_of(
            "<style>.city::after { content: ',  ' } .year::before { content: ' (' }\
             .year::after { content: ') ' }</style>\
             <p><span class=\"city\">Paris</span> France <span class=\"year\">1889</span> </p>"
        ),
        "lines (margin 1em 0 1em 0): Paris⟨, ⟩France ⟨(⟩1889⟨)⟩\n"
    );
}
