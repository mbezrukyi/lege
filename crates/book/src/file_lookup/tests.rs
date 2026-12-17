use super::resolve;

#[test]
fn path_resolves_against_referrer_folder() {
    assert_eq!(
        resolve("/EPUB/text/one.xhtml", "../css/style.css"),
        "/EPUB/css/style.css"
    );
    assert_eq!(resolve("/EPUB/one.xhtml", "style.css"), "/EPUB/style.css");
}
