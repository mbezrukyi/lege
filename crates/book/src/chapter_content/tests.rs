use super::read_chapter;

const STYLESHEET: &str = ".ship { font-style: italic }";

fn content_of(body: &str) -> String {
    let markup = format!(
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>Hidden</title>\
         <link rel=\"stylesheet\" href=\"style.css\"/></head><body>{body}</body></html>"
    );
    let chapter = read_chapter(&markup, |href| {
        (href == "style.css").then(|| STYLESHEET.to_string())
    });
    format!("{chapter:#?}")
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
