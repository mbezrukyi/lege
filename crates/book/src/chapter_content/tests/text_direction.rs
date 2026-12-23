use content::{Block, CharacterCount, Inline, Inside, Length, Picture, TextDirection};

use super::{anchors_of, chapter_of, content_of, outline_of};

const HEBREW: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";

fn first_picture_in(blocks: &[Block]) -> Option<(&Block, &Picture)> {
    blocks.iter().find_map(|block| match &block.inside {
        Inside::Picture(picture) => Some((block, picture)),
        Inside::Lines(inlines) => inlines.iter().find_map(|inline| match inline {
            Inline::Picture(picture) => Some((block, picture.as_ref())),
            _ => None,
        }),
        Inside::Blocks(blocks) => first_picture_in(blocks),
        Inside::ListItem(item) => first_picture_in(&item.blocks),
        Inside::Table(table) => table
            .cells()
            .find_map(|cell| first_picture_in(&cell.blocks)),
    })
}

fn description_direction_of(body: &str) -> TextDirection {
    let blocks = chapter_of("", body).blocks;
    let (_, picture) = first_picture_in(&blocks).unwrap();
    picture.style.text_direction
}

fn side_margins_of(body: &str) -> (Length, Length) {
    let blocks = chapter_of("", body).blocks;
    let (block, _) = first_picture_in(&blocks).unwrap();
    (block.style.margin.left, block.style.margin.right)
}

#[test]
fn every_block_kind_takes_nearest_dir() {
    insta::assert_snapshot!(outline_of(
        "<h1 dir=\"rtl\">Title</h1><blockquote dir=\"rtl\"><p>Quote</p><p dir=\"ltr\">Back</p>\
         </blockquote><pre dir=\"rtl\">Code</pre><ol dir=\"rtl\"><li>Item</li></ol>\
         <table dir=\"rtl\"><tr><td>Cell</td><td dir=\"ltr\">Back</td></tr></table>"
    ));
}

#[test]
fn hebrew_with_no_dir_runs_from_left_to_right() {
    assert_eq!(
        outline_of(&format!("<p style=\"margin: 0\">{HEBREW}</p>")),
        format!("lines: {HEBREW}\n")
    );
}

#[test]
fn html_and_body_direction_holds_for_every_block() {
    let style = "<style>body { direction: rtl } p { margin: 0 }</style>";
    assert_eq!(
        outline_of(&format!("{style}<p>Rope</p>Sail")),
        "lines (←): Rope\nlines (←): Sail\n"
    );
    let chapter = chapter_of(" dir=\"rtl\"", "Rope");
    assert_eq!(
        chapter.blocks[0].style.text_direction,
        TextDirection::RightToLeft
    );
}

#[test]
fn words_with_their_own_direction_are_run() {
    for (markup, run) in [
        ("<b dir=\"rtl\">sail</b>", "⟦isolated ←: sail⟧"),
        ("<bdi>sail</bdi>", "⟦isolated →: sail⟧"),
        (
            "<bdo dir=\"rtl\">sail</bdo>",
            "⟦isolated ←: ⟦overridden ←: sail⟧⟧",
        ),
        (
            "<b style=\"direction: rtl; unicode-bidi: embed\">sail</b>",
            "⟦embedded ←: sail⟧",
        ),
        (
            "<b style=\"unicode-bidi: bidi-override\">sail</b>",
            "⟦overridden →: sail⟧",
        ),
        (
            "<b style=\"unicode-bidi: plaintext\">sail</b>",
            "⟦isolated by first letter: sail⟧",
        ),
        (
            "<b style=\"display: inline-block; direction: rtl\">sail</b>",
            "⟦isolated ←: sail⟧",
        ),
        ("<b style=\"direction: rtl\">sail</b>", "sail"),
        (
            "<b dir=\"rtl\" style=\"display: contents\">sail</b>",
            "sail",
        ),
    ] {
        assert_eq!(
            outline_of(&format!("<p style=\"margin: 0\">Rope {markup} mast</p>")),
            format!("lines: Rope {run} mast\n"),
            "{markup}"
        );
    }
}

