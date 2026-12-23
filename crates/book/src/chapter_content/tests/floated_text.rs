use content::{Block, Chapter, Inline, Inside, LinkIndex, Size, Span, TextSizes};

use super::{chapter_of, outline_of};

fn outline_with(style: &str, body: &str) -> String {
    outline_of(&format!("<style>p {{ margin: 0 }} {style}</style>{body}"))
}

fn chapter_with(style: &str, body: &str) -> Chapter {
    chapter_of(
        "",
        &format!("<style>p {{ margin: 0 }} {style}</style>{body}"),
    )
}

fn spans_of(blocks: &[Block]) -> Vec<&Span> {
    let inlines = blocks.iter().flat_map(|block| match &block.inside {
        Inside::Lines(inlines) => inlines.as_slice(),
        _ => &[],
    });
    inlines
        .flat_map(|inline| match inline {
            Inline::Text(span) | Inline::AddedText(span) => vec![span],
            Inline::Floated(block) => spans_of(std::slice::from_ref(block)),
            _ => Vec::new(),
        })
        .collect()
}

fn text_and_size(span: &Span) -> (&str, f32) {
    match span.font.size {
        Size::TextSizes(TextSizes(size)) => (&span.text, size),
        Size::Pixels(pixels) => (&span.text, pixels.0),
    }
}

fn first_letter_of(body: &str) -> Vec<(String, f32)> {
    let style = "h2 { font-size: 1em }
        p::first-letter, div::first-letter, li::first-letter, td::first-letter,
        .badge::first-letter { font-size: 3em }";
    let chapter = chapter_with(style, body);
    let mut blocks: Vec<&Block> = chapter.blocks.iter().collect();
    let mut found = Vec::new();
    while let Some(block) = blocks.pop() {
        match &block.inside {
            Inside::Blocks(inner) => blocks.extend(inner),
            Inside::ListItem(item) => blocks.extend(&item.blocks),
            Inside::Table(table) => blocks.extend(table.cells().flat_map(|cell| &cell.blocks)),
            Inside::Lines(_) => found.extend(
                spans_of(std::slice::from_ref(block))
                    .into_iter()
                    .map(text_and_size)
                    .filter(|(_, size)| *size > 1.0)
                    .map(|(text, size)| (text.to_string(), size)),
            ),
            Inside::Picture(_) => {}
        }
    }
    found
}

#[test]
fn floated_letter_and_number_stand_where_book_has_them_with_their_own_look() {
    assert_eq!(
        outline_with(
            ".letter { float: left; font-size: 3em; line-height: 0.8; margin: -2px 5px 0 0 }
             .number { float: left; width: 1.5em; margin-left: -1.5em }",
            "<p><span class=\"letter\">C</span>all me Ishmael.</p>\
             <p><a class=\"number\">1.</a> Fog at sea.</p>"
        ),
        "lines: [lines (margin -2px 5px 0 0, size 3em, line height 0.8, floated at left): C]\
         all me Ishmael.\n\
         lines: [lines (margin 0 0 0 -1.5em, width 1.5em, floated at left): 1.] Fog at sea.\n"
    );
}

#[test]
fn space_around_floated_text_stays_in_text() {
    for words in ["Fog <b> lamp </b>at sea", "Fog <b>lamp</b> at sea"] {
        assert_eq!(
            outline_with("b { float: right }", &format!("<p>{words}</p>")),
            "lines: Fog [lines (floated at right): lamp] at sea\n"
        );
    }
}

#[test]
fn space_inside_floated_text_does_not_part_word_around_it() {
    assert_eq!(
        outline_with("b { float: right }", "<p>Fog<b> lamp </b>horn</p>"),
        "lines: Fog[lines (floated at right):  lamp]horn\n"
    );
}

#[test]
fn floated_block_has_its_own_text_and_parts_text_around_it() {
    let chapter = chapter_with(
        "div { float: right; clear: right; width: 22%; page-break-before: always }",
        "Fog <div>The <i>ideal</i> king</div>at sea<div><p>Lamp</p><p>Sea</p></div>",
    );
    let texts: Vec<String> = chapter
        .block_texts()
        .iter()
        .map(|text| text.searched())
        .collect();
    assert_eq!(texts, ["Fog ", "The ideal king", "at sea", "Lamp", "Sea"]);
    assert_eq!(
        outline_with(
            "div { float: right; clear: right; width: 22%; page-break-before: always }",
            "Fog <div>The king</div>at sea"
        ),
        "lines: Fog [block (width 22%, floated at right, clear Right) /   lines: The king]at sea\n"
    );
}

#[test]
fn floated_box_with_no_words_keeps_its_place() {
    assert_eq!(
        outline_with(
            ".icon { float: left; width: 3em; height: 2.7em; margin-right: 1em }",
            "<div><div class=\"icon\"></div><p>Watch</p></div>\
             <p><span class=\"icon\"> </span>Fog</p>"
        ),
        "block\n  \
         lines: [block (margin 0 1em 0 0, width 3em, height 2.7em, floated at left)]\n  \
         lines: Watch\n\
         lines: [block (margin 0 1em 0 0, width 3em, height 2.7em, floated at left)]Fog\n"
    );
}

#[test]
fn floated_box_that_holds_only_space_has_no_lines() {
    assert_eq!(
        outline_with(
            "b { float: left }",
            "<p>Fog<b><bdo dir=\"rtl\"> </bdo></b>horn</p>"
        ),
        "lines: Fog[block (floated at left)]horn\n"
    );
}

