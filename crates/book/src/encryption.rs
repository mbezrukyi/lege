use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const FONT_OBFUSCATION_METHODS: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];
const ENCRYPTED_FILE_ELEMENT: &str = "EncryptedData";
const METHOD_ELEMENT: &str = "EncryptionMethod";
const METHOD_ATTRIBUTE: &str = "Algorithm";
const FILE_ELEMENT: &str = "CipherReference";
const FILE_ATTRIBUTE: &str = "URI";

pub(crate) fn hrefs_locked_by_drm(encryption_xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(encryption_xml);
    let mut locked_hrefs = Vec::new();
    let mut is_method_font_obfuscation = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                match element.local_name().as_ref() {
                    ENCRYPTED_FILE_ELEMENT => is_method_font_obfuscation = false,
                    METHOD_ELEMENT => {
                        is_method_font_obfuscation = attribute(&element, METHOD_ATTRIBUTE)
                            .is_some_and(|method| {
                                FONT_OBFUSCATION_METHODS.contains(&method.as_str())
                            });
                    }
                    FILE_ELEMENT if !is_method_font_obfuscation => {
                        if let Some(uri) = attribute(&element, FILE_ATTRIBUTE) {
                            locked_hrefs.push(uri);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => return locked_hrefs,
            Ok(_) => {}
        }
    }
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    element
        .attributes()
        .filter_map(Result::ok)
        .find(|attribute| attribute.key.local_name().as_ref() == name)
        .map(|attribute| attribute.value.to_string())
}

#[cfg(test)]
mod tests;