#[test]
fn spaces_collapse_across_run_edges() {
    let lines_of = |inside: &str| outline_of(&format!("<p style=\"margin: 0\">{inside}</p>"));
    assert_eq!(
        lines_of(" <bdi> Rope </bdi> <bdi> sail</bdi> mast"),
        "lines: ⟦isolated →: Rope ⟧⟦isolated →: sail⟧ mast\n"
    );
    assert_eq!(
        lines_of("Rope <bdi>sail <i dir=\"rtl\"> </i></bdi> "),
        "lines: Rope ⟦isolated →: sail⟧\n"
    );
    assert_eq!(
        lines_of("Rope<bdi> <i dir=\"rtl\"> </i></bdi>"),
        "lines: Rope\n"
    );
    assert_eq!(
        lines_of("Rope<bdi> <br/>sail</bdi>"),
        "lines: Rope⟦isolated →: ⏎sail⟧\n"
    );
}

#[test]
fn run_with_nothing_in_it_is_no_line() {
    assert_eq!(
        content_of("<bdi></bdi><p style=\"margin: 0\"><bdi> </bdi></p>"),
        content_of("<p style=\"margin: 0\"></p>")
    );
}

#[test]
fn block_inside_run_ends_it_and_run_starts_again_after_block() {
    assert_eq!(
        outline_of(
            "<b dir=\"rtl\">Rope <i style=\"unicode-bidi: embed\">sail\
             <p style=\"margin: 0\">Quay</p>mast</i></b> lamp"
        ),
        "lines: ⟦isolated ←: Rope ⟦embedded ←: sail⟧⟧\n\
         lines (←): Quay\n\
         lines: ⟦isolated ←: ⟦embedded ←: mast⟧⟧ lamp\n"
    );
}

#[test]
fn block_override_holds_for_its_own_lines_alone() {
    assert_eq!(
        outline_of(
            "<div style=\"direction: rtl; unicode-bidi: bidi-override\">Rope\
             <p style=\"margin: 0\">Quay</p>sail</div>"
        ),
        "block (←)\n  \
           lines (←): ⟦overridden ←: Rope⟧\n  \
           lines (←): Quay\n  \
           lines (←): ⟦overridden ←: sail⟧\n"
    );
}

#[test]
fn code_under_auto_takes_direction_line_by_line() {
    assert_eq!(
        outline_of("<pre dir=\"auto\" style=\"margin: 0\">Rope</pre>"),
        "lines (padding 0.6em 0.8em 0.6em 0.8em, ground, direction by first letter, \
         white space Kept): ‹Rope›\n"
    );
}

#[test]
fn inside_marker_is_run_with_its_item_direction() {
    assert_eq!(
        outline_of(
            "<ol dir=\"rtl\" style=\"margin: 0; list-style-position: inside\"><li>Rope</li></ol>"
        ),
        "block (padding 0 40px 0 0, ←)\n  \
           item «none» (←, Right)\n    \
             lines (←, Right): ⟦isolated ←: «1. »⟧Rope\n"
    );
}

#[test]
fn added_text_is_run_when_stylesheet_gives_it_direction() {
    assert_eq!(
        outline_of(
            "<style>p { margin: 0 } p::before { content: 'A'; direction: rtl; \
             unicode-bidi: isolate } p::after { content: 'Z'; direction: rtl }</style><p>m</p>"
        ),
        "lines: ⟦isolated ←: ⟨A⟩⟧m⟨Z⟩\n"
    );
}

#[test]
fn picture_is_run_when_book_gives_it_unicode_bidi() {
    assert_eq!(
        outline_of(
            "<p style=\"margin: 0\">Rope <img src=\"lighthouse.png\" alt=\"\" \
             style=\"direction: rtl; unicode-bidi: embed\"/></p>"
        ),
        "lines: Rope ⟦embedded ←: [picture Some(\"lighthouse.png\")]⟧\n"
    );
}

