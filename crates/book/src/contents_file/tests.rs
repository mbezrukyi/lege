use content::TextDirection;

use super::{Format, entries_in};
use crate::tree::Tree;

fn lines(markup: &str, format: Format) -> Vec<String> {
    entries_in(&Tree::parse(markup).unwrap(), format)
        .into_iter()
        .map(|entry| {
            let indent = "  ".repeat(entry.level.0);
            match entry.href {
                Some(href) => format!("{indent}{} to {href}", entry.name.text),
                None => format!("{indent}{}", entry.name.text),
            }
        })
        .collect()
}

fn text_directions(markup: &str, format: Format) -> Vec<TextDirection> {
    entries_in(&Tree::parse(markup).unwrap(), format)
        .into_iter()
        .map(|entry| entry.name.text_direction)
        .collect()
}

#[test]
fn navigation_document_gives_name_level_and_target_from_each_list_item() {
    let markup = r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body>
        <nav epub:type="landmarks"><ol><li><a href="cover.xhtml">Cover</a></li></ol></nav>
        <nav epub:type="frontmatter toc">
          <h1>Contents</h1>
          <ol>
            <li><a href="harbour.xhtml">The
                <em>Harbour</em></a>
              <ol><li><a href="harbour.xhtml#quay">The Quay</a></li></ol>
            </li>
            <li><span>Summer</span>
              <ol><li><a href="island.xhtml">The Island</a></li></ol>
            </li>
            <li>Not in this <em>file</em></li>
          </ol>
        </nav>
      </body></html>"#;
    assert_eq!(
        lines(markup, Format::NavigationDocument),
        [
            "The Harbour to harbour.xhtml",
            "  The Quay to harbour.xhtml#quay",
            "Summer",
            "  The Island to island.xhtml",
            "Not in this file",
        ]
    );
}

#[test]
fn ncx_gives_first_label_level_and_target_from_each_navigation_point() {
    let markup = r#"<ncx>
        <docTitle><text>Harbour</text></docTitle>
        <navMap>
          <navInfo><text>Every chapter</text></navInfo>
          <navPoint>
            <navLabel><text> The Harbour </text></navLabel>
            <navLabel><text>Der Hafen</text></navLabel>
            <content src="harbour.xhtml"/>
            <navPoint>
              <navLabel><text>The Quay</text></navLabel>
              <content src="harbour.xhtml#quay"/>
            </navPoint>
          </navPoint>
        </navMap>
        <pageList><pageTarget><navLabel><text>1</text></navLabel>
          <content src="harbour.xhtml#page-1"/></pageTarget></pageList>
      </ncx>"#;
    assert_eq!(
        lines(markup, Format::Ncx),
        [
            "The Harbour to harbour.xhtml",
            "  The Quay to harbour.xhtml#quay",
        ]
    );
}

#[test]
fn file_with_no_table_of_contents_gives_no_entry() {
    let navigation_document = r#"<html><nav type="landmarks"><ol><li>Cover</li></ol></nav></html>"#;
    assert!(lines(navigation_document, Format::NavigationDocument).is_empty());
    assert!(lines("<ncx/>", Format::Ncx).is_empty());
}

fn with_attribute(markup: &str, element: &str, attribute: &str) -> String {
    let start = format!("<{element}");
    assert!(markup.contains(&start), "{markup} holds no {element}");
    markup.replacen(&start, &format!("{start} {attribute}"), 1)
}

#[test]
fn entry_takes_dir_from_itself_or_nearest_element_around_it() {
    let link = r#"<html><body><nav type="toc"><ol><li><a>Seal</a></li></ol></nav></body></html>"#;
    let heading = r#"<html><nav type="toc"><ol><li><span>Seal</span></li></ol></nav></html>"#;
    let ncx =
        "<ncx><navMap><navPoint><navLabel><text>Seal</text></navLabel></navPoint></navMap></ncx>";
    let link_elements = ["html", "body", "nav", "ol", "li", "a"].as_slice();
    let cases = [
        (link, Format::NavigationDocument, link_elements),
        (heading, Format::NavigationDocument, &["html", "li", "span"]),
        (ncx, Format::Ncx, &["ncx", "navLabel"]),
    ];
    for (markup, format, elements_from_outermost) in cases {
        let mut from_right = markup.to_string();
        for element in elements_from_outermost {
            let from_right_on_one = with_attribute(markup, element, r#"dir="rtl""#);
            assert_eq!(
                text_directions(&from_right_on_one, format),
                [TextDirection::RightToLeft],
                "{from_right_on_one}"
            );
            let from_left_inside = with_attribute(&from_right, element, r#"dir="ltr""#);
            assert_eq!(
                text_directions(&from_left_inside, format),
                [TextDirection::LeftToRight],
                "{from_left_inside}"
            );
            from_right = with_attribute(&from_right, element, r#"dir="rtl""#);
        }
    }
}

#[test]
fn entry_with_no_dir_runs_from_left_to_right_and_with_auto_by_its_first_letter() {
    let markup = |attribute: &str| {
        format!(
            r#"<html><nav type="toc"><ol>
              <li {attribute}><a>נמל.</a></li>
              <li {attribute}><a>Harbour</a></li>
              <li {attribute}><a>1633</a></li>
            </ol></nav></html>"#
        )
    };
    assert_eq!(
        text_directions(&markup(""), Format::NavigationDocument),
        [TextDirection::LeftToRight; 3]
    );
    assert_eq!(
        text_directions(&markup(r#"dir="auto""#), Format::NavigationDocument),
        [
            TextDirection::RightToLeft,
            TextDirection::LeftToRight,
            TextDirection::LeftToRight,
        ]
    );
}
