use super::{chapter_of, outline_of};

const LEFT: &str = "<img src=\"lighthouse.png\" alt=\"W\" style=\"float: left\"/>";
const PICTURE_AT_LEFT: &str =
    "picture (floated at left) Some((\"lighthouse.png\", 240, 160)), described as Words(\"W\")";
const PICTURE: &str = "picture Some((\"lighthouse.png\", 240, 160)), described as Words(\"W\")";

#[test]
fn picture_floated_in_paragraph_stands_where_book_has_it_in_its_line() {
    assert_eq!(
        outline_of(&format!(
            "<p style=\"margin: 0\">{LEFT}hen I showed up</p>\
             <p style=\"margin: 0\">Fog {LEFT} at sea</p>"
        )),
        format!(
            "lines: [{PICTURE_AT_LEFT}]hen I showed up\nlines: Fog [{PICTURE_AT_LEFT}]at sea\n"
        )
    );
}

#[test]
fn picture_floated_between_blocks_stands_among_them() {
    assert_eq!(
        outline_of(&format!(
            "<div>\n{LEFT}\n<p style=\"margin: 0\">Fog</p></div>"
        )),
        format!("block\n  {PICTURE_AT_LEFT}\n  lines: Fog\n")
    );
    assert_eq!(
        outline_of(&format!("<p>{LEFT}</p>")),
        format!("block (margin 1em 0 1em 0)\n  {PICTURE_AT_LEFT}\n")
    );
}

#[test]
fn element_that_floats_with_its_picture_is_one_block_with_its_own_size() {
    let picture = "<img src=\"lighthouse.png\" alt=\"W\" style=\"display: block\"/>";
    assert_eq!(
        outline_of(&format!(
            "<div style=\"float: right; width: 55%; max-width: 20em; margin-left: 18px; \
             page-break-before: always\">{picture}<p style=\"margin: 0\">Figure 1</p></div>\
             <p style=\"margin: 0\">Fog</p>"
        )),
        format!(
            "block (margin 0 0 0 18px, width 55%, largest width 20em, floated at right)\n  \
             {PICTURE}\n  lines: Figure 1\nlines: Fog\n"
        )
    );
}

#[test]
fn inline_element_that_floats_holds_its_own_lines() {
    let letter = "<img src=\"lighthouse.png\" alt=\"W\"/>";
    assert_eq!(
        outline_of(&format!(
            "<p style=\"margin: 0\"><span style=\"float: left; font-size: 2em\"> \u{201c}{letter} \
             </span>hat</p>"
        )),
        "lines: [lines (size 2em, floated at left): \u{201c}[picture Some(\"lighthouse.png\")]]hat\n"
    );
}

#[test]
fn floated_text_and_align_attribute_leave_lines_as_they_are() {
    assert_eq!(
        outline_of(
            "<p style=\"margin: 0\"><span style=\"float: left\">W</span>hen \
             <img src=\"lighthouse.png\" align=\"left\" alt=\"\"/></p>"
        ),
        "lines: When [picture Some(\"lighthouse.png\")]\n"
    );
}

#[test]
fn hidden_picture_floats_nothing() {
    assert_eq!(
        outline_of(
            "<p style=\"margin: 0\"><span style=\"float: left\">W<img src=\"lighthouse.png\" \
             style=\"display: none\"/></span>hen</p>"
        ),
        "lines: When\n"
    );
}

#[test]
fn block_says_which_sides_it_clears() {
    assert_eq!(
        outline_of(
            "<p style=\"margin: 0; clear: left\">Fog</p>\
             <div style=\"clear: both\"></div>\
             <p style=\"margin: 0\"><b style=\"clear: both\">Sea</b></p>"
        ),
        "lines (clear Left): Fog\nblock (clear Both)\nlines: Sea\n"
    );
}

#[test]
fn anchor_and_link_start_at_floated_picture() {
    let chapter = chapter_of(
        "",
        &format!(
            "<p>Fog <a href=\"crossing.xhtml\"><span id=\"lamp\" style=\"float: left\">{}</span></a>\
             at sea</p>",
            LEFT.replace("float: left", "")
        ),
    );
    assert_eq!(chapter.anchors[0].distance_from_chapter_start.0, 4);
    assert_eq!(chapter.links.len(), 1);
}