#[test]
fn picture_and_table_leave_free_room_at_left_in_container_from_right_to_left() {
    let picture = "<img src=\"lighthouse.png\" alt=\"\" style=\"display: block; \
         margin: 0 3px 0 5px\"/>";
    let (five, three) = (
        Length::Pixels(content::Pixels(5.0)),
        Length::Pixels(content::Pixels(3.0)),
    );
    assert_eq!(side_margins_of(picture), (five, three));
    for container in [
        format!("<div dir=\"rtl\">{picture}</div>"),
        format!("<ul dir=\"rtl\"><li>{picture}</li></ul>"),
        format!("<table><tr><td dir=\"rtl\">{picture}</td></tr></table>"),
    ] {
        assert_eq!(
            side_margins_of(&container),
            (Length::Auto, three),
            "{container}"
        );
    }
    let picture_set_right_to_left = picture.replace("<img", "<img dir=\"rtl\"");
    assert_eq!(side_margins_of(&picture_set_right_to_left), (five, three));
    let picture_at_left = picture.replace("3px", "auto");
    assert_eq!(
        side_margins_of(&format!("<div dir=\"rtl\">{picture_at_left}</div>")),
        (five, Length::Auto)
    );
    assert_eq!(
        outline_of("<div dir=\"rtl\"><table dir=\"ltr\"><tr><td>Rope</td></tr></table></div>"),
        "block (←)\n  table (margin 0 0 0 auto)\n    row\n      cell\n        lines: Rope\n"
    );
}

#[test]
fn description_takes_its_picture_direction() {
    let picture = |attributes: &str| {
        format!("<p dir=\"rtl\"><img src=\"gone.png\" alt=\"{HEBREW}\" {attributes}/></p>")
    };
    assert_eq!(
        description_direction_of(&picture("")),
        TextDirection::RightToLeft
    );
    assert_eq!(
        description_direction_of(&picture("dir=\"ltr\"")),
        TextDirection::LeftToRight
    );
    assert_eq!(
        description_direction_of(&picture("dir=\"auto\"")),
        TextDirection::RightToLeft
    );
    assert_eq!(
        description_direction_of(&picture("style=\"direction: ltr\"")),
        TextDirection::LeftToRight
    );
}

#[test]
fn description_in_line_runs_as_its_own_first_letter_under_auto() {
    let run_with = |attributes: &str| {
        outline_of(&format!(
            "<p style=\"margin: 0\"><img src=\"gone.png\" alt=\"12 {HEBREW}\" {attributes}/></p>"
        ))
    };
    let from_right = run_with("dir=\"auto\"");
    assert!(
        from_right.starts_with("lines: ⟦isolated ←: "),
        "{from_right}"
    );
    let from_left = run_with("dir=\"ltr\"");
    assert!(from_left.starts_with("lines: ⟦isolated →: "), "{from_left}");
}

#[test]
fn closed_disclosure_points_where_its_element_runs() {
    let list = |attributes: &str| {
        outline_of(&format!(
            "<style>p::before {{ content: counter(rope, disclosure-closed) }}</style>\
             <ul style=\"margin: 0; list-style-type: disclosure-closed\" {attributes}>\
             <li>Rope<p style=\"margin: 0\">Sail</p></li></ul>"
        ))
    };
    let from_left = list("");
    assert!(from_left.contains("«\u{25B8} »"), "{from_left}");
    assert!(from_left.contains("⟨\u{25B8}⟩Sail"), "{from_left}");
    let from_right = list("dir=\"rtl\"");
    assert!(from_right.contains("«\u{25C2} »"), "{from_right}");
    assert!(from_right.contains("⟨\u{25C2}⟩Sail"), "{from_right}");
}

#[test]
fn run_edges_count_no_character() {
    let body = "<p>Rope <bdi>sail</bdi> <b id=\"mast\" dir=\"rtl\">mast</b></p>";
    assert_eq!(anchors_of(body), [("mast".to_string(), 10)]);
    assert_eq!(chapter_of("", body).length(), CharacterCount(14));
}
