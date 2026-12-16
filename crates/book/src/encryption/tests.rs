use super::hrefs_locked_by_drm;

fn encryption_xml(method: &str, uri: &str) -> String {
    format!(
        r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
          <enc:EncryptedData>
            <enc:EncryptionMethod Algorithm="{method}"/>
            <enc:CipherData><enc:CipherReference URI="{uri}"/></enc:CipherData>
          </enc:EncryptedData>
        </encryption>"#
    )
}

#[test]
fn a_file_with_a_method_of_font_obfuscation_is_not_locked() {
    for method in [
        "http://www.idpf.org/2008/embedding",
        "http://ns.adobe.com/pdf/enc#RC",
    ] {
        let locked = hrefs_locked_by_drm(&encryption_xml(method, "EPUB/fonts/serif.otf"));
        assert!(locked.is_empty(), "{method} locked {locked:?}");
    }
}

#[test]
fn a_file_with_any_other_method_is_locked() {
    let locked = hrefs_locked_by_drm(&encryption_xml(
        "http://www.w3.org/2001/04/xmlenc#aes128-cbc",
        "EPUB/text/chapter-1.xhtml",
    ));
    assert_eq!(locked, ["/EPUB/text/chapter-1.xhtml"]);
}

#[test]
fn a_locked_file_is_named_from_the_archive_root_with_its_percent_codes_read() {
    let locked = hrefs_locked_by_drm(&encryption_xml(
        "http://www.w3.org/2001/04/xmlenc#aes256-cbc",
        "EPUB/text/chapter%20one%2x.xhtml",
    ));
    assert_eq!(locked, ["/EPUB/text/chapter one%2x.xhtml"]);
}