#[test]
fn floated_text_with_no_width_ignores_width_around_it() {
    assert_eq!(
        outline_with(
            "span { display: inline-block; width: 40% } b { float: left }",
            "<p><span><b>W</b>hen</span></p>"
        ),
        "lines: [lines (floated at left): W]⟦isolated →: hen⟧\n"
    );
}

#[test]
fn text_that_style_sheet_adds_floats_too() {
    assert_eq!(
        outline_with(
            "li { list-style: none } li::before { content: '\u{25aa}'; float: left; width: 0 }
             p::after { content: 'end'; float: right }",
            "<ul style=\"margin: 0; padding: 0\"><li>Speed</li></ul><p>Fog</p>"
        ),
        "block\n  item «none» (Left)\n    \
         lines (Left): [lines (Left, width 0, floated at left): ⟨\u{25aa}⟩]Speed\n\
         lines: Fog[lines (floated at right): ⟨end⟩]\n"
    );
}

#[test]
fn hidden_floated_text_shows_nothing() {
    assert_eq!(
        outline_with("b { float: left; display: none }", "<p><b>W</b>hen</p>"),
        "lines: hen\n"
    );
}

#[test]
fn first_letter_floats_with_punctuation_around_it() {
    assert_eq!(
        outline_with(
            "p::first-letter { float: left; font-size: 4.4em; line-height: 0.8em; \
             margin-right: 3px; visibility: hidden; width: 5em }",
            "<p> <i>\u{201c}Call</i> me Ishmael.</p>"
        ),
        "lines: [lines (margin 0 3px 0 0, size 4.4em, line height 3.5200002em, floated at left): \
         \u{201c}C]all me Ishmael.\n"
    );
}

#[test]
fn first_letter_that_stays_in_line_takes_its_size_and_keeps_its_link() {
    let chapter = chapter_with(
        "p::first-letter { font-size: 2em }",
        "<p><a href=\"crossing.xhtml\">Call</a> me</p>",
    );
    let spans = spans_of(&chapter.blocks);
    let texts_and_sizes: Vec<(&str, f32)> = spans.iter().map(|span| text_and_size(span)).collect();
    assert_eq!(texts_and_sizes, [("C", 2.0), ("all", 1.0), (" me", 1.0)]);
    assert_eq!(spans[0].link, Some(LinkIndex(0)));
    assert_eq!(spans[1].link, Some(LinkIndex(0)));
}

#[test]
fn first_letter_is_first_in_its_block_lines() {
    let large = |text: &str| vec![(text.to_string(), 3.0)];
    assert_eq!(first_letter_of("<p>Fog</p>"), large("F"));
    assert_eq!(first_letter_of("<ul><li>Fog</li></ul>"), large("F"));
    assert_eq!(first_letter_of("<div><h2>Fog</h2>Sea</div>"), large("F"));
    assert_eq!(
        first_letter_of("<table><tr><td>Fog</td></tr></table>"),
        large("F")
    );
    assert_eq!(
        first_letter_of("<p><span style=\"float: left\">1.</span>Fog</p>"),
        large("F")
    );
    assert_eq!(
        first_letter_of("<p><span class=\"badge\" style=\"display: inline-block\">Fog</span></p>"),
        large("F")
    );
}

#[test]
fn block_that_starts_with_picture_line_break_or_table_has_no_first_letter() {
    let picture = "<img src=\"lighthouse.png\" alt=\"W\"/>";
    assert_eq!(first_letter_of(&format!("<p>{picture}hen</p>")), []);
    assert_eq!(first_letter_of("<p><br/>Fog</p>"), []);
    let table = "<table><tr><th>Lamp</th></tr></table>";
    assert_eq!(first_letter_of(&format!("<div>{table}Fog</div>")), []);
    assert_eq!(first_letter_of("<h2>Fog</h2>"), []);
}

#[test]
fn first_letter_follows_chapter_language() {
    let body = "<style>p::first-letter { font-size: 2em }</style><p>IJsland</p>";
    let first_letter_in = |language: &str| {
        let chapter = chapter_of(&format!(" lang=\"{language}\""), body);
        text_and_size(spans_of(&chapter.blocks)[0]).0.to_string()
    };
    assert_eq!(first_letter_in("nl"), "IJ");
    assert_eq!(first_letter_in("en"), "I");
}

#[test]
fn first_letter_counts_text_that_style_sheet_adds() {
    let chapter = chapter_with(
        "p::before { content: '\u{201c}Oh' } p::first-letter { font-size: 2em }",
        "<p>Fog</p>",
    );
    let texts_and_sizes: Vec<(&str, f32)> = spans_of(&chapter.blocks)
        .into_iter()
        .map(text_and_size)
        .collect();
    assert_eq!(
        texts_and_sizes,
        [("\u{201c}O", 2.0), ("h", 1.0), ("Fog", 1.0)]
    );
}

#[test]
fn nested_blocks_each_give_their_first_letter_its_look() {
    let chapter = chapter_with(
        "div::first-letter { font-size: 3em } p::first-letter { font-size: 2em }",
        "<div><p>Fog</p></div>",
    );
    let Inside::Blocks(blocks) = &chapter.blocks[0].inside else {
        panic!("the div holds no blocks");
    };
    assert_eq!(text_and_size(spans_of(blocks)[0]), ("F", 6.0));
}
