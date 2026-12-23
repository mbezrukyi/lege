use super::{EncryptedFile, Method, encrypted_files};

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
fn encrypted_file_has_method_that_its_element_names() {
    for (algorithm, method) in [
        (
            "http://www.idpf.org/2008/embedding",
            Method::FontObfuscation,
        ),
        (
            "http://ns.adobe.com/pdf/enc#RC",
            Method::AdobeFontObfuscation,
        ),
        ("http://www.w3.org/2001/04/xmlenc#aes128-cbc", Method::Drm),
    ] {
        let href = "EPUB/fonts/serif.otf";
        let expected = EncryptedFile {
            href: href.to_string(),
            method,
        };
        assert_eq!(
            encrypted_files(&encryption_xml(algorithm, href)),
            [expected]
        );
    }
}
