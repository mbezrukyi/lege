use content::TextDirection;

use super::title_text_direction;
use crate::tree::Tree;

fn package_file(package_attributes: &str, titles: &str) -> Tree {
    Tree::parse(&format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" {package_attributes}>
          <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">{titles}</metadata>
        </package>"#
    ))
    .unwrap()
}

#[test]
fn title_takes_dir_from_itself_or_nearest_element_around_it() {
    let text_direction = |package_attributes: &str, title_attributes: &str| {
        let title = format!("<dc:title {title_attributes}>Harbour, נמל.</dc:title>");
        title_text_direction(&package_file(package_attributes, &title), "Harbour, נמל.")
    };
    assert_eq!(
        text_direction(r#"dir="rtl""#, ""),
        Some(TextDirection::RightToLeft)
    );
    assert_eq!(
        text_direction(r#"dir="ltr""#, ""),
        Some(TextDirection::LeftToRight)
    );
    assert_eq!(
        text_direction("", r#"dir="rtl""#),
        Some(TextDirection::RightToLeft)
    );
    assert_eq!(
        text_direction(r#"dir="rtl""#, r#"dir="ltr""#),
        Some(TextDirection::LeftToRight)
    );
}

#[test]
fn title_with_no_dir_or_with_auto_has_no_text_direction_from_package_file() {
    let text_direction = |package_attributes: &str, title_attributes: &str| {
        let title = format!("<dc:title {title_attributes}>Harbour</dc:title>");
        title_text_direction(&package_file(package_attributes, &title), "Harbour")
    };
    assert_eq!(text_direction("", ""), None);
    assert_eq!(text_direction(r#"dir="auto""#, ""), None);
    assert_eq!(text_direction(r#"dir="rtl""#, r#"dir="auto""#), None);
}

#[test]
fn each_title_has_its_own_text_direction_whatever_spaces_it_is_written_with() {
    let package_file = package_file(
        "",
        r#"<dc:title>Harbour</dc:title>
           <dc:title dir="rtl">
             The Year
             at the Harbour
           </dc:title>"#,
    );
    assert_eq!(title_text_direction(&package_file, "Harbour"), None);
    assert_eq!(
        title_text_direction(&package_file, "The Year at the Harbour"),
        Some(TextDirection::RightToLeft)
    );
}
